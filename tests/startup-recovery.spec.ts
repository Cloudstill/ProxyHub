import { expect, test } from "@playwright/test";
import { desktopConfig } from "./fixtures/desktop-config";

type RecoveryFixture = {
  calls: string[];
  reads: Array<(repaired: boolean) => void>;
};

declare global {
  interface Window { __recoveryFixture: RecoveryFixture }
}

test("invalid native config blocks all actions and can be repaired without a restart", async ({ page }) => {
  await page.setViewportSize({ width: 390, height: 750 });
  await page.clock.install();
  const path = "C:\\Users\\fixture\\AppData\\Roaming\\com.proxyhub.desktop\\config.json";
  await page.addInitScript(({ config, path }) => {
    let recovered = false;
    const fixture: RecoveryFixture = { calls: [], reads: [] };
    window.__recoveryFixture = fixture;
    Object.defineProperty(window, "__TAURI_INTERNALS__", {
      value: {
        async invoke(command: string) {
          fixture.calls.push(command);
          switch (command) {
            case "get_config":
              if (!recovered) {
                const repaired = await new Promise<boolean>((resolve) => fixture.reads.push(resolve));
                if (!repaired) throw new Error('invalid type: string "DUMMY_PRIVATE_VALUE"');
                recovered = true;
              }
              return config;
            case "get_config_path": return path;
            case "get_system_proxy": throw new Error("fixture probe unavailable");
            case "scan_installed_apps":
            case "get_runtime_statuses":
            case "detect_local_proxies": return [];
            default: throw new Error(`Unexpected command: ${command}`);
          }
        },
      },
    });
  }, { config: desktopConfig, path });

  const reads = () => page.evaluate(() => window.__recoveryFixture.reads.length);
  const calls = () => page.evaluate(() => window.__recoveryFixture.calls);
  await page.goto("/");
  await expect(page.getByRole("status")).toContainText("正在读取本地配置");
  await expect.poll(reads).toBe(1);
  await expect(page.getByRole("button", { name: "添加应用" })).toHaveCount(0);
  expect((await calls()).sort()).toEqual(["get_config", "get_config_path"]);

  await page.evaluate(() => window.__recoveryFixture.reads[0](false));
  const recovery = page.getByRole("region", { name: "无法读取本地配置" });
  await expect(recovery.getByRole("alert")).toContainText("已暂停编辑");
  await expect(recovery.getByText(path, { exact: true })).toBeVisible();
  const retry = recovery.getByRole("button", { name: "重新读取配置" });
  await expect(retry).toBeEnabled();
  await page.clock.fastForward(6000); // The normal toast would already be gone.
  await expect(recovery).toBeVisible();
  await expect(page.getByText("DUMMY_PRIVATE_VALUE", { exact: false })).toHaveCount(0);
  await expect(page.getByRole("navigation", { name: "主导航" })).toHaveCount(0);
  await expect(page.getByRole("button", { name: /发现应用|导入 JSON|保存代理|添加应用|启动/ })).toHaveCount(0);
  await expect(page.getByText("7897", { exact: true })).toHaveCount(0);
  expect((await calls()).sort()).toEqual(["get_config", "get_config_path"]);

  await retry.focus();
  await page.keyboard.press("Enter");
  await expect.poll(reads).toBe(2);
  await expect(recovery.getByRole("button", { name: "正在重新读取…" })).toBeDisabled();
  await page.keyboard.press("Enter"); // A second activation while reading cannot start another request.
  expect(await reads()).toBe(2);
  expect((await calls()).sort()).toEqual(["get_config", "get_config", "get_config_path", "get_config_path"]);
  await page.evaluate(() => window.__recoveryFixture.reads[1](false));
  await expect(retry).toBeFocused();
  await page.keyboard.press("Enter");
  await expect.poll(reads).toBe(3);
  expect(await calls()).not.toContain("scan_installed_apps");

  await page.evaluate(() => window.__recoveryFixture.reads[2](true));
  await expect(recovery).toHaveCount(0);
  await expect(page.getByRole("heading", { name: "Antigravity fixture" })).toBeVisible();
  await expect(page.getByRole("button", { name: "应用管理", exact: true })).toBeFocused();
  await expect(page.getByText("8123", { exact: true })).toBeVisible();
  await expect.poll(async () => (await calls()).filter(command => command === "scan_installed_apps").length).toBe(1);
  await page.getByRole("button", { name: "代理设置" }).click();
  await expect(page.getByText("状态未知", { exact: true })).toBeVisible();
});
