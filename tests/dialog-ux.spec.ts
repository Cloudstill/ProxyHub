import { expect, test } from "@playwright/test";
import { desktopConfig } from "./fixtures/desktop-config";

for (const viewport of [{ width: 940, height: 640 }, { width: 390, height: 750 }]) {
  test(`editor has a labelled, keyboard-safe recovery path at ${viewport.width}px`, async ({ page }) => {
    await page.setViewportSize(viewport);
    await page.goto("/");
    const trigger = page.getByRole("button", { name: "添加应用", exact: true });
    await trigger.focus();
    await page.keyboard.press("Enter");
    const dialog = page.getByRole("dialog", { name: "添加自定义 AI 应用" });
    const name = dialog.getByRole("textbox", { name: /应用名称/ });
    const save = dialog.getByRole("button", { name: "保存配置", exact: true });
    await expect(name).toBeFocused();
    await expect(save).toBeInViewport();
    expect(await dialog.evaluate(el => el.scrollWidth <= el.clientWidth)).toBe(true);
    await save.click();
    await expect(name).toBeFocused();
    await expect(name).toHaveAttribute("aria-invalid", "true");
    await expect(name).toHaveAccessibleDescription("请输入应用名称");
    await name.fill("New profile");
    await expect(dialog.getByRole("alert")).toHaveCount(0);
    await dialog.getByRole("button", { name: /自定义代理/ }).click();
    await expect(dialog.getByRole("button", { name: /自定义代理/ })).toHaveAttribute("aria-pressed", "true");
    const port = dialog.getByRole("spinbutton", { name: "端口", exact: true });
    await port.fill("0");
    await save.click();
    await expect(port).toBeFocused();
    await expect(port).toHaveAccessibleDescription(/1–65535/);
    // Calling focus() on an underlying native link/control must not move focus out of a modal.
    await trigger.evaluate(el => el.focus());
    await expect(port).toBeFocused();
    await page.keyboard.press("Escape");
    await expect(dialog).toHaveCount(0);
    await expect(trigger).toBeFocused();
  });
}

test("deleting a profile requires a reversible second decision and defaults to keep", async ({ page }) => {
  await page.goto("/");
  const edit = page.getByTitle("编辑配置").first();
  await edit.click();
  const dialog = page.getByRole("dialog", { name: /编辑应用/ });
  const remove = dialog.getByRole("button", { name: "删除应用", exact: true });
  await remove.click();
  await expect(dialog.getByRole("button", { name: "保留配置" })).toBeFocused();
  await page.keyboard.press("Escape");
  await expect(remove).toBeFocused();
  await page.keyboard.press("Escape");
  await expect(edit).toBeFocused();
  await expect(page.getByRole("heading", { name: "Antigravity" })).toBeVisible();
  await edit.click();
  await remove.click();
  await dialog.getByRole("button", { name: "确认删除配置" }).click();
  await expect(dialog).toHaveCount(0);
  await expect(page.getByRole("heading", { name: "Antigravity" })).toHaveCount(0);
  await expect(page.getByRole("button", { name: "添加应用", exact: true })).toBeFocused();
});

test("export dialog is named, closes with Escape and restores the launching control", async ({ page }) => {
  await page.goto("/");
  const trigger = page.getByRole("button", { name: "导出配置 JSON", exact: true });
  await trigger.click();
  const dialog = page.getByRole("dialog", { name: "导出 ProxyHub 配置 JSON" });
  await expect(dialog.getByRole("button", { name: "关闭配置导出" })).toBeFocused();
  await expect(dialog.getByRole("checkbox", { name: /脱敏导出/ })).toBeChecked();
  await page.keyboard.press("Escape");
  await expect(dialog).toHaveCount(0);
  await expect(trigger).toBeFocused();
});

test("conflict dialog defaults to cancel and Enter does not restart a process", async ({ page }) => {
  // Bridge stubs only: never start, stop or query a real process.
  await page.addInitScript((config) => {
    const calls: unknown[] = [];
    Object.defineProperty(window, "__launchCalls", { value: calls });
    Object.defineProperty(window, "__TAURI_INTERNALS__", { value: {
      async invoke(command: string, args?: { forceRestart?: boolean }) {
        if (command === "launch_configured_app") {
          calls.push(args?.forceRestart);
          return { status: "conflict", message: "已有实例", pid: null, effectiveProxy: null,
            runningInstances: [{ pid: 42, name: "fixture.exe", exePath: "" }] };
        }
        if (command === "get_config") return config;
        if (["scan_installed_apps", "get_runtime_statuses", "detect_local_proxies"].includes(command)) return [];
        if (command === "get_config_path") return "";
        if (command === "get_system_proxy") return { enabled: false, server: null, bypass: null };
        throw new Error(`Unexpected command: ${command}`);
      },
    } });
  }, desktopConfig);
  await page.goto("/");
  const trigger = page.getByRole("button", { name: "启动", exact: true }).first();
  await trigger.click();
  const dialog = page.getByRole("dialog", { name: "检测到旧进程运行中" });
  await expect(dialog.getByRole("button", { name: "取消启动", exact: true })).toBeFocused();
  await expect(dialog).toContainText("可能丢失未保存的工作");
  await page.keyboard.press("Enter");
  await expect(dialog).toHaveCount(0);
  await expect(trigger).toBeFocused();
  expect(await page.evaluate(() => Reflect.get(window, "__launchCalls"))).toEqual([false]);
});
