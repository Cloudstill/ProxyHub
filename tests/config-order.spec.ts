import { expect, test, type Page } from "@playwright/test";
import type { GlobalProxyConfig, ProxyHubConfig } from "../src/types";

const config: ProxyHubConfig = {
  schemaVersion: 1,
  globalProxy: { protocol: "http", host: "127.0.0.1", port: 7897, username: "", password: "", noProxy: [] },
  clash: { enabled: false, controllerUrl: "http://127.0.0.1:9090", secret: "" },
  preferences: { minimizeToTray: true, warnOnStaleProcess: true },
  apps: [],
};

type Scenario = "late-write" | "failed-write" | "late-scan";
interface Control {
  held: boolean;
  release: () => void;
  writes: number[];
  reads: number;
}

declare global {
  interface Window { __orderFixture: Control }
}

async function setup(page: Page, scenario: Scenario) {
  await page.addInitScript(({ initial, scenario }) => {
    // Simulate the native lock: take each snapshot at commit/read time, then deliver
    // its IPC response independently. No actual proxy, files, or processes are used.
    let disk = initial;
    const c: Control = { held: false, release: () => {}, writes: [], reads: 0 };
    window.__orderFixture = c;
    function hold() {
      c.held = true;
      return new Promise<void>((done) => { c.release = done; });
    }
    Object.defineProperty(window, "__TAURI_INTERNALS__", {
      value: {
        async invoke(command: string, args: Record<string, unknown> = {}) {
          switch (command) {
            case "get_config": {
              const snapshot = structuredClone(disk);
              if (++c.reads === 2 && scenario === "late-scan") await hold();
              return snapshot;
            }
            case "get_config_path": return "/fixture/config.json";
            case "get_system_proxy": return { enabled: false, server: null, bypass: null };
            case "scan_installed_apps":
            case "get_runtime_statuses":
            case "detect_local_proxies": return [];
            case "update_global_proxy": {
              const next = args.globalProxy as GlobalProxyConfig;
              c.writes.push(next.port);
              if (c.writes.length === 1 && scenario === "failed-write") {
                await hold();
                throw new Error("fixture cannot save");
              }
              disk = { ...disk, globalProxy: next };
              const snapshot = structuredClone(disk);
              if (c.writes.length === 1 && scenario === "late-write") await hold();
              return snapshot;
            }
            case "plugin:dialog|open": return "/fixture/import.json";
            case "read_text_file":
              return JSON.stringify({ ...disk, globalProxy: { ...disk.globalProxy, port: 9001 } });
            case "import_config_string":
              disk = JSON.parse(args.jsonContent as string) as ProxyHubConfig;
              return structuredClone(disk);
            default: throw new Error(`Unexpected command: ${command}`);
          }
        },
      },
    });
  }, { initial: config, scenario });
  await page.goto("/");
  await expect.poll(() => page.evaluate(() => window.__orderFixture.reads)).toBe(2);
}

for (const scenario of ["late-write", "failed-write"] as const) {
  test(`latest submitted port survives ${scenario} and the write lane remains usable`, async ({ page }) => {
    await setup(page, scenario);
    await page.getByRole("button", { name: "代理设置", exact: true }).click();
    const port = page.getByRole("spinbutton");
    const save = page.getByRole("button", { name: "保存代理", exact: true });
    await port.fill("8101");
    await save.click();
    await expect.poll(() => page.evaluate(() => window.__orderFixture.held)).toBe(true);
    await port.fill("8102");
    await save.click();

    // Releasing the older result after the second click reproduces the rollback
    // if both native writes were dispatched concurrently.
    await page.evaluate(() => window.__orderFixture.release());
    await expect(page.getByText("默认代理已更新为 127.0.0.1:8102")).toBeVisible();
    await expect(page.getByText(scenario === "failed-write" ? /fixture cannot save/ : "默认代理已更新为 127.0.0.1:8101")).toBeVisible();
    await expect(page.getByText("8102", { exact: true })).toBeVisible(); // committed header, not form draft
    expect(await page.evaluate(() => window.__orderFixture.writes)).toEqual([8101, 8102]);
  });
}

test("an old startup scan snapshot cannot undo an imported configuration", async ({ page }) => {
  await setup(page, "late-scan");
  await expect.poll(() => page.evaluate(() => window.__orderFixture.held)).toBe(true);
  await page.getByRole("button", { name: "导入 JSON", exact: true }).click();
  await page.evaluate(() => window.__orderFixture.release());
  await expect(page.getByText("配置已成功导入并保存")).toBeVisible();
  await expect(page.getByRole("button", { name: "自动发现应用", exact: true })).toBeEnabled();
  await expect(page.getByText("9001", { exact: true })).toBeVisible();
});
