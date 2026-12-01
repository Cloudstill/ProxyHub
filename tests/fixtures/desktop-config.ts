import type { AppProfile, ProxyHubConfig } from "../../src/types";

const app: AppProfile = {
  id: "antigravity", name: "Antigravity fixture", kind: "gui", iconText: "A", accentColor: "#4f46e5",
  description: "", executablePath: "/fixture/gui", cliCommand: "", proxyMode: "system",
  customProxy: null, extraArgs: [], extraEnv: {}, processNames: [], singleInstanceWarning: true,
  passChromiumProxyFlag: false, builtin: false,
};

export const desktopConfig: ProxyHubConfig = {
  schemaVersion: 1,
  globalProxy: { protocol: "http", host: "127.0.0.1", port: 8123, username: "", password: "", noProxy: [] },
  clash: { enabled: false, controllerUrl: "http://localhost:9090", secret: "" },
  preferences: { minimizeToTray: true, warnOnStaleProcess: true },
  apps: [app, { ...app, id: "claude-desktop", name: "Claude fixture" }],
};
