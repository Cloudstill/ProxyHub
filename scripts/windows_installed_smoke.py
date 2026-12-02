"""Clean NSIS install and native-window smoke on a GitHub-hosted Windows VM.

This does not exercise UI controls, a proxy connection, upgrades, uninstall, or signing.
Do not use it on a workstation with real ProxyHub settings.
"""

import argparse
import ctypes
from ctypes import wintypes
import hashlib
import json
import os
from pathlib import Path
import shutil
import subprocess
import tempfile
import time


SYNTHETIC_CONFIG = {
    "schemaVersion": 1,
    "globalProxy": {
        "protocol": "http",
        "host": "127.0.0.1",
        "port": 18123,
        "noProxy": [],
    },
    "clash": {"enabled": False, "controllerUrl": "http://127.0.0.1:9090"},
    "preferences": {"minimizeToTray": False, "warnOnStaleProcess": True},
    "apps": [],
}


def roaming_app_data() -> Path:
    # Like the application's directories crate, use the shell's Windows known
    # folder so changing only APPDATA would not accidentally miss real settings.
    # CSIDL_APPDATA is the legacy ID for the same roaming AppData folder.
    get_folder_path = ctypes.WinDLL("shell32").SHGetFolderPathW
    get_folder_path.argtypes = (
        wintypes.HWND, ctypes.c_int, wintypes.HANDLE, wintypes.DWORD, wintypes.LPWSTR
    )
    get_folder_path.restype = ctypes.c_long
    buffer = ctypes.create_unicode_buffer(260)
    result = get_folder_path(None, 0x001A, None, 0, buffer)
    if result != 0 or not buffer.value:
        raise RuntimeError(f"Could not locate the disposable runner's roaming profile ({result:#x})")
    return Path(buffer.value)


def webview2_version() -> str:
    import winreg

    # Preflight Evergreen to avoid asking the installer to provision WebView2
    # over the network. Inspect both Windows registry views and install scopes.
    client = r"SOFTWARE\Microsoft\EdgeUpdate\Clients\{F3017226-FE2A-4295-8BDF-00C3A9A7E4C5}"
    for hive in (winreg.HKEY_LOCAL_MACHINE, winreg.HKEY_CURRENT_USER):
        for view in (winreg.KEY_WOW64_32KEY, winreg.KEY_WOW64_64KEY):
            try:
                with winreg.OpenKey(hive, client, access=winreg.KEY_READ | view) as key:
                    version, kind = winreg.QueryValueEx(key, "pv")
                    if kind == winreg.REG_SZ and version and version != "0.0.0.0":
                        return version
            except FileNotFoundError:
                pass
    raise RuntimeError("Evergreen WebView2 Runtime is missing; installer not run")


def nsis_command_line(installer: Path, destination: Path) -> str:
    # NSIS /D must be the last argument and its value must NOT be quoted,
    # even when it contains spaces. Pass the raw Windows command line to Popen.
    return f'"{installer}" /S /D={destination}'


def stop_process_tree(process: subprocess.Popen) -> None:
    if process.poll() is not None:
        return
    taskkill = Path(os.environ["SystemRoot"]) / "System32" / "taskkill.exe"
    try:
        subprocess.run(
            [str(taskkill), "/PID", str(process.pid), "/T", "/F"],
            check=False,
            capture_output=True,
            timeout=10,
        )
    finally:
        if process.poll() is None:
            # Popen's stored process handle scopes the fallback to this launch.
            process.kill()
        process.wait(timeout=10)


def find_native_window(pid: int) -> str | None:
    """Find a visible top-level ProxyHub-titled window owned by the launched PID."""
    user32 = ctypes.WinDLL("user32", use_last_error=True)
    enum_proc = ctypes.WINFUNCTYPE(wintypes.BOOL, wintypes.HWND, wintypes.LPARAM)
    user32.EnumWindows.argtypes = (enum_proc, wintypes.LPARAM)
    user32.EnumWindows.restype = wintypes.BOOL
    user32.GetWindowThreadProcessId.argtypes = (wintypes.HWND, ctypes.POINTER(wintypes.DWORD))
    user32.GetWindowThreadProcessId.restype = wintypes.DWORD
    user32.IsWindowVisible.argtypes = (wintypes.HWND,)
    user32.IsWindowVisible.restype = wintypes.BOOL
    user32.GetWindowTextW.argtypes = (wintypes.HWND, wintypes.LPWSTR, ctypes.c_int)
    user32.GetWindowTextW.restype = ctypes.c_int
    matches = []

    @enum_proc
    def visit(window, _):
        owner = wintypes.DWORD()
        user32.GetWindowThreadProcessId(window, ctypes.byref(owner))
        if owner.value == pid and user32.IsWindowVisible(window):
            title = ctypes.create_unicode_buffer(256)
            user32.GetWindowTextW(window, title, len(title))
            if title.value.startswith("ProxyHub"):
                matches.append(title.value)
        return True

    if not user32.EnumWindows(visit, 0):
        raise ctypes.WinError(ctypes.get_last_error())
    return matches[0] if matches else None


