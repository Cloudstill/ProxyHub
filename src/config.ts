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
