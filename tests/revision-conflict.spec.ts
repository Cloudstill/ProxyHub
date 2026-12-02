import { expect, test, type Page } from "@playwright/test";
import { desktopConfig } from "./fixtures/desktop-config";
import type { GlobalProxyConfig } from "../src/types";

declare global {
  interface Window {
    __revisionCalls: Array<{ command: string; apply?: boolean }>;
  }
}

async function mockConflict(page: Page, scenario: "settings" | "modal" | "scan") {
  await page.addInitScript(({ initial, scenario }) => {
    let stale = true;
    let reloads = 0;
    const config = structuredClone(initial);
    const calls = window.__revisionCalls = [] as Window["__revisionCalls"];
    const conflict = "CONFIG_REVISION_CONFLICT: 已拒绝过期保存";
    Object.defineProperty(window, "__TAURI_INTERNALS__", { value: {
      async invoke(command: string, args: Record<string, unknown> = {}) {
        calls.push({ command, apply: args.applyDetectedPaths as boolean | undefined });
        switch (command) {
          case "get_config":
            if (args.reloadConflict) {
              if (scenario === "settings" && ++reloads === 1) throw new Error("DO_NOT_DISPLAY");
              stale = false;
              config.globalProxy.port = 8102;
            }
            return structuredClone(config);
          case "get_config_path": return "/fixture/config.json";
          case "get_system_proxy": return { enabled: false, server: null, bypass: null };
          case "scan_installed_apps":
            if (scenario === "scan" && args.applyDetectedPaths && stale) throw conflict;
            return [];
          case "get_runtime_statuses":
          case "detect_local_proxies": return [];
          case "upsert_app": if (stale) throw conflict; return config;
          case "update_global_proxy":
            if (stale) throw new Error(conflict);
            config.globalProxy = args.globalProxy as GlobalProxyConfig;
            return structuredClone(config);
          default: throw new Error(`unexpected command: ${command}`);
        }
      }
    }});
  }, { initial: desktopConfig, scenario });
  await page.goto("/");
}

const region = (page: Page) => page.getByRole("region", { name: "磁盘上的配置已更改" });

test("stale edits stay copyable until explicit reload; failed reload never replays them", async ({ page }) => {
  await mockConflict(page, "settings");
  await page.getByRole("button", { name: "代理设置", exact: true }).click();
  const port = page.getByRole("spinbutton");
  const save = page.getByRole("button", { name: "保存代理", exact: true });
  await port.fill("8111");
  await save.click();
  const banner = region(page);
  await expect(banner).toBeVisible();
  await expect(port).toHaveValue("8111");
  await save.click();
  const writes = () => page.evaluate(() => window.__revisionCalls.filter(c => c.command === "update_global_proxy").length);
  expect(await writes()).toBe(1);
  const reload = banner.getByRole("button", { name: /放弃未保存的编辑并重新读取/ });
  await reload.click();
  await expect(banner).toContainText("读取失败");
  await expect(banner).not.toContainText("DO_NOT_DISPLAY");
  await expect(port).toHaveValue("8111");
  await reload.click();
  await expect(banner).toHaveCount(0);
  await expect(port).toHaveValue("8102");
  await expect(page.getByRole("button", { name: "代理设置", exact: true })).toBeFocused();
  expect(await writes()).toBe(1);
  await port.fill("8112");
  await save.click();
  await expect(page.getByText("8112", { exact: true })).toBeVisible();
  expect(await writes()).toBe(2);
});

test("a stale app editor can recover from inside the native dialog", async ({ page }) => {
  await mockConflict(page, "modal");
  await page.getByTitle("编辑配置").first().click();
  const dialog = page.getByRole("dialog", { name: /编辑应用/ });
  const name = dialog.getByRole("textbox", { name: /应用名称/ });
  await name.fill("unsaved profile");
  await dialog.getByRole("button", { name: "保存配置", exact: true }).click();
  await expect(name).toHaveValue("unsaved profile");
  await dialog.getByRole("button", { name: /放弃未保存的编辑并重新读取/ }).click();
  await expect(dialog).toHaveCount(0);
  await expect(page.getByRole("button", { name: "应用管理", exact: true })).toBeFocused();
  await expect(page.getByRole("heading", { name: "Antigravity fixture" })).toBeVisible();
});

test("a silent startup discovery conflict offers recovery without applying another scan", async ({ page }) => {
  await mockConflict(page, "scan");
  await region(page).getByRole("button", { name: /放弃未保存的编辑并重新读取/ }).click();
  await expect(page.getByText("8102", { exact: true })).toBeVisible();
  await expect.poll(() => page.evaluate(() => window.__revisionCalls
    .filter(c => c.command === "scan_installed_apps").map(c => c.apply))).toEqual([true, false]);
});