def wait_for_native_window(
    process: subprocess.Popen, *, timeout: float = 40, stable_for: float = 3
) -> str:
    deadline = time.monotonic() + timeout
    visible_since = None
    while time.monotonic() < deadline:
        status = process.poll()
        if status is not None:
            raise RuntimeError(f"Installed ProxyHub exited before the smoke passed (exit {status})")
        title = find_native_window(process.pid)
        if title:
            now = time.monotonic()
            if visible_since is None:
                visible_since = now
            if now - visible_since >= stable_for:
                return title
        else:
            visible_since = None
        time.sleep(0.25)
    raise RuntimeError("No stable visible native ProxyHub window from the installed process")


def assert_config_unchanged(config_path: Path, expected: bytes, working_dir: Path) -> None:
    if (working_dir / ".proxyhub").exists():
        raise RuntimeError("ProxyHub tried a working-directory fallback profile")
    if config_path.read_bytes() != expected:
        raise RuntimeError("Startup modified the synthetic config")


def require_disposable_runner() -> Path:
    if (
        os.name != "nt"
        or os.environ.get("GITHUB_ACTIONS") != "true"
        or os.environ.get("RUNNER_ENVIRONMENT") != "github-hosted"
    ):
        raise RuntimeError("The installed smoke requires a fresh GitHub-hosted Windows runner")
    return Path(os.environ["RUNNER_TEMP"]).resolve(strict=True)


def smoke(artifact_dir: Path) -> None:
    temp = require_disposable_runner()
    installers = list(artifact_dir.glob("*-setup.exe"))
    if len(installers) != 1 or not installers[0].is_file():
        raise RuntimeError(f"Expected exactly one NSIS installer, found {len(installers)}")
    installer = installers[0].resolve(strict=True)
    print(f"Installer: {installer.name}; SHA-256: {hashlib.sha256(installer.read_bytes()).hexdigest()}")
    print(f"Existing WebView2 Runtime: {webview2_version()}")

    # Refuse to touch a pre-existing profile even on a hosted VM.
    profile = roaming_app_data() / "ProxyHub"
    profile.mkdir(exist_ok=False)
    try:
        config_path = profile / "ProxyHub" / "config" / "config.json"
        config_path.parent.mkdir(parents=True, exist_ok=False)
        fixture = json.dumps(SYNTHETIC_CONFIG).encode()
        config_path.write_bytes(fixture)
        with tempfile.TemporaryDirectory(prefix="ProxyHub installed smoke ", dir=temp) as directory:
            scratch = Path(directory)
            destination = scratch / "installation"
            working_dir = scratch / "workspace-free cwd"
            working_dir.mkdir()

            setup = subprocess.Popen(
                nsis_command_line(installer, destination),
                executable=str(installer), cwd=working_dir,
            )
            try:
                status = setup.wait(timeout=120)
                if status != 0:
                    raise RuntimeError(f"Silent NSIS install failed (exit {status})")
            finally:
                stop_process_tree(setup)

            binary = destination / "proxyhub.exe"
            if not binary.is_file():
                raise RuntimeError("Silent installation did not place proxyhub.exe in /D")
            assert_config_unchanged(config_path, fixture, working_dir)

            env = os.environ.copy()
            env["WEBVIEW2_USER_DATA_FOLDER"] = str(scratch / "webview2-profile")
            env["WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS"] = "--disable-background-networking"
            app = subprocess.Popen([str(binary)], cwd=working_dir, env=env)
            try:
                title = wait_for_native_window(app)
                assert_config_unchanged(config_path, fixture, working_dir)
                print(f"Installed PID {app.pid} opened a stable native window: {title!r}")
            finally:
                stop_process_tree(app)
    finally:
        shutil.rmtree(profile)

    print("Installed launch smoke passed; renderer interaction and proxy routing were not tested.")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("artifact_dir", type=Path)
    smoke(parser.parse_args().artifact_dir)
