import { expect, test, type Page } from "@playwright/test";

const app = {
  id: "fixture",
  name: "Fixture",
  kind: "gui",
  iconText: "F",
  accentColor: "#4f46e5",
  description: "Original",
  executablePath: "",
  cliCommand: "",
  proxyMode: "local_proxy",
  customProxy: {
    protocol: "http", host: "127.0.0.1", port: 8899, username: "",
    password: "", noProxy: ["localhost"],
  },
  extraArgs: ["--name=two words", "C:\\Program Files\\Fixture", ""],
  extraEnv: { LABEL: "  leading and trailing  ", MULTILINE: "one\ntwo" },
  processNames: [],
  singleInstanceWarning: false,
  passChromiumProxyFlag: false,
  builtin: false,
};

const config = {
  schemaVersion: 1,
  globalProxy: { protocol: "http", host: "127.0.0.1", port: 7897, username: "", password: "", noProxy: [] },
  clash: { enabled: false, controllerUrl: "http://127.0.0.1:9090", secret: "" },
  preferences: { minimizeToTray: true, warnOnStaleProcess: true },
  apps: [app],
};

type Fixture = {
  failEdit: boolean;
  failDelete: boolean;
  failWrite: boolean;
  finishSave: null | ((path: string | null) => void);
  finishOpen: Array<(path: string | null) => void>;
  calls: Array<{ command: string; args: Record<string, unknown> }>;
};

async function mockDesktop(page: Page) {
  await page.addInitScript((initial) => {
    let current = initial;
    const state: Fixture = {
      failEdit: true, failDelete: true, failWrite: false, finishSave: null, finishOpen: [], calls: [],
    };
    Object.defineProperty(window, "__rendererFixture", { value: state });
    Object.defineProperty(window, "__TAURI_INTERNALS__", {
      value: {
        async invoke(command: string, args: Record<string, unknown> = {}) {
          state.calls.push({ command, args });
          switch (command) {
            case "get_config": return current;
            case "get_config_path": return "/fixture/config.json";
            case "get_system_proxy": return { enabled: false, server: null, bypass: null };
            case "scan_installed_apps":
            case "get_runtime_statuses":
            case "detect_local_proxies": return [];
            case "upsert_app":
              if (state.failEdit) throw new Error("fixture rejects save");
              current = { ...current, apps: [args.app as typeof initial.apps[number]] };
              return current;
            case "delete_app":
              if (state.failDelete) throw new Error("fixture rejects delete");
              current = { ...current, apps: [] };
              return current;
            case "update_preferences":
              current = { ...current, preferences: args.preferences as typeof initial.preferences };
              return current;
            case "export_config_string":
              return args.sanitize ? '{"secret":"***REDACTED***"}' : '{"secret":"DUMMY_EXPORT_VALUE"}';
            case "plugin:dialog|open":
              return new Promise<string | null>((resolve) => { state.finishOpen.push(resolve); });
            case "plugin:dialog|save":
              return new Promise<string | null>((resolve) => { state.finishSave = resolve; });
            case "save_text_file":
              if (state.failWrite) throw new Error("fixture rejects write");
              return undefined;
            default: throw new Error(`Unexpected command: ${command}`);
          }
        },
      },
    });
  }, config);
  await page.goto("/");
  await expect(page.getByText("Fixture", { exact: true })).toBeVisible();
}

