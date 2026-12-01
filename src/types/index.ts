export type ProxyProtocol = "http" | "https" | "socks5";
export type ProxyMode = "local_proxy" | "custom" | "system" | "direct";
export type AppKind = "gui" | "cli";

export interface GlobalProxyConfig {
  protocol: ProxyProtocol;
  host: string;
  port: number;
  username: string;
  password: string;
  noProxy: string[];
}

export interface CustomProxyConfig {
  protocol: ProxyProtocol;
  host: string;
  port: number;
  username: string;
  password: string;
  noProxy: string[];
}

export interface ClashConfig {
  enabled: boolean;
  controllerUrl: string;
  secret: string;
}

export interface UiPreferences {
  minimizeToTray: boolean;
  warnOnStaleProcess: boolean;
}

export interface AppProfile {
  id: string;
  name: string;
  kind: AppKind;
  iconText: string;
  accentColor: string;
  description: string;
  executablePath: string;
  cliCommand: string;
  proxyMode: ProxyMode;
  customProxy: CustomProxyConfig | null;
  extraArgs: string[];
  extraEnv: Record<string, string>;
  processNames: string[];
  singleInstanceWarning: boolean;
  passChromiumProxyFlag: boolean;
  builtin: boolean;
}

export interface ProxyHubConfig {
  schemaVersion: number;
  globalProxy: GlobalProxyConfig;
  clash: ClashConfig;
  preferences: UiPreferences;
  apps: AppProfile[];
}

export interface DiscoveredAppResult {
  appId: string;
  detectedPath: string | null;
  source: string;
  installed: boolean;
}

export interface ProcessInstance {
  pid: number;
  name: string;
  exePath: string;
}

export interface AppRuntimeStatus {
  appId: string;
  running: boolean;
  instances: ProcessInstance[];
}

export type LaunchConflictChoice = "check" | "keep-existing" | "restart";

export interface LaunchResult {
  status: "launched" | "conflict" | "error";
  message: string;
  pid: number | null;
  effectiveProxy: string | null;
  runningInstances: ProcessInstance[];
}

export interface ArtifactCreatedResult {
  filePath: string;
  helperScriptPath: string | null;
  message: string;
}

export interface SystemProxyInfo {
  enabled: boolean;
  server: string | null;
  bypass: string | null;
}

export interface DetectedProxyPort {
  host: string;
  port: number;
  label: string;
  latencyMs: number;
}

export interface ClashStatus {
  reachable: boolean;
  controllerUrl: string;
  version: string | null;
  mode: string | null;
  mixedPort: number | null;
  httpPort: number | null;
  socksPort: number | null;
  recommendedPort: number | null;
  tunEnabled: boolean;
  fakeIpEnabled: boolean;
  warnings: string[];
  error: string | null;
}

export interface DiagnosticItem {
  id: string;
  category: string;
  title: string;
  status: "pass" | "warn" | "fail" | "info";
  latencyMs: number | null;
  detail: string;
  suggestion: string | null;
}

export interface DiagnosticReport {
  generatedAt: string;
  targetAppName: string;
  effectiveProxy: string | null;
  summaryStatus: "healthy" | "warning" | "critical";
  items: DiagnosticItem[];
  markdown: string;
}

export interface LogDiagnosisHit {
  ruleId: string;
  title: string;
  severity: "critical" | "warning" | "info";
  matchedSnippet: string;
  explanation: string;
  recommendations: string[];
}

export interface LogAnalysisResult {
  hits: LogDiagnosisHit[];
  summary: string;
}
