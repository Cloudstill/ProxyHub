import os
from pathlib import Path, PureWindowsPath
import subprocess
import tempfile
import unittest
from unittest.mock import MagicMock, patch

from scripts import windows_installed_smoke as smoke


class InstalledSmokeTests(unittest.TestCase):
    def test_nsis_destination_is_last_and_not_quoted(self):
        installer = PureWindowsPath("D:/test input/ProxyHub_0.1.0_x64-setup.exe")
        install_dir = PureWindowsPath("C:/runner temp/ProxyHub install")
        self.assertEqual(
            smoke.nsis_command_line(installer, install_dir),
            '"D:\\test input\\ProxyHub_0.1.0_x64-setup.exe" /S /D=C:\\runner temp\\ProxyHub install',
        )

    def test_original_profile_is_never_touched(self):
        with tempfile.TemporaryDirectory() as temp:
            root = Path(temp)
            (root / "ProxyHub").mkdir()
            original = root / "ProxyHub" / "fixture.txt"
            original.write_bytes(b"original bytes")
            (root / "ProxyHub_x64-setup.exe").touch()
            with (
                patch.object(smoke, "require_disposable_runner", return_value=root),
                patch.object(smoke, "webview2_version", return_value="129.0.1.5"),
                patch.object(smoke, "roaming_app_data", return_value=root),
                patch.object(smoke.subprocess, "Popen") as popen,
            ):
                with self.assertRaises(FileExistsError):
                    smoke.smoke(root)
            self.assertEqual(original.read_bytes(), b"original bytes")
            popen.assert_not_called()

    def run_fake_install(self, mutate_config):
        with tempfile.TemporaryDirectory() as temp:
            root = Path(temp)
            installer = root / "ProxyHub_x64-setup.exe"
            installer.write_bytes(b"test installer")

            setup = MagicMock(spec=subprocess.Popen)
            setup.wait.return_value = 0
            app = MagicMock(spec=subprocess.Popen)
            app.pid = 234

            def popen(command, *, cwd, executable=None, env=None):
                if executable is not None:
                    # The runner may spell its TEMP directory with a Windows 8.3
                    # alias while the harness resolves the executable to its long path.
                    # Also exercise different path spellings on non-Windows hosts.
                    alias = root / ".." / root.name / installer.name
                    self.assertNotEqual(str(alias), executable)
                    self.assertTrue(Path(executable).samefile(alias))
                    self.assertTrue(Path(executable).samefile(installer))
                    self.assertEqual(cwd.name, "workspace-free cwd")
                    destination = Path(command.split(" /D=", 1)[1])
                    destination.mkdir()
                    (destination / "proxyhub.exe").touch()
                    return setup
                self.assertEqual(Path(command[0]).name, "proxyhub.exe")
                self.assertEqual(cwd.name, "workspace-free cwd")
                self.assertTrue(Path(env["WEBVIEW2_USER_DATA_FOLDER"]).parent.samefile(cwd.parent))
                cfg = root / "ProxyHub" / "ProxyHub" / "config" / "config.json"
                self.assertIn(b'"apps": []', cfg.read_bytes())
                if mutate_config:
                    cfg.write_bytes(b"unwanted overwrite")
                return app

            with (
                patch.object(smoke, "require_disposable_runner", return_value=root),
                patch.object(smoke, "webview2_version", return_value="129.0.1.5"),
                patch.object(smoke, "roaming_app_data", return_value=root),
                patch.object(smoke.subprocess, "Popen", side_effect=popen),
                patch.object(smoke, "wait_for_native_window", return_value="ProxyHub"),
                patch.object(smoke, "stop_process_tree") as stop,
            ):
                if mutate_config:
                    with self.assertRaisesRegex(RuntimeError, "Startup modified"):
                        smoke.smoke(root)
                else:
                    smoke.smoke(root)
                self.assertEqual([record.args[0] for record in stop.call_args_list], [setup, app])
            self.assertEqual(list(root.iterdir()), [installer])

    def test_uses_installed_binary_and_cleans_up_only_owned_processes_and_profile(self):
        self.run_fake_install(mutate_config=False)

    def test_startup_config_overwrite_fails_smoke_even_when_window_appears(self):
        self.run_fake_install(mutate_config=True)

    def test_early_exit_is_failure_even_with_existing_window_title(self):
        proc = MagicMock(spec=subprocess.Popen)
        proc.poll.return_value = 42
        with patch.object(smoke, "find_native_window", return_value="ProxyHub") as window:
            with self.assertRaisesRegex(RuntimeError, "exited.*42"):
                smoke.wait_for_native_window(proc)
        window.assert_not_called()

    def test_self_hosted_runner_is_rejected(self):
        with (
            patch.object(smoke.os, "name", "nt"),
            patch.dict(os.environ, {"RUNNER_ENVIRONMENT": "self-hosted", "GITHUB_ACTIONS": "true"}),
        ):
            with self.assertRaisesRegex(RuntimeError, "GitHub-hosted"):
                smoke.require_disposable_runner()


if __name__ == "__main__":
    unittest.main()