test("failed app changes retain the draft; retry preserves structured arguments", async ({ page }) => {
  await mockDesktop(page);
  await page.getByTitle("编辑配置").click();
  await page.getByPlaceholder("可选的应用说明").fill("Updated draft");
  const save = page.getByRole("button", { name: "保存配置", exact: true });
  await save.click();
  await expect(page.getByText(/保存应用失败/)).toBeVisible();
  await expect(page.getByPlaceholder("可选的应用说明")).toHaveValue("Updated draft");
  const args = page.getByLabel("附加命令行参数（JSON 数组）");
  await expect(args).toHaveValue(JSON.stringify(app.extraArgs));
  await args.fill('["ok", 3]');
  await save.click();
  await expect(args).toHaveAccessibleDescription(/JSON 字符串数组/);
  await args.fill(JSON.stringify(app.extraArgs));
  await page.evaluate(() => {
    (window as Window & { __rendererFixture: Fixture }).__rendererFixture.failEdit = false;
  });
  await save.click();
  await expect(save).not.toBeVisible();
  const calls = await page.evaluate(() =>
    (window as Window & { __rendererFixture: Fixture }).__rendererFixture.calls
      .filter((entry) => entry.command === "upsert_app"),
  );
  expect(calls).toHaveLength(2);
  expect(calls[1].args.app).toMatchObject({
    description: "Updated draft", extraArgs: app.extraArgs, extraEnv: app.extraEnv,
    customProxy: app.customProxy,
  });

  await page.getByTitle("编辑配置").click();
  const del = page.getByRole("button", { name: "删除应用", exact: true });
  await del.click();
  const confirmDelete = page.getByRole("button", { name: "确认删除配置", exact: true });
  await confirmDelete.click();
  await expect(page.getByText(/删除失败/)).toBeVisible();
  await expect(confirmDelete).toBeVisible();
  await page.evaluate(() => {
    (window as Window & { __rendererFixture: Fixture }).__rendererFixture.failDelete = false;
  });
  await confirmDelete.click();
  await expect(confirmDelete).not.toBeVisible();
  await expect(page.getByText("Fixture", { exact: true })).not.toBeVisible();
});

test("saving an unrelated preference does not overwrite proxy drafts", async ({ page }) => {
  await mockDesktop(page);
  await page.getByRole("button", { name: "代理设置", exact: true }).click();
  const port = page.getByRole("spinbutton");
  await port.fill("8899");
  await page.getByRole("checkbox", { name: /关闭主窗口时最小化/ }).uncheck();
  await expect(page.getByText("偏好设置已保存")).toBeVisible();
  await expect(port).toHaveValue("8899");
  await port.fill("65536");
  await page.getByRole("button", { name: "保存代理", exact: true }).click();
  await expect(page.getByText("请输入代理主机和 1–65535 的整数端口")).toBeVisible();
});

test("export keeps an immutable selected snapshot and reopens with redaction on", async ({ page }) => {
  await mockDesktop(page);
  const open = page.getByRole("button", { name: "导出配置 JSON", exact: true });
  await open.click();
  const sanitize = page.getByRole("checkbox", { name: /脱敏导出/ });
  const save = page.getByRole("button", { name: "保存为文件", exact: true });
  const close = page.getByRole("button", { name: "关闭配置导出" });
  await expect(page.locator("pre")).toContainText("***REDACTED***");
  await sanitize.uncheck();
  await expect(page.locator("pre")).toContainText("DUMMY_EXPORT_VALUE");
  await close.click();
  await open.click();
  await expect(sanitize).toBeChecked();
  await expect(page.locator("pre")).toContainText("***REDACTED***");
  await save.click();
  await expect(sanitize).toBeDisabled();
  await expect(save).toBeDisabled();
  await expect(close).toBeDisabled();
  await page.keyboard.press("Escape");
  await expect(page.getByRole("dialog", { name: "导出 ProxyHub 配置 JSON" })).toBeVisible();
  await page.evaluate(() => {
    const fixture = (window as Window & { __rendererFixture: Fixture }).__rendererFixture;
    fixture.failWrite = true;
    fixture.finishSave?.("/fixture/output.json");
  });
  await expect(page.getByRole("dialog").getByRole("alert")).toContainText("导出配置失败");
  await expect(save).toBeEnabled();
  const writes = await page.evaluate(() =>
    (window as Window & { __rendererFixture: Fixture }).__rendererFixture.calls
      .filter((entry) => entry.command === "save_text_file"),
  );
  expect(writes).toEqual([{
    command: "save_text_file", args: { path: "/fixture/output.json", content: '{"secret":"***REDACTED***"}' },
  }]);
});


