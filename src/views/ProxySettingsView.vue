<script setup lang="ts">
import { reactive, watch } from "vue";
import {
  AlertTriangle,
  CheckCircle2,
  Radar,
  RefreshCw,
  Save,
  Server,
  Shield,
  SlidersHorizontal,
} from "lucide-vue-next";
import { useProxyHubStore } from "../stores/proxyhub";
import type { ProxyProtocol } from "../types";

const store = useProxyHubStore();

const readProxy = () => ({
  protocol: store.config.globalProxy.protocol as ProxyProtocol,
  host: store.config.globalProxy.host,
  port: store.config.globalProxy.port,
  username: store.config.globalProxy.username,
  password: store.config.globalProxy.password,
  noProxyText: store.config.globalProxy.noProxy.join(", "),
});

const readClash = () => ({
  enabled: store.config.clash.enabled,
  controllerUrl: store.config.clash.controllerUrl,
  secret: store.config.clash.secret,
});

const readPreferences = () => ({
  minimizeToTray: store.config.preferences.minimizeToTray,
  warnOnStaleProcess: store.config.preferences.warnOnStaleProcess,
});

function bindDraft<T extends object>(read: () => T) {
  const form = reactive(read()) as T;
  watch(read, (next, previous) => {
    // Update a field from the committed config only if the user has not edited it.
    for (const key of Object.keys(next) as (keyof T)[]) {
      if (Object.is(form[key], previous[key])) form[key] = next[key];
    }
  });
  return form;
}

const proxyForm = bindDraft(readProxy);
const clashForm = bindDraft(readClash);
const prefForm = bindDraft(readPreferences);

async function submitGlobalProxy() {
  const host = proxyForm.host.trim();
  const port = Number(proxyForm.port);
  if (!host || !Number.isInteger(port) || port < 1 || port > 65535) {
    store.notify("error", "请输入代理主机和 1–65535 的整数端口");
    return;
  }

  const noProxy = proxyForm.noProxyText
    .split(/[,，\s]+/)
    .map((s) => s.trim())
    .filter(Boolean);

  await store.saveGlobalProxy({
    protocol: proxyForm.protocol,
    host,
    port,
    username: proxyForm.username.trim(),
    password: proxyForm.password,
    noProxy,
  });
}

async function applyDetectedPort(host: string, port: number) {
  proxyForm.host = host;
  proxyForm.port = port;
  await submitGlobalProxy();
}

async function submitClash() {
  await store.saveClashConfig({
    enabled: clashForm.enabled,
    controllerUrl: clashForm.controllerUrl.trim() || "http://127.0.0.1:9090",
    secret: clashForm.secret.trim(),
  });
}

async function syncClashPort() {
  const port = store.clashStatus?.recommendedPort;
  if (!port) return;
  proxyForm.host = "127.0.0.1";
  proxyForm.port = port;
  await submitGlobalProxy();
}

async function submitPreferences() {
  await store.savePreferences({
    minimizeToTray: prefForm.minimizeToTray,
    warnOnStaleProcess: prefForm.warnOnStaleProcess,
  });
}
</script>

