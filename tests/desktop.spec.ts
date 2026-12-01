import { expect, test } from "@playwright/test";
import { desktopConfig } from "./fixtures/desktop-config";

test("reactive profile can switch mode and its configuration is updated", async ({ page }) => {
  await page.goto("/");
  await page.getByRole("button", { name: "直连配置", exact: true }).first().click();
  await expect(page.getByText("已保存 Antigravity", { exact: true })).toBeVisible();
  await page.getByRole("button", { name: "导出配置 JSON", exact: true }).click();
  await expect(page.locator("pre")).toContainText('"proxyMode": "direct"');
  const config = JSON.parse(await page.locator("pre").innerText());
  expect(config.apps.find((app: { id: string }) => app.id === "antigravity").proxyMode).toBe("direct");
});

test("preview export masks the documented credentials by default", async ({ page }) => {
  const password = "DUMMY_PROXYHUB_TEST_PASSWORD";
  await page.goto("/");
  await page.getByRole("button", { name: "代理设置", exact: true }).click();
  await page.locator("input[type=password]").first().fill(password);
  await page.getByRole("button", { name: "保存代理", exact: true }).click();
  await page.getByRole("button", { name: "应用管理", exact: true }).click();
  await page.getByRole("button", { name: "导出配置 JSON", exact: true }).click();
  const preview = page.locator("pre");
  const sanitize = page.getByRole("checkbox", { name: /脱敏导出/ });
  await expect(sanitize).toBeChecked();
  await expect(preview).toContainText("***REDACTED***");
  await expect(preview).not.toContainText(password);
  await sanitize.uncheck();
  await expect(preview).toContainText(password);
  await sanitize.check();
  await expect(preview).not.toContainText(password);
});

test("app diagnostic invokes its target and ignores an earlier result", async ({ page }) => {
  await page.addInitScript((config) => {
    const fixture = {
      invocations: [] as (string | null)[],
      finishFirst: null as null | (() => void),
    };
    Object.defineProperty(window, "__diagnosticFixture", { value: fixture });
    // Mock the IPC boundary only; the actual renderer, navigation and store run.
    Object.defineProperty(window, "__TAURI_INTERNALS__", {
      value: {
        async invoke(command: string, args: { appId?: string | null }) {
          if (command === "run_diagnostics") {
            const target = args.appId ?? null;
            fixture.invocations.push(target);
            if (target === "antigravity") {
              await new Promise<void>((resolve) => {
                fixture.finishFirst = resolve;
              });
            }
            return {
              generatedAt: new Date().toISOString(),
              targetAppName: target || "GLOBAL",
              effectiveProxy: null,
              summaryStatus: "healthy",
              items: [],
              markdown: "TEST",
            };
          }
          if (command === "get_config") return config;
          if (["scan_installed_apps", "get_runtime_statuses", "detect_local_proxies"].includes(command)) return [];
          if (command === "get_config_path") return "";
          if (command === "get_system_proxy") return { enabled: false, server: null, bypass: null };
          throw new Error(`Unexpected command: ${command}`);
        },
      },
    });
  }, desktopConfig);
  await page.goto("/");
  const diagnose = page.getByTitle("诊断此应用的代理链路");
  await diagnose.first().click();
  await expect(page.getByRole("button", { name: "正在分层检测..." })).toBeDisabled();
  await page.getByRole("button", { name: "应用管理", exact: true }).click();
  await diagnose.nth(1).click();
  await expect(page.getByText("诊断目标：claude-desktop")).toBeVisible();

  const invocations = await page.evaluate(async () => {
    const fixture = (window as Window & {
      __diagnosticFixture: { invocations: (string | null)[]; finishFirst: () => void };
    }).__diagnosticFixture;
    fixture.finishFirst();
    await new Promise((resolve) => setTimeout(resolve, 0));
    return fixture.invocations;
  });
  expect(invocations).toEqual(["antigravity", "claude-desktop"]);
  await expect(page.getByText("诊断目标：claude-desktop")).toBeVisible();

  await page.getByRole("button", { name: "应用管理", exact: true }).click();
  await page.getByRole("button", { name: "网络诊断", exact: true }).click();
  await expect(page.locator("select").first()).toHaveValue("");
});
