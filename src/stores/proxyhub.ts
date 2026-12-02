import { defineStore } from "pinia";
import { computed, ref } from "vue";
import { api, isTauriRuntime } from "../api/tauri";
import { cloneAppProfile, exportPreviewConfig, importPreviewConfig } from "../config";
import type {
  AppProfile,
  AppRuntimeStatus,
  ClashConfig,
  ClashStatus,
  DetectedProxyPort,
  DiagnosticReport,
  DiscoveredAppResult,
  GlobalProxyConfig,
  LaunchConflictChoice,
  LaunchResult,
  LogAnalysisResult,
  ProxyHubConfig,
  SystemProxyInfo,
  UiPreferences,
} from "../types";

export interface ToastNotice {
  id: number;
  type: "success" | "warning" | "error" | "info";
  text: string;
}

const FALLBACK_MOCK_CONFIG: ProxyHubConfig = {
  schemaVersion: 1,
  globalProxy: {
    protocol: "http",
    host: "127.0.0.1",
    port: 7897,
    username: "",
    password: "",
    noProxy: ["localhost", "127.0.0.1", "::1"],
  },
  clash: {
    enabled: true,
    controllerUrl: "http://127.0.0.1:9090",
    secret: "",
  },
  preferences: {
    minimizeToTray: true,
    warnOnStaleProcess: true,
  },
  apps: [
    {
      id: "antigravity",
      name: "Antigravity",
      kind: "gui",
      iconText: "A",
      accentColor: "#4f46e5",
      description: "Google Antigravity AI IDE（建议启用进程级本地代理避免登录 EOF / TLS 失败）",
      executablePath: "",
      cliCommand: "",
      proxyMode: "local_proxy",
      customProxy: null,
      extraArgs: [],
      extraEnv: {},
      processNames: ["Antigravity.exe"],
      singleInstanceWarning: true,
      passChromiumProxyFlag: true,
      builtin: true,
    },
    {
      id: "claude-desktop",
      name: "Claude Desktop",
      kind: "gui",
      iconText: "C",
      accentColor: "#d97706",
      description: "Anthropic Claude 桌面客户端（常需独立代理节点）",
      executablePath: "",
      cliCommand: "",
      proxyMode: "custom",
      customProxy: {
        protocol: "http",
        host: "127.0.0.1",
        port: 7897,
        username: "",
        password: "",
        noProxy: ["localhost", "127.0.0.1", "::1"],
      },
      extraArgs: [],
      extraEnv: {},
      processNames: ["Claude.exe"],
      singleInstanceWarning: true,
      passChromiumProxyFlag: true,
      builtin: true,
    },
    {
      id: "codex-cli",
      name: "Codex CLI",
      kind: "cli",
      iconText: ">_",
      accentColor: "#0f766e",
      description: "OpenAI Codex 命令行工具",
      executablePath: "",
      cliCommand: "codex",
      proxyMode: "local_proxy",
      customProxy: null,
      extraArgs: [],
      extraEnv: {},
      processNames: ["codex.exe"],
      singleInstanceWarning: false,
      passChromiumProxyFlag: false,
      builtin: true,
    },
    {
      id: "cursor",
      name: "Cursor",
      kind: "gui",
      iconText: "◈",
      accentColor: "#2563eb",
      description: "Cursor AI 代码编辑器",
      executablePath: "",
      cliCommand: "",
      proxyMode: "system",
      customProxy: null,
      extraArgs: [],
      extraEnv: {},
      processNames: ["Cursor.exe"],
      singleInstanceWarning: true,
      passChromiumProxyFlag: false,
      builtin: true,
    },
    {
      id: "gemini-cli",
      name: "Gemini CLI",
      kind: "cli",
      iconText: "✦",
      accentColor: "#7c3aed",
      description: "Google Gemini 命令行工具",
      executablePath: "",
      cliCommand: "gemini",
      proxyMode: "local_proxy",
      customProxy: null,
      extraArgs: [],
      extraEnv: { NODE_USE_ENV_PROXY: "1" },
      processNames: ["gemini.exe"],
      singleInstanceWarning: false,
      passChromiumProxyFlag: false,
      builtin: true,
    },
    {
      id: "opencode",
      name: "OpenCode",
      kind: "cli",
      iconText: "O",
      accentColor: "#334155",
      description: "OpenCode 终端 AI 助手",
      executablePath: "",
      cliCommand: "opencode",
      proxyMode: "direct",
      customProxy: null,
      extraArgs: [],
      extraEnv: {},
      processNames: ["opencode.exe"],
      singleInstanceWarning: false,
      passChromiumProxyFlag: false,
      builtin: true,
    },
  ],
};

