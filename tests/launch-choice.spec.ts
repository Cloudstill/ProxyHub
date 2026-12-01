import { expect, test } from "@playwright/test";
import type { ProxyHubConfig } from "../src/types";

const initial: ProxyHubConfig = {
  schemaVersion: 1,
  globalProxy: { protocol: "http", host: "127.0.0.1", port: 7897, username: "", password: "", noProxy: [] },
  clash: { enabled: false, controllerUrl: "http://localhost:9090", secret: "" },
  preferences: { minimizeToTray: true, warnOnStaleProcess: true },
  apps: [{
    id: "fixture", name: "Fixture", kind: "gui", iconText: "F", accentColor: "#123456",
    description: "", executablePath: "/fixture/gui", cliCommand: "", proxyMode: "system",
    customProxy: null, extraArgs: [], extraEnv: {}, processNames: [], singleInstanceWarning: true,
    passChromiumProxyFlag: false, builtin: false,
  }],
};

for (const failLaunch of [false, true]) {
  test(`one-time continue never writes global preferences, even if launch ${failLaunch ? "fails" : "succeeds"}`, async ({ page }) => {
    await page.addInitScript(({ initial, failLaunch }) => {
      let disk = initial;
      const preferenceWrites: boolean[] = [];
      const launches: Array<{ appId: string; forceRestart: boolean; allowExisting?: boolean }> = [];
      Object.defineProperty(window, "__launchFixture", { value: { launches, preferenceWrites } });
      Object.defineProperty(window, "__TAURI_INTERNALS__", {
        value: {
          async invoke(command: string, args: Record<string, unknown> = {}) {
            switch (command) {
              case "get_config": return structuredClone(disk);
              case "get_config_path": return "/fixture/config.json";
              case "get_system_proxy": return { enabled: false, server: null, bypass: null };
              case "scan_installed_apps":
              case "get_runtime_statuses":
              case "detect_local_proxies": return [];
              case "update_preferences": {
                const prefs = args.preferences as ProxyHubConfig["preferences"];
                preferenceWrites.push(prefs.warnOnStaleProcess);
                // A preference restore is not guaranteed to succeed (e.g. storage failure).
                if (prefs.warnOnStaleProcess) throw new Error("fixture cannot write");
                disk = { ...disk, preferences: prefs };
                return structuredClone(disk);
              }
              case "launch_configured_app": {
                const launch = args as typeof launches[number];
                launches.push(launch);
                if (launch.forceRestart) throw new Error("must not terminate a process");
                const conflict = disk.preferences.warnOnStaleProcess && !launch.allowExisting;
                if (!conflict && failLaunch) throw new Error("fixture cannot start");
                return {
                  status: conflict ? "conflict" : "launched", message: conflict ? "Fixture conflict" : "Fixture launched",
                  pid: null, effectiveProxy: null, runningInstances: [],
                };
              }
              default: throw new Error(`Unexpected command: ${command}`);
            }
          },
        },
      });
    }, { initial, failLaunch });

    await page.goto("/");
    await expect(page.getByText("Fixture", { exact: true })).toBeVisible();
    const launch = page.getByRole("button", { name: "启动", exact: true });
    const once = page.getByRole("button", { name: "仍直接启动" });
    await launch.click();
    await once.click();
    await expect(page.getByText(failLaunch ? /fixture cannot start/ : "Fixture launched")).toBeVisible();

    const actual = await page.evaluate(() => (window as Window & {
      __launchFixture: { preferenceWrites: boolean[]; launches: unknown[] };
    }).__launchFixture);
    expect(actual.preferenceWrites).toEqual([]);
    expect(actual.launches).toEqual([
      { appId: "fixture", forceRestart: false, allowExisting: false },
      { appId: "fixture", forceRestart: false, allowExisting: true },
    ]);
    await launch.click();
    await expect(once).toBeVisible(); // next normal launch still warns
  });
}
