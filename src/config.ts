import type { AppProfile, ProxyHubConfig } from "./types";

// Profiles are JSON data, but the Pinia view can contain nested Vue proxies.
export function cloneAppProfile(app: AppProfile): AppProfile {
  return {
    ...app,
    customProxy: app.customProxy
      ? { ...app.customProxy, noProxy: [...app.customProxy.noProxy] }
      : null,
    extraArgs: [...app.extraArgs],
    extraEnv: { ...app.extraEnv },
    processNames: [...app.processNames],
  };
}

function redact(secret: string): string {
  return secret ? "***REDACTED***" : "";
}

export function exportPreviewConfig(config: ProxyHubConfig, sanitize: boolean): string {
  // Match the native exporter: redact only the documented credential fields.
  const output = sanitize
    ? {
        ...config,
        globalProxy: { ...config.globalProxy, password: redact(config.globalProxy.password) },
        clash: { ...config.clash, secret: redact(config.clash.secret) },
        apps: config.apps.map((app) => ({
          ...app,
          customProxy: app.customProxy
            ? { ...app.customProxy, password: redact(app.customProxy.password) }
            : null,
        })),
      }
    : config;
  return JSON.stringify(output, null, 2);
}

const CURRENT_SCHEMA_VERSION = 1;

function invalid(field: string): never {
  throw new Error(`配置字段无效: ${field}`);
}

function object(value: unknown, field: string): Record<string, unknown> {
  if (value === null || typeof value !== "object" || Array.isArray(value)) invalid(field);
  return value as Record<string, unknown>;
}

function string(value: unknown, field: string): string {
  if (typeof value !== "string") invalid(field);
  return value;
}

function strings(value: unknown, field: string): string[] {
  if (!Array.isArray(value) || !value.every((item) => typeof item === "string")) invalid(field);
  return value;
}

function boolean(value: unknown, field: string): boolean {
  if (typeof value !== "boolean") invalid(field);
  return value;
}

function unsigned(value: unknown, max: number, field: string): number {
  if (typeof value !== "number" || !Number.isInteger(value) || value < 0 || value > max) {
    invalid(field);
  }
  return value;
}

function oneOf<const T extends string>(value: unknown, allowed: readonly T[], field: string): T {
  const match = allowed.find((item) => item === value);
  if (match === undefined) invalid(field);
  return match;
}

function withDefault(value: unknown, fallback: unknown): unknown {
  return value === undefined ? fallback : value;
}

function parseProxy(value: unknown, field: string, allowMissingNoProxy: boolean) {
  const proxy = object(value, field);
  return {
    protocol: oneOf(proxy.protocol, ["http", "https", "socks5"], `${field}.protocol`),
    host: string(proxy.host, `${field}.host`),
    port: unsigned(proxy.port, 65535, `${field}.port`),
    username: string(withDefault(proxy.username, ""), `${field}.username`),
    password: string(withDefault(proxy.password, ""), `${field}.password`),
    noProxy: strings(
      allowMissingNoProxy ? withDefault(proxy.noProxy, []) : proxy.noProxy,
      `${field}.noProxy`,
    ),
  };
}

function parseApp(value: unknown, index: number): AppProfile {
  const field = `apps[${index}]`;
  const app = object(value, field);
  const extraEnv = object(withDefault(app.extraEnv, {}), `${field}.extraEnv`);
  return {
    id: string(app.id, `${field}.id`),
    name: string(app.name, `${field}.name`),
    kind: oneOf(app.kind, ["gui", "cli"], `${field}.kind`),
    iconText: string(app.iconText, `${field}.iconText`),
    accentColor: string(app.accentColor, `${field}.accentColor`),
    description: string(withDefault(app.description, ""), `${field}.description`),
    executablePath: string(withDefault(app.executablePath, ""), `${field}.executablePath`),
    cliCommand: string(withDefault(app.cliCommand, ""), `${field}.cliCommand`),
    proxyMode: oneOf(app.proxyMode, ["local_proxy", "custom", "system", "direct"], `${field}.proxyMode`),
    customProxy: app.customProxy == null ? null : parseProxy(app.customProxy, `${field}.customProxy`, true),
    extraArgs: strings(withDefault(app.extraArgs, []), `${field}.extraArgs`),
    extraEnv: Object.fromEntries(
      Object.entries(extraEnv).map(([key, entry]) => [key, string(entry, `${field}.extraEnv`)]),
    ),
    processNames: strings(withDefault(app.processNames, []), `${field}.processNames`),
    singleInstanceWarning: boolean(withDefault(app.singleInstanceWarning, false), `${field}.singleInstanceWarning`),
    passChromiumProxyFlag: boolean(withDefault(app.passChromiumProxyFlag, false), `${field}.passChromiumProxyFlag`),
    builtin: boolean(withDefault(app.builtin, false), `${field}.builtin`),
  };
}

/** Validate and normalize preview imports before replacing any current state. */
export function importPreviewConfig(raw: string): ProxyHubConfig {
  let decoded: unknown;
  try {
    decoded = JSON.parse(raw);
  } catch {
    // Do not include any raw credential-bearing input in error notices.
    throw new Error("JSON 格式无效");
  }

  const config = object(decoded, "config");
  const schemaVersion = unsigned(config.schemaVersion, 0xffffffff, "schemaVersion");
  if (schemaVersion > CURRENT_SCHEMA_VERSION) throw new Error(`不支持的配置版本: ${schemaVersion}`);

  const globalProxy = parseProxy(config.globalProxy, "globalProxy", false);
  if (!globalProxy.host.trim()) invalid("globalProxy.host");
  if (globalProxy.port === 0) invalid("globalProxy.port");

  const clash = object(config.clash, "clash");
  const preferences = object(withDefault(config.preferences, {}), "preferences");
  if (!Array.isArray(config.apps)) invalid("apps");
  const apps = config.apps.map(parseApp);
  const ids = new Set<string>();
  for (const app of apps) {
    if (!app.id.trim()) throw new Error("导入配置中的应用 ID 不能为空");
    if (ids.has(app.id)) throw new Error("导入配置包含重复的应用 ID");
    ids.add(app.id);
  }

  return {
    schemaVersion: CURRENT_SCHEMA_VERSION,
    globalProxy,
    clash: {
      enabled: boolean(clash.enabled, "clash.enabled"),
      controllerUrl: string(clash.controllerUrl, "clash.controllerUrl"),
      secret: string(withDefault(clash.secret, ""), "clash.secret"),
    },
    preferences: {
      minimizeToTray: boolean(withDefault(preferences.minimizeToTray, true), "preferences.minimizeToTray"),
      warnOnStaleProcess: boolean(withDefault(preferences.warnOnStaleProcess, true), "preferences.warnOnStaleProcess"),
    },
    apps,
  };
}