export const useProxyHubStore = defineStore("proxyhub", () => {
  const config = ref<ProxyHubConfig>(structuredClone(FALLBACK_MOCK_CONFIG));
  const configPath = ref<string>("");
  const startupPhase = ref<"idle" | "loading" | "failed" | "retrying" | "ready">(
    isTauriRuntime() ? "idle" : "ready"
  );
  // A conflict is sticky until the user elects to discard unsaved drafts. Keep the
  // editor mounted so they can copy their work; don't replay a rejected request.
  const revisionConflict = ref(false);
  const reloadingConflict = ref(false);
  const reloadConflictError = ref(false);
  const configEpoch = ref(0);
  const scanning = ref(false);
  const probingPorts = ref(false);
  const runningDiagnostics = ref(false);
  const checkingClash = ref(false);

  const discoveryMap = ref<Record<string, DiscoveredAppResult>>({});
  const runtimeMap = ref<Record<string, AppRuntimeStatus>>({});
  const systemProxy = ref<SystemProxyInfo | null>(null);
  const detectedPorts = ref<DetectedProxyPort[]>([]);
  const clashStatus = ref<ClashStatus | null>(null);
  const diagnosticReport = ref<DiagnosticReport | null>(null);
  const logAnalysis = ref<LogAnalysisResult | null>(null);
  const toasts = ref<ToastNotice[]>([]);

  const isDesktop = computed(() => isTauriRuntime());

  const totalAppsCount = computed(() => config.value.apps.length);
  const independentProxyCount = computed(
    () =>
      config.value.apps.filter(
        (a) => a.proxyMode === "local_proxy" || a.proxyMode === "custom"
      ).length
  );
  const installedCount = computed(
    () =>
      Object.values(discoveryMap.value).filter((d) => d.installed).length ||
      config.value.apps.filter((a) => a.executablePath.trim().length > 0).length
  );
  const defaultPortOnline = computed(() =>
    detectedPorts.value.some((p) => p.port === config.value.globalProxy.port)
  );

  let toastSeq = 1;
  function notify(type: ToastNotice["type"], text: string) {
    const id = toastSeq++;
    toasts.value.push({ id, type, text });
    setTimeout(() => {
      toasts.value = toasts.value.filter((t) => t.id !== id);
    }, 4200);
  }

  function dismissToast(id: number) {
    toasts.value = toasts.value.filter((t) => t.id !== id);
  }

  // The native lock orders disk commits, not delivery of full-config IPC replies.
  // Apply every native config snapshot in the same lane as its source operation.
  // Never carry a rejected save into the next task; independent probes stay parallel.
  let configTail: Promise<void> = Promise.resolve();

  function inConfigOrder<T>(task: () => Promise<T>): Promise<T> {
    const result = configTail.then(task);
    configTail = result.then(() => {}, () => {});
    return result;
  }

  const conflictNotice = "磁盘上的配置已更改，本次操作未保存。请重新读取后再编辑。";

  function inWriteOrder<T>(task: () => Promise<T>): Promise<T> {
    // Reject at enqueue as well as at execution. A click made while the reload
    // was pending must not apply an old form against the newly loaded revision.
    if (revisionConflict.value) return Promise.reject(new Error(conflictNotice));
    const epoch = configEpoch.value;
    return inConfigOrder(async () => {
      if (startupPhase.value !== "ready") throw new Error("请先恢复本地配置");
      if (revisionConflict.value || epoch !== configEpoch.value) throw new Error(conflictNotice);
      try {
        return await task();
      } catch (err) {
        const message = err instanceof Error ? err.message : String(err);
        if (!message.startsWith("CONFIG_REVISION_CONFLICT:")) throw err;
        revisionConflict.value = true;
        throw new Error(conflictNotice);
      }
    });
  }

  function acceptConfig(write: () => Promise<ProxyHubConfig>) {
    return inWriteOrder(async () => {
      const committed = await write();
      config.value = committed;
      return committed;
    });
  }

  async function reloadConflictedConfig(): Promise<boolean> {
    if (!revisionConflict.value || reloadingConflict.value) return false;
    reloadingConflict.value = true;
    reloadConflictError.value = false;
    try {
      await inConfigOrder(async () => {
        const current = await api.reloadConflictedConfig();
        config.value = current;
        ++configEpoch.value;
        discoveryMap.value = {};
        runtimeMap.value = {};
        diagnosticReport.value = null;
        ++latestDiagnosticRun;
        runningDiagnostics.value = false;
        clashStatus.value = null;
        revisionConflict.value = false;
      });
      notify("success", "已重新读取配置，未重试之前的保存。");
      // Refresh display data only. Reload is not consent to persist new paths.
      void Promise.all([scanApps(false, true), refreshRuntimeStatuses(), detectPorts(true)]);
      return true;
    } catch {
      // Don't display parser input, paths other than configPath, or secrets.
      reloadConflictError.value = true;
      return false;
    } finally {
      reloadingConflict.value = false;
    }
  }

  async function initialize(): Promise<boolean> {
    if (startupPhase.value === "ready") return true;
    if (startupPhase.value === "loading" || startupPhase.value === "retrying") return false;
    startupPhase.value = startupPhase.value === "failed" ? "retrying" : "loading";

    // The path aids recovery even if the config read fails. The system-proxy probe
    // is optional and must not prevent a valid config from unlocking the workspace.
    void api.getConfigPath().then(path => { configPath.value = path; }).catch(() => {});
    let cfg: ProxyHubConfig;
    try {
      cfg = await inConfigOrder(api.getConfig);
    } catch {
      // IPC errors can contain excerpts of the config, potentially including secrets.
      // Keep an actionable recovery state instead of showing raw text or preview data.
      startupPhase.value = "failed";
      return false;
    }

    config.value = cfg;
    startupPhase.value = "ready";
    // The apply-path scan can write to disk and must run only after a successful read.
    void Promise.all([
      scanApps(true, true),
      refreshRuntimeStatuses(),
      detectPorts(true),
      cfg.clash.enabled ? refreshClashStatus(true) : Promise.resolve(),
    ]);
    return true;
  }

  async function scanApps(applyDetectedPaths = true, silent = false) {
    if (!isTauriRuntime() || startupPhase.value !== "ready") return;
    scanning.value = true;
    try {
      const results = applyDetectedPaths
        ? await inWriteOrder(async () => {
            const found = await api.scanInstalledApps(true);
            // This command can persist detected paths. Keep its follow-up read
            // inside the same operation so it cannot undo a later save/import.
            config.value = await api.getConfig();
            return found;
          })
        : await api.scanInstalledApps(false);
      const next: Record<string, DiscoveredAppResult> = {};
      for (const r of results) {
        next[r.appId] = r;
      }
      discoveryMap.value = next;
      const foundCount = results.filter((r) => r.installed).length;
      if (!silent) {
        notify("success", `扫描完成：检测到 ${foundCount} 个已安装 AI 工具`);
      }
    } catch (err) {
      if (!silent) notify("error", `扫描应用失败: ${String(err)}`);
    } finally {
      scanning.value = false;
    }
  }

  async function refreshRuntimeStatuses() {
    if (!isTauriRuntime()) return;
    try {
      const statuses = await api.getRuntimeStatuses();
      const next: Record<string, AppRuntimeStatus> = {};
      for (const s of statuses) {
        next[s.appId] = s;
      }
      runtimeMap.value = next;
    } catch {
      // ignore background refresh errors
    }
  }

  async function saveGlobalProxy(nextProxy: GlobalProxyConfig) {
    if (!isTauriRuntime()) {
      config.value.globalProxy = structuredClone(nextProxy);
      notify("success", "已保存默认代理配置（预览模式）");
      return;
    }
    try {
      await acceptConfig(() => api.updateGlobalProxy(nextProxy));
      notify("success", `默认代理已更新为 ${nextProxy.host}:${nextProxy.port}`);
      void detectPorts(true);
    } catch (err) {
      notify("error", `保存失败: ${String(err)}`);
    }
  }

  async function saveClashConfig(nextClash: ClashConfig) {
    if (!isTauriRuntime()) {
      config.value.clash = structuredClone(nextClash);
      notify("success", "已保存 Clash 联动配置（预览模式）");
      return;
    }
    try {
      await acceptConfig(() => api.updateClashConfig(nextClash));
      notify("success", "已保存 Clash 联动配置");
      if (nextClash.enabled) {
        await refreshClashStatus(false);
      }
    } catch (err) {
      notify("error", `保存 Clash 配置失败: ${String(err)}`);
    }
  }

  async function savePreferences(prefs: UiPreferences) {
    if (!isTauriRuntime()) {
      config.value.preferences = structuredClone(prefs);
      return;
    }
    try {
      await acceptConfig(() => api.updatePreferences(prefs));
      notify("success", "偏好设置已保存");
    } catch (err) {
      notify("error", `保存偏好失败: ${String(err)}`);
    }
  }

  let nextPreviewAppNumber = 1;

  async function upsertApp(app: AppProfile): Promise<boolean> {
    if (!isTauriRuntime()) {
      const draft = cloneAppProfile(app);
      if (!draft.id.trim()) {
        do {
          draft.id = `preview-app-${nextPreviewAppNumber++}`;
        } while (config.value.apps.some((existing) => existing.id === draft.id));
      }
      const idx = config.value.apps.findIndex((existing) => existing.id === draft.id);
      if (idx >= 0) {
        config.value.apps[idx] = draft;
      } else {
        config.value.apps.push(draft);
      }
      notify("success", `已保存 ${draft.name}`);
      return true;
    }
    try {
      await acceptConfig(() => api.upsertApp(app));
      notify("success", `已保存 ${app.name} 配置`);
      void Promise.all([scanApps(false, true), refreshRuntimeStatuses()]);
      return true;
    } catch (err) {
      notify("error", `保存应用失败: ${String(err)}`);
      return false;
    }
  }

  async function deleteApp(appId: string, name: string): Promise<boolean> {
    if (!isTauriRuntime()) {
      config.value.apps = config.value.apps.filter((a) => a.id !== appId);
      notify("info", `已删除 ${name}`);
      return true;
    }
    try {
      await acceptConfig(() => api.deleteApp(appId));
      notify("info", `已删除 ${name}`);
      return true;
    } catch (err) {
      notify("error", `删除失败: ${String(err)}`);
      return false;
    }
  }

  async function launchApp(appId: string, choice: LaunchConflictChoice = "check"): Promise<LaunchResult> {
    if (!isTauriRuntime()) {
      const res: LaunchResult = {
        status: "launched",
        message: "浏览器预览模式：请在桌面端运行以启动本地进程",
        pid: null,
        effectiveProxy: `${config.value.globalProxy.protocol}://${config.value.globalProxy.host}:${config.value.globalProxy.port}`,
        runningInstances: [],
      };
      notify("info", res.message);
      return res;
    }
    try {
      // Launch with the settings committed by earlier clicks, not a stale proxy.
      await configTail;
      const result = await api.launchConfiguredApp(appId, choice);
      if (result.status === "launched") {
        notify("success", result.message);
        setTimeout(() => void refreshRuntimeStatuses(), 800);
      } else if (result.status === "error") {
        notify("error", result.message);
      }
      return result;
    } catch (err) {
      const msg = `启动失败: ${String(err)}`;
      notify("error", msg);
      return {
        status: "error",
        message: msg,
        pid: null,
        effectiveProxy: null,
        runningInstances: [],
      };
    }
  }

  async function createShortcut(appId: string) {
    if (!isTauriRuntime()) {
      notify("info", "请在 Tauri 桌面端生成桌面快捷方式");
      return;
    }
    try {
      const res = await api.generateAppShortcut(appId);
      notify("success", res.message);
    } catch (err) {
      notify("error", String(err));
    }
  }

  async function createCliShim(appId: string) {
    if (!isTauriRuntime()) {
      notify("info", "请在 Tauri 桌面端生成 CLI 包装脚本");
      return;
    }
    try {
      const res = await api.generateCliShim(appId);
      notify("success", res.message);
    } catch (err) {
      notify("error", String(err));
    }
  }

  async function detectPorts(silent = false) {
    if (!isTauriRuntime()) return;
    probingPorts.value = true;
    try {
      detectedPorts.value = await api.detectLocalProxies();
      systemProxy.value = await api.getSystemProxy();
      if (!silent) {
        if (detectedPorts.value.length > 0) {
          notify(
            "success",
            `探测到 ${detectedPorts.value.length} 个活跃本地代理端口：${detectedPorts.value
              .map((p) => p.port)
              .join(", ")}`
          );
        } else {
          notify("warning", "未探测到常见本地代理端口，请确认代理客户端已启动");
        }
      }
    } catch (err) {
      if (!silent) notify("error", `探测端口失败: ${String(err)}`);
    } finally {
      probingPorts.value = false;
    }
  }

  async function refreshClashStatus(silent = false) {
    if (!isTauriRuntime()) return;
    checkingClash.value = true;
    try {
      clashStatus.value = await api.checkClashStatus();
      if (!silent) {
        if (clashStatus.value.reachable) {
          notify("success", "已成功连接 Clash / Mihomo External Controller");
        } else {
          notify("warning", clashStatus.value.error ?? "未连接到 Clash Controller");
        }
      }
    } catch (err) {
      if (!silent) notify("error", `检测 Clash 失败: ${String(err)}`);
    } finally {
      checkingClash.value = false;
    }
  }

  let latestDiagnosticRun = 0;

  async function runDiagnostics(appId: string | null) {
    if (!isTauriRuntime()) {
      notify("info", "请在桌面客户端中运行真实网络诊断");
      return;
    }
    const run = ++latestDiagnosticRun;
    runningDiagnostics.value = true;
    diagnosticReport.value = null;
    try {
      const result = await api.runDiagnostics(appId);
      if (run !== latestDiagnosticRun) return;
      diagnosticReport.value = result;
      notify("success", "网络分层诊断已完成");
    } catch (err) {
      if (run === latestDiagnosticRun) notify("error", `网络诊断失败: ${String(err)}`);
    } finally {
      if (run === latestDiagnosticRun) runningDiagnostics.value = false;
    }
  }

  async function analyzeLog(logText: string) {
    if (!logText.trim()) {
      notify("warning", "请先粘贴报错日志内容");
      return;
    }
    if (!isTauriRuntime()) {
      notify("info", "请在桌面端运行日志分析");
      return;
    }
    try {
      logAnalysis.value = await api.analyzeLogText(logText);
    } catch (err) {
      notify("error", `日志分析失败: ${String(err)}`);
    }
  }

  async function getExportJson(sanitize = true): Promise<string> {
    if (!isTauriRuntime()) {
      return exportPreviewConfig(config.value, sanitize);
    }
    return inConfigOrder(() => api.exportConfigString(sanitize));
  }

  async function importConfigFromString(raw: string) {
    try {
      if (!isTauriRuntime()) {
        const imported = importPreviewConfig(raw);
        config.value = imported;
        notify("success", "配置已导入（预览模式）");
        return;
      }
      await acceptConfig(() => api.importConfigString(raw));
      notify("success", "配置已成功导入并保存");
      await Promise.all([scanApps(false, true), refreshRuntimeStatuses()]);
    } catch (err) {
      notify("error", `导入配置失败: ${String(err)}`);
    }
  }

  return {
    config,
    configPath,
    startupPhase,
    revisionConflict,
    reloadingConflict,
    reloadConflictError,
    configEpoch,
    reloadConflictedConfig,
    scanning,
    probingPorts,
    runningDiagnostics,
    checkingClash,
    discoveryMap,
    runtimeMap,
    systemProxy,
    detectedPorts,
    clashStatus,
    diagnosticReport,
    logAnalysis,
    toasts,
    isDesktop,
    totalAppsCount,
    independentProxyCount,
    installedCount,
    defaultPortOnline,
    notify,
    dismissToast,
    initialize,
    scanApps,
    refreshRuntimeStatuses,
    saveGlobalProxy,
    saveClashConfig,
    savePreferences,
    upsertApp,
    deleteApp,
    launchApp,
    createShortcut,
    createCliShim,
    detectPorts,
    refreshClashStatus,
    runDiagnostics,
    analyzeLog,
    getExportJson,
    importConfigFromString,
  };
});