<template>
  <div class="grid grid-cols-1 lg:grid-cols-12 gap-5">
    <!-- Left Column: Default Proxy + Port Auto-Detection -->
    <div class="lg:col-span-7 space-y-5">
      <div class="rounded-2xl border border-slate-200 bg-white p-5 shadow-xs space-y-4">
        <div class="flex items-center justify-between">
          <div class="flex items-center gap-2.5">
            <div class="flex h-9 w-9 items-center justify-center rounded-xl bg-indigo-50 text-indigo-600">
              <Server class="h-4 w-4" />
            </div>
            <div>
              <h3 class="text-sm font-semibold text-slate-900">全局默认本地代理</h3>
              <p class="text-xs text-slate-500">所有设为「本地代理」模式的 AI 应用都会使用此入口</p>
            </div>
          </div>
          <button
            type="button"
            class="inline-flex items-center gap-1.5 rounded-lg bg-indigo-600 px-3.5 py-1.5 text-xs font-semibold text-white hover:bg-indigo-700"
            @click="submitGlobalProxy"
          >
            <Save class="h-3.5 w-3.5" />
            保存代理
          </button>
        </div>

        <div class="grid grid-cols-12 gap-3">
          <div class="col-span-3">
            <label class="block text-xs font-medium text-slate-700 mb-1">协议</label>
            <select
              v-model="proxyForm.protocol"
              class="w-full rounded-lg border border-slate-300 bg-white px-3 py-2 text-sm focus:border-indigo-500 focus:outline-none"
            >
              <option value="http">HTTP</option>
              <option value="https">HTTPS</option>
              <option value="socks5">SOCKS5</option>
            </select>
          </div>
          <div class="col-span-6">
            <label class="block text-xs font-medium text-slate-700 mb-1">代理主机</label>
            <input
              v-model="proxyForm.host"
              type="text"
              class="w-full rounded-lg border border-slate-300 px-3 py-2 text-sm font-mono focus:border-indigo-500 focus:outline-none"
            />
          </div>
          <div class="col-span-3">
            <label class="block text-xs font-medium text-slate-700 mb-1">端口</label>
            <input
              v-model.number="proxyForm.port"
              type="number"
              min="1"
              max="65535"
              class="w-full rounded-lg border border-slate-300 px-3 py-2 text-sm font-mono focus:border-indigo-500 focus:outline-none"
            />
          </div>
        </div>

        <div class="grid grid-cols-2 gap-3">
          <div>
            <label class="block text-xs font-medium text-slate-700 mb-1">代理用户名（可选）</label>
            <input
              v-model="proxyForm.username"
              type="text"
              placeholder="无认证请留空"
              class="w-full rounded-lg border border-slate-300 px-3 py-2 text-sm focus:border-indigo-500 focus:outline-none"
            />
          </div>
          <div>
            <label class="block text-xs font-medium text-slate-700 mb-1">代理密码（可选）</label>
            <input
              v-model="proxyForm.password"
              type="password"
              placeholder="无认证请留空"
              class="w-full rounded-lg border border-slate-300 px-3 py-2 text-sm focus:border-indigo-500 focus:outline-none"
            />
          </div>
        </div>

        <div>
          <label class="block text-xs font-medium text-slate-700 mb-1">NO_PROXY 绕过列表（逗号分隔）</label>
          <input
            v-model="proxyForm.noProxyText"
            type="text"
            class="w-full rounded-lg border border-slate-300 px-3 py-2 text-xs font-mono focus:border-indigo-500 focus:outline-none"
          />
        </div>
      </div>

      <!-- Port Probe & System Proxy -->
      <div class="rounded-2xl border border-slate-200 bg-white p-5 shadow-xs space-y-4">
        <div class="flex items-center justify-between">
          <div class="flex items-center gap-2.5">
            <div class="flex h-9 w-9 items-center justify-center rounded-xl bg-emerald-50 text-emerald-600">
              <Radar class="h-4 w-4" />
            </div>
            <div>
              <h3 class="text-sm font-semibold text-slate-900">本地代理端口自动探测</h3>
              <p class="text-xs text-slate-500">自动扫描 Clash Verge / Mihomo / v2rayN / Sing-box 活跃端口</p>
            </div>
          </div>
          <button
            type="button"
            class="inline-flex items-center gap-1.5 rounded-lg border border-slate-200 bg-white px-3 py-1.5 text-xs font-medium text-slate-700 hover:bg-slate-50 disabled:opacity-50"
            :disabled="store.probingPorts"
            @click="store.detectPorts(false)"
          >
            <RefreshCw class="h-3.5 w-3.5" :class="store.probingPorts ? 'animate-spin' : ''" />
            重新探测
          </button>
        </div>

        <div class="rounded-xl bg-slate-50 border border-slate-200 px-3.5 py-2.5 flex items-center justify-between text-xs">
          <span class="text-slate-600">Windows 系统代理状态（只读检测，ProxyHub 不会修改）</span>
          <span
            class="font-mono font-semibold"
            :class="store.systemProxy?.enabled ? 'text-emerald-700' : 'text-slate-400'"
          >
            {{ store.systemProxy?.enabled ? store.systemProxy.server || "已启用" : (store.systemProxy || !store.isDesktop ? "未启用" : "状态未知") }}
          </span>
        </div>

        <div v-if="store.detectedPorts.length > 0" class="space-y-2">
          <div
            v-for="p in store.detectedPorts"
            :key="p.port"
            class="flex items-center justify-between rounded-xl border border-slate-200 px-3.5 py-2.5 hover:border-indigo-200"
          >
            <div>
              <div class="flex items-center gap-2">
                <span class="font-mono text-sm font-semibold text-slate-900">
                  {{ p.host }}:{{ p.port }}
                </span>
                <span class="rounded bg-emerald-50 px-1.5 py-0.5 text-[10px] font-semibold text-emerald-700">
                  {{ p.latencyMs }} ms
                </span>
              </div>
              <div class="text-xs text-slate-500 mt-0.5">{{ p.label }}</div>
            </div>
            <button
              type="button"
              class="rounded-lg px-3 py-1.5 text-xs font-medium transition-colors"
              :class="
                store.config.globalProxy.port === p.port
                  ? 'bg-emerald-50 text-emerald-700 cursor-default'
                  : 'bg-slate-900 text-white hover:bg-indigo-600'
              "
              :disabled="store.config.globalProxy.port === p.port"
              @click="applyDetectedPort(p.host, p.port)"
            >
              {{ store.config.globalProxy.port === p.port ? "当前默认" : "设为默认" }}
            </button>
          </div>
        </div>
        <div
          v-else
          class="rounded-xl border border-dashed border-slate-200 p-5 text-center text-xs text-slate-500"
        >
          暂未发现活跃的常见本地代理端口，请先启动代理客户端或点击「重新探测」。
        </div>
      </div>
    </div>

    <!-- Right Column: Clash / Mihomo Linkage + Preferences -->
    <div class="lg:col-span-5 space-y-5">
      <div class="rounded-2xl border border-slate-200 bg-white p-5 shadow-xs space-y-4">
        <div class="flex items-center justify-between">
          <div class="flex items-center gap-2.5">
            <div class="flex h-9 w-9 items-center justify-center rounded-xl bg-violet-50 text-violet-600">
              <Shield class="h-4 w-4" />
            </div>
            <div>
              <h3 class="text-sm font-semibold text-slate-900">Clash / Mihomo 联动</h3>
              <p class="text-xs text-slate-500">通过 External Controller API 感知端口、TUN 与 Fake-IP</p>
            </div>
          </div>
          <label class="inline-flex items-center gap-1.5 text-xs font-medium text-slate-700 cursor-pointer">
            <input
              v-model="clashForm.enabled"
              type="checkbox"
              class="rounded border-slate-300 text-indigo-600 focus:ring-indigo-500"
            />
            启用
          </label>
        </div>

        <div class="space-y-3">
          <div>
            <label class="block text-xs font-medium text-slate-700 mb-1">Controller API 地址</label>
            <input
              v-model="clashForm.controllerUrl"
              type="text"
              placeholder="http://127.0.0.1:9090"
              class="w-full rounded-lg border border-slate-300 px-3 py-2 text-sm font-mono focus:border-indigo-500 focus:outline-none"
            />
          </div>
          <div>
            <label class="block text-xs font-medium text-slate-700 mb-1">Secret（可选）</label>
            <input
              v-model="clashForm.secret"
              type="password"
              placeholder="未设置鉴权请留空"
              class="w-full rounded-lg border border-slate-300 px-3 py-2 text-sm focus:border-indigo-500 focus:outline-none"
            />
          </div>
          <div class="flex gap-2">
            <button
              type="button"
              class="flex-1 rounded-lg bg-slate-900 px-3 py-2 text-xs font-semibold text-white hover:bg-indigo-600"
              @click="submitClash"
            >
              保存并测试连接
            </button>
            <button
              type="button"
              class="rounded-lg border border-slate-300 bg-white px-3 py-2 text-xs font-medium text-slate-700 hover:bg-slate-50"
              :disabled="store.checkingClash"
              @click="store.refreshClashStatus(false)"
            >
              刷新状态
            </button>
          </div>
        </div>

        <!-- Live Clash Status Card -->
        <div
          v-if="store.clashStatus"
          class="rounded-xl border p-3.5 space-y-2.5 text-xs"
          :class="
            store.clashStatus.reachable
              ? 'border-emerald-200 bg-emerald-50/50'
              : 'border-slate-200 bg-slate-50'
          "
        >
          <div class="flex items-center justify-between">
            <div class="flex items-center gap-1.5 font-semibold text-slate-900">
              <CheckCircle2 v-if="store.clashStatus.reachable" class="h-4 w-4 text-emerald-600" />
              <AlertTriangle v-else class="h-4 w-4 text-amber-500" />
              {{ store.clashStatus.reachable ? "已连接 Mihomo / Clash" : "未连接 Controller" }}
            </div>
            <span v-if="store.clashStatus.version" class="font-mono text-[11px] text-slate-500">
              {{ store.clashStatus.version }}
            </span>
          </div>

          <template v-if="store.clashStatus.reachable">
            <div class="grid grid-cols-2 gap-2 text-[11px]">
              <div class="rounded-lg bg-white px-2.5 py-1.5 border border-slate-200/80">
                <span class="text-slate-400">运行模式</span>
                <div class="font-semibold text-slate-800 mt-0.5">{{ store.clashStatus.mode || "-" }}</div>
              </div>
              <div class="rounded-lg bg-white px-2.5 py-1.5 border border-slate-200/80">
                <span class="text-slate-400">混合/HTTP 端口</span>
                <div class="font-mono font-semibold text-slate-800 mt-0.5">
                  {{ store.clashStatus.recommendedPort ?? "-" }}
                </div>
              </div>
              <div class="rounded-lg bg-white px-2.5 py-1.5 border border-slate-200/80">
                <span class="text-slate-400">TUN 虚拟网卡</span>
                <div
                  class="font-semibold mt-0.5"
                  :class="store.clashStatus.tunEnabled ? 'text-indigo-600' : 'text-slate-600'"
                >
                  {{ store.clashStatus.tunEnabled ? "已开启" : "未开启" }}
                </div>
              </div>
              <div class="rounded-lg bg-white px-2.5 py-1.5 border border-slate-200/80">
                <span class="text-slate-400">DNS 模式</span>
                <div
                  class="font-semibold mt-0.5"
                  :class="store.clashStatus.fakeIpEnabled ? 'text-amber-600' : 'text-slate-600'"
                >
                  {{ store.clashStatus.fakeIpEnabled ? "Fake-IP" : "常规 / Redir" }}
                </div>
              </div>
            </div>

            <button
              v-if="
                store.clashStatus.recommendedPort &&
                store.clashStatus.recommendedPort !== store.config.globalProxy.port
              "
              type="button"
              class="w-full rounded-lg bg-indigo-600 py-1.5 text-xs font-semibold text-white hover:bg-indigo-700"
              @click="syncClashPort"
            >
              一键同步端口 {{ store.clashStatus.recommendedPort }} 到默认代理
            </button>

            <div
              v-for="(w, idx) in store.clashStatus.warnings"
              :key="idx"
              class="rounded-lg bg-amber-50 border border-amber-200 p-2.5 text-[11px] text-amber-800 leading-relaxed"
            >
              {{ w }}
            </div>
          </template>
          <p v-else class="text-[11px] text-slate-500">{{ store.clashStatus.error }}</p>
        </div>
      </div>

      <!-- General Preferences -->
      <div class="rounded-2xl border border-slate-200 bg-white p-5 shadow-xs space-y-4">
        <div class="flex items-center gap-2.5">
          <div class="flex h-9 w-9 items-center justify-center rounded-xl bg-slate-100 text-slate-700">
            <SlidersHorizontal class="h-4 w-4" />
          </div>
          <div>
            <h3 class="text-sm font-semibold text-slate-900">桌面与安全行为</h3>
            <p class="text-xs text-slate-500">系统托盘与单实例进程防冲突策略</p>
          </div>
        </div>

        <div class="space-y-3">
          <label class="flex items-start gap-2.5 cursor-pointer">
            <input
              v-model="prefForm.minimizeToTray"
              type="checkbox"
              class="mt-0.5 rounded border-slate-300 text-indigo-600"
              @change="submitPreferences"
            />
            <div>
              <div class="text-xs font-medium text-slate-800">关闭主窗口时最小化到系统托盘</div>
              <div class="text-[11px] text-slate-500">常驻托盘便于随时拉起 AI 应用，可在托盘右键彻底退出</div>
            </div>
          </label>

          <label class="flex items-start gap-2.5 cursor-pointer">
            <input
              v-model="prefForm.warnOnStaleProcess"
              type="checkbox"
              class="mt-0.5 rounded border-slate-300 text-indigo-600"
              @change="submitPreferences"
            />
            <div>
              <div class="text-xs font-medium text-slate-800">启动前自动检测旧进程冲突</div>
              <div class="text-[11px] text-slate-500">防止 Electron 单实例进程复用导致代理环境变量不生效</div>
            </div>
          </label>
        </div>

        <div v-if="store.configPath" class="rounded-lg bg-slate-50 border border-slate-200 px-3 py-2">
          <div class="text-[10px] font-semibold uppercase tracking-wide text-slate-400">本地配置文件路径</div>
          <div class="mt-0.5 text-[11px] font-mono text-slate-600 break-all">{{ store.configPath }}</div>
        </div>
      </div>
    </div>
  </div>
</template>