test("preview assigns separate identities to new applications", async ({ page }) => {
  await page.goto("/");
  for (const name of ["Preview One", "Preview Two"]) {
    await page.getByRole("button", { name: "添加应用", exact: true }).click();
    await page.getByPlaceholder("例如 Antigravity / Claude").fill(name);
    await page.getByRole("button", { name: "保存配置", exact: true }).click();
    await expect(page.getByText(name, { exact: true })).toBeVisible();
  }
  await page.getByRole("button", { name: "导出配置 JSON", exact: true }).click();
  await expect(page.locator("pre")).toContainText("Preview Two");
  const exported = JSON.parse(await page.locator("pre").innerText());
  const added = exported.apps.filter((entry: { name: string }) => entry.name.startsWith("Preview "));
  expect(added).toHaveLength(2);
  expect(new Set(added.map((entry: { id: string }) => entry.id)).size).toBe(2);
});

test("an old executable picker cannot alter a reopened app draft", async ({ page }) => {
  await mockDesktop(page);
  const add = page.getByRole("button", { name: "添加应用", exact: true });
  const browse = page.getByRole("button", { name: "浏览", exact: true });
  const executable = page.getByPlaceholder("C:\\Users\\...\\App.exe");
  await add.click();
  await browse.click();
  await expect(browse).toBeDisabled();
  await page.getByRole("button", { name: "取消", exact: true }).click();
  await add.click();
  await browse.click();
  await expect(browse).toBeDisabled();
  await page.evaluate(() => {
    const fixture = (window as Window & { __rendererFixture: Fixture }).__rendererFixture;
    fixture.finishOpen[1]("/fixture/current.exe");
  });
  await expect(executable).toHaveValue("/fixture/current.exe");
  await page.evaluate(async () => {
    const fixture = (window as Window & { __rendererFixture: Fixture }).__rendererFixture;
    fixture.finishOpen[0]("/fixture/stale.exe");
    await new Promise((resolve) => setTimeout(resolve, 0));
  });
  await expect(executable).toHaveValue("/fixture/current.exe");
});

test("preview imports validate before replacing the current configuration", async ({ page }) => {
  await page.goto("/");
  const trigger = page.getByRole("button", { name: "导入 JSON", exact: true });
  const selectConfig = async (contents: unknown) => {
    const [chooser] = await Promise.all([page.waitForEvent("filechooser"), trigger.click()]);
    await chooser.setFiles({
      name: "config.json",
      mimeType: "application/json",
      buffer: Buffer.from(typeof contents === "string" ? contents : JSON.stringify(contents)),
    });
  };

  const existing = page.getByText("Antigravity", { exact: true });
  await expect(existing).toBeVisible();

  await selectConfig("{not valid JSON");
  await expect(page.getByText(/导入配置失败.*JSON 格式无效/)).toBeVisible();
  await expect(existing).toBeVisible();

  await selectConfig({ ...config, apps: [{ ...app, extraArgs: ["ok", 4] }] });
  await expect(page.getByText(/导入配置失败.*extraArgs/)).toBeVisible();
  await expect(existing).toBeVisible();

  await selectConfig({ ...config, apps: [app, { ...app, name: "Duplicate fixture" }] });
  await expect(page.getByText(/导入配置失败.*重复的应用 ID/)).toBeVisible();
  await expect(existing).toBeVisible();

  await selectConfig({ ...config, schemaVersion: 2 });
  await expect(page.getByText(/导入配置失败.*不支持的配置版本/)).toBeVisible();
  await expect(existing).toBeVisible();

  const expected = { ...config, apps: [app] };
  const { preferences: _preferences, ...noPreferences } = expected;
  await selectConfig({ ...noPreferences, schemaVersion: 0 });
  await expect(page.getByText("配置已导入（预览模式）")).toBeVisible();
  await expect(page.getByText("Fixture", { exact: true })).toBeVisible();
  await expect(existing).not.toBeVisible();
  const exportButton = page.getByRole("button", { name: "导出配置 JSON", exact: true });
  await exportButton.click();
  const preview = page.locator("pre");
  await expect(preview).toContainText('"schemaVersion": 1');
  const exported = JSON.parse(await preview.innerText());
  expect(exported).toEqual(expected);
  await page.reload();
  await expect(existing).toBeVisible();
  await selectConfig(exported);
  await expect(page.getByText("配置已导入（预览模式）")).toBeVisible();
  await expect(page.getByText("Fixture", { exact: true })).toBeVisible();
});
