import { invoke } from "@tauri-apps/api/core";
import { open, save } from "@tauri-apps/plugin-dialog";
import type {
  AppProfile,
  AppRuntimeStatus,
  ArtifactCreatedResult,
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

export function isTauriRuntime(): boolean {
  return typeof window !== "undefined" && "__TAURI_INTERNALS__" in window;
}

export const api = {
  getConfig: () => invoke<ProxyHubConfig>("get_config"),
  reloadConflictedConfig: () => invoke<ProxyHubConfig>("get_config", { reloadConflict: true }),
  getConfigPath: () => invoke<string>("get_config_path"),
  updateGlobalProxy: (globalProxy: GlobalProxyConfig) =>
    invoke<ProxyHubConfig>("update_global_proxy", { globalProxy }),
  updateClashConfig: (clash: ClashConfig) =>
    invoke<ProxyHubConfig>("update_clash_config", { clash }),
  updatePreferences: (preferences: UiPreferences) =>
    invoke<ProxyHubConfig>("update_preferences", { preferences }),
  upsertApp: (app: AppProfile) => invoke<ProxyHubConfig>("upsert_app", { app }),
  deleteApp: (appId: string) => invoke<ProxyHubConfig>("delete_app", { appId }),
  scanInstalledApps: (applyDetectedPaths: boolean) =>
    invoke<DiscoveredAppResult[]>("scan_installed_apps", { applyDetectedPaths }),
  getRuntimeStatuses: () => invoke<AppRuntimeStatus[]>("get_runtime_statuses"),
  launchConfiguredApp: (appId: string, choice: LaunchConflictChoice) =>
    invoke<LaunchResult>("launch_configured_app", {
      appId,
      forceRestart: choice === "restart",
      allowExisting: choice === "keep-existing",
    }),
  stopRunningApp: (appId: string) => invoke<number>("stop_running_app", { appId }),
  generateAppShortcut: (appId: string) =>
    invoke<ArtifactCreatedResult>("generate_app_shortcut", { appId }),
  generateCliShim: (appId: string) =>
    invoke<ArtifactCreatedResult>("generate_cli_shim", { appId }),
  getSystemProxy: () => invoke<SystemProxyInfo>("get_system_proxy"),
  detectLocalProxies: () => invoke<DetectedProxyPort[]>("detect_local_proxies"),
  checkClashStatus: () => invoke<ClashStatus>("check_clash_status"),
  runDiagnostics: (appId: string | null) =>
    invoke<DiagnosticReport>("run_diagnostics", { appId }),
  analyzeLogText: (logText: string) =>
    invoke<LogAnalysisResult>("analyze_log_text", { logText }),
  exportConfigString: (sanitize: boolean) =>
    invoke<string>("export_config_string", { sanitize }),
  importConfigString: (jsonContent: string) =>
    invoke<ProxyHubConfig>("import_config_string", { jsonContent }),
  saveTextFile: (path: string, content: string) =>
    invoke<void>("save_text_file", { path, content }),
  readTextFile: (path: string) => invoke<string>("read_text_file", { path }),

  async pickExecutableFile(): Promise<string | null> {
    if (!isTauriRuntime()) return null;
    const selected = await open({
      multiple: false,
      directory: false,
      title: "选择应用程序可执行文件",
      filters: [
        { name: "可执行文件", extensions: ["exe", "cmd", "bat", "ps1"] },
        { name: "所有文件", extensions: ["*"] },
      ],
    });
    return typeof selected === "string" ? selected : null;
  },

  async pickJsonImportFile(): Promise<string | null> {
    if (!isTauriRuntime()) return null;
    const selected = await open({
      multiple: false,
      directory: false,
      title: "选择 ProxyHub 配置文件",
      filters: [{ name: "JSON 配置", extensions: ["json"] }],
    });
    return typeof selected === "string" ? selected : null;
  },

  async pickSaveFile(defaultName: string, extension: string, filterName: string): Promise<string | null> {
    if (!isTauriRuntime()) return null;
    const selected = await save({
      defaultPath: defaultName,
      filters: [{ name: filterName, extensions: [extension] }],
    });
    return selected ?? null;
  },
};
