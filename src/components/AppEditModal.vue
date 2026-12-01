<script setup lang="ts">
import ModalFrame from "./ModalFrame.vue";
import DialogNotices from "./DialogNotices.vue";
import { nextTick, reactive, ref, watch } from "vue";
import { FolderOpen, Trash2, X } from "lucide-vue-next";
import { api } from "../api/tauri";
import { useProxyHubStore } from "../stores/proxyhub";
import type { AppKind, AppProfile, ProxyMode, ProxyProtocol } from "../types";

const props = defineProps<{
  open: boolean;
  app: AppProfile | null;
  defaultHost: string;
  defaultPort: number;
  pending: boolean;
}>();

const emit = defineEmits<{
  (e: "close"): void;
  (e: "save", app: AppProfile): void;
  (e: "delete", id: string, name: string): void;
}>();

const ACCENT_PRESETS = [
  "#4f46e5",
  "#d97706",
  "#0f766e",
  "#2563eb",
  "#7c3aed",
  "#334155",
  "#db2777",
  "#059669",
];

const form = reactive({
  id: "",
  name: "",
  kind: "gui" as AppKind,
  iconText: "A",
  accentColor: "#4f46e5",
  description: "",
  executablePath: "",
  cliCommand: "",
  proxyMode: "local_proxy" as ProxyMode,
  customProtocol: "http" as ProxyProtocol,
  customHost: "127.0.0.1",
  customPort: 7897,
  customUsername: "",
  customPassword: "",
  customNoProxy: "localhost,127.0.0.1,::1",
  extraArgsText: "",
  extraEnvText: "",
  processNamesText: "",
  singleInstanceWarning: true,
  passChromiumProxyFlag: false,
  builtin: false,
});

const isNew = ref(false);
const formError = ref("");
const deleteArmed = ref(false);
const deleteTrigger = ref<HTMLButtonElement | null>(null);
const keepButton = ref<HTMLButtonElement | null>(null);
const invalidField = ref("");
const store = useProxyHubStore();
const browsing = ref(false);
let editorEpoch = 0;

watch(
  () => [props.open, props.app] as const,
  ([isOpen, app]) => {
    editorEpoch += 1;
    deleteArmed.value = false;
    browsing.value = false;
    formError.value = "";
    invalidField.value = "";
    if (!isOpen) return;
    if (app) {
      isNew.value = false;
      form.id = app.id;
      form.name = app.name;
      form.kind = app.kind;
      form.iconText = app.iconText;
      form.accentColor = app.accentColor || "#4f46e5";
      form.description = app.description;
      form.executablePath = app.executablePath;
      form.cliCommand = app.cliCommand;
      form.proxyMode = app.proxyMode;
      form.customProtocol = app.customProxy?.protocol ?? "http";
      form.customHost = app.customProxy?.host ?? props.defaultHost;
      form.customPort = app.customProxy?.port ?? props.defaultPort;
      form.customUsername = app.customProxy?.username ?? "";
      form.customPassword = app.customProxy?.password ?? "";
      form.customNoProxy = (app.customProxy?.noProxy ?? ["localhost", "127.0.0.1", "::1"]).join(",");
      form.extraArgsText = JSON.stringify(app.extraArgs);
      form.extraEnvText = formatEnvironment(app.extraEnv);
      form.processNamesText = app.processNames.join(", ");
      form.singleInstanceWarning = app.singleInstanceWarning;
      form.passChromiumProxyFlag = app.passChromiumProxyFlag;
      form.builtin = app.builtin;
    } else {
      isNew.value = true;
      form.id = "";
      form.name = "";
      form.kind = "gui";
      form.iconText = "AI";
      form.accentColor = "#4f46e5";
      form.description = "";
      form.executablePath = "";
      form.cliCommand = "";
      form.proxyMode = "local_proxy";
      form.customProtocol = "http";
      form.customHost = props.defaultHost;
      form.customPort = props.defaultPort;
      form.customUsername = "";
      form.customPassword = "";
      form.customNoProxy = "localhost,127.0.0.1,::1";
      form.extraArgsText = "[]";
      form.extraEnvText = "";
      form.processNamesText = "";
      form.singleInstanceWarning = true;
      form.passChromiumProxyFlag = false;
      form.builtin = false;
    }
  },
  { immediate: true }
);

async function browseExecutable() {
  if (browsing.value || props.pending) return;
  const requestEpoch = editorEpoch;
  browsing.value = true;
  try {
    const path = await api.pickExecutableFile();
    if (!path || !props.open || requestEpoch !== editorEpoch || props.pending) return;
    form.executablePath = path;
    const fileName = path.split(/[\\/]/).pop() ?? "";
    if (!form.name.trim()) form.name = fileName.replace(/\.(exe|cmd|bat|ps1)$/i, "");
    if (!form.processNamesText.trim() && fileName) form.processNamesText = fileName;
  } catch (err) {
    if (requestEpoch === editorEpoch) {
      store.notify("error", `选择可执行文件失败: ${String(err)}`);
    }
  } finally {
    if (requestEpoch === editorEpoch) browsing.value = false;
  }
}

function formatEnvironment(env: Record<string, string>) {
  return Object.entries(env).map(([key, value]) => `${key}=${value}`).join("\n");
}

async function armDelete() {
  deleteArmed.value = true;
  await nextTick();
  keepButton.value?.focus();
}

async function disarmDelete() {
  deleteArmed.value = false;
  await nextTick();
  deleteTrigger.value?.focus();
}

function requestClose() {
  if (props.pending) return;
  if (deleteArmed.value) void disarmDelete();
  else emit("close");
}

function showFieldError(id: string, message: string) {
  formError.value = message;
  invalidField.value = id;
  document.getElementById(id)?.focus();
}

function clearFieldError(event: Event) {
  if (event.target instanceof HTMLElement && event.target.id === invalidField.value) {
    formError.value = "";
    invalidField.value = "";
  }
}

function handleSubmit() {
  if (props.pending || deleteArmed.value) return;
  formError.value = "";
  invalidField.value = "";
  if (!form.name.trim()) {
    showFieldError("app-name", "请输入应用名称");
    return;
  }
  const customPort = Number(form.customPort);
  if (
    form.proxyMode === "custom" &&
    (!form.customHost.trim() || !Number.isInteger(customPort) || customPort < 1 || customPort > 65535)
  ) {
    showFieldError(form.customHost.trim() ? "app-customPort" : "app-customHost", "请输入自定义代理主机和 1–65535 的整数端口");
    return;
  }

  let extraEnv: Record<string, string>;
  if (props.app && form.extraEnvText === formatEnvironment(props.app.extraEnv)) {
    extraEnv = { ...props.app.extraEnv };
  } else {
    const entries: [string, string][] = [];
    for (const line of form.extraEnvText.split(/\r?\n/)) {
      if (!line.trim()) continue;
      const eqIdx = line.indexOf("=");
      const key = eqIdx >= 0 ? line.slice(0, eqIdx).trim() : "";
      if (!key) {
        showFieldError("app-extraEnvText", "环境变量必须每行填写一个 KEY=VALUE");
        return;
      }
      entries.push([key, line.slice(eqIdx + 1)]);
    }
    extraEnv = Object.fromEntries(entries);
  }

  let extraArgs: string[];
  try {
    const parsed: unknown = JSON.parse(form.extraArgsText.trim() || "[]");
    if (!Array.isArray(parsed) || !parsed.every((arg) => typeof arg === "string")) {
      throw new Error("expected an array of strings");
    }
    extraArgs = parsed;
  } catch {
    showFieldError("app-extra-args", "附加命令行参数必须是 JSON 字符串数组");
    return;
  }

  const processNames = form.processNamesText
    .split(/[,，\n]/)
    .map((s) => s.trim())
    .filter(Boolean);

  const customNoProxy = form.customNoProxy
    .split(/[,，\s]+/)
    .map((s) => s.trim())
    .filter(Boolean);

  const payload: AppProfile = {
    id: form.id,
    name: form.name.trim(),
    kind: form.kind,
    iconText: form.iconText.trim() || form.name.trim().slice(0, 1).toUpperCase(),
    accentColor: form.accentColor,
    description: form.description.trim(),
    executablePath: form.executablePath.trim(),
    cliCommand: form.cliCommand.trim(),
    proxyMode: form.proxyMode,
    customProxy:
      form.proxyMode === "custom"
        ? {
            protocol: form.customProtocol,
            host: form.customHost.trim(),
            port: customPort,
            username: form.customUsername.trim(),
            password: form.customPassword,
            noProxy: customNoProxy,
          }
        : props.app?.customProxy
          ? { ...props.app.customProxy, noProxy: [...props.app.customProxy.noProxy] }
          : null,
    extraArgs,
    extraEnv,
    processNames,
    singleInstanceWarning: form.singleInstanceWarning,
    passChromiumProxyFlag: form.passChromiumProxyFlag,
    builtin: form.builtin,
  };

  emit("save", payload);
}
</script>

<template>
  <ModalFrame :open="open" drawer :busy="pending" fallback-focus-id="add-app-button" labelled-by="app-edit-title" @close="requestClose">
      <div
        class="flex h-full w-full max-w-xl flex-col min-w-0 bg-white shadow-2xl border-l border-slate-200"
      >
        <div class="flex items-center justify-between border-b border-slate-200 px-6 py-4">
          <div>
            <h2 id="app-edit-title" class="text-lg font-semibold text-slate-900">
              {{ isNew ? "添加自定义 AI 应用" : `编辑应用 · ${form.name}` }}
            </h2>
            <p class="text-xs text-slate-500 mt-0.5">
              配置进程级环境变量与启动参数，不会修改系统全局代理或官方程序文件
            </p>
          </div>
          <button
            type="button"
            class="rounded-lg p-1.5 text-slate-400 hover:bg-slate-100 hover:text-slate-600"
            @click="requestClose"
            :disabled="pending"
            aria-label="关闭应用编辑器"
          >
            <X class="h-5 w-5" />
          </button>
        </div>

        <form id="app-edit-form" novalidate class="min-h-0 flex-1 overflow-y-auto px-4 py-5 sm:px-6" @input="clearFieldError" @submit.prevent="handleSubmit">
          <fieldset :disabled="pending || deleteArmed" class="min-w-0 space-y-5">
          <!-- Basic Info -->
          <div class="grid grid-cols-2 gap-3 sm:grid-cols-12 sm:gap-4">
            <div class="col-span-2 min-w-0 sm:col-span-6">
              <label for="app-name" class="block text-xs font-medium text-slate-700 mb-1.5">应用名称 *</label>
              <input
                v-model="form.name"
                id="app-name"
                :aria-invalid="invalidField === 'app-name' || undefined"
                :aria-describedby="invalidField === 'app-name' ? 'app-edit-error' : undefined"
                autofocus
                type="text"
                required
                placeholder="例如 Antigravity / Claude"
                class="w-full rounded-lg border border-slate-300 px-3 py-2 text-sm focus:border-indigo-500 focus:outline-none focus:ring-2 focus:ring-indigo-100"
              />
            </div>
            <div class="min-w-0 sm:col-span-3">
              <label for="app-kind" class="block text-xs font-medium text-slate-700 mb-1.5">应用类型</label>
              <select
                v-model="form.kind"
                id="app-kind"
                class="w-full rounded-lg border border-slate-300 px-3 py-2 text-sm bg-white focus:border-indigo-500 focus:outline-none"
              >
                <option value="gui">桌面应用</option>
                <option value="cli">命令行</option>
              </select>
            </div>
            <div class="min-w-0 sm:col-span-3">
              <label for="app-iconText" class="block text-xs font-medium text-slate-700 mb-1.5">徽章字符</label>
              <input
                v-model="form.iconText"
                id="app-iconText"
                type="text"
                maxlength="3"
                placeholder="A"
                class="w-full rounded-lg border border-slate-300 px-3 py-2 text-sm text-center font-semibold focus:border-indigo-500 focus:outline-none"
              />
            </div>
          </div>

          <!-- Accent Colors -->
          <div>
            <label class="block text-xs font-medium text-slate-700 mb-1.5">徽章强调色</label>
            <div class="flex flex-wrap items-center gap-2" role="group" aria-label="徽章强调色">
              <button
                v-for="color in ACCENT_PRESETS"
                :key="color"
                :aria-label="`徽章颜色 ${color}`"
                :aria-pressed="form.accentColor === color"
                type="button"
                class="h-6 w-6 rounded-full transition-transform hover:scale-110"
                :class="form.accentColor === color ? 'ring-2 ring-offset-2 ring-slate-900' : ''"
                :style="{ backgroundColor: color }"
                @click="form.accentColor = color"
              />
            </div>
          </div>

          <!-- Executable path / CLI command -->
          <div>
            <label for="app-executablePath" class="block text-xs font-medium text-slate-700 mb-1.5">
              {{ form.kind === "gui" ? "可执行文件路径 (.exe)" : "可执行文件路径（可选，留空按命令查找）" }}
            </label>
            <div class="flex gap-2">
              <input
                v-model="form.executablePath"
                id="app-executablePath"
                type="text"
                placeholder="C:\Users\...\App.exe"
                class="min-w-0 flex-1 rounded-lg border border-slate-300 px-3 py-2 text-sm font-mono focus:border-indigo-500 focus:outline-none"
              />
              <button
                type="button"
                class="inline-flex items-center gap-1.5 rounded-lg border border-slate-300 bg-slate-50 px-3 py-2 text-xs font-medium text-slate-700 hover:bg-slate-100"
                @click="browseExecutable"
                :disabled="browsing"
              >
                <FolderOpen class="h-4 w-4" />
                浏览
              </button>
            </div>
          </div>

          <div v-if="form.kind === 'cli'">
            <label for="app-cliCommand" class="block text-xs font-medium text-slate-700 mb-1.5">CLI 命令名</label>
            <input
              v-model="form.cliCommand"
              id="app-cliCommand"
              type="text"
              placeholder="例如 codex / gemini / opencode"
              class="w-full rounded-lg border border-slate-300 px-3 py-2 text-sm font-mono focus:border-indigo-500 focus:outline-none"
            />
          </div>

          <!-- Proxy Mode -->
          <div>
            <label class="block text-xs font-medium text-slate-700 mb-2">代理模式</label>
            <div class="grid grid-cols-2 gap-2.5" role="group" aria-label="代理模式">
              <button
                v-for="opt in [
                  { value: 'local_proxy', label: '本地代理', desc: `使用默认 ${defaultHost}:${defaultPort}` },
                  { value: 'custom', label: '自定义代理', desc: '为此应用配置独立端口或协议' },
                  { value: 'system', label: '系统默认', desc: '继承系统环境，不覆写变量' },
                  { value: 'direct', label: '直连配置', desc: '清空代理环境变量，强制直连' },
                ]"
                :key="opt.value"
                :aria-pressed="form.proxyMode === opt.value"
                type="button"
                class="rounded-xl border p-3 text-left transition-all"
                :class="
                  form.proxyMode === opt.value
                    ? 'border-indigo-500 bg-indigo-50/70 ring-1 ring-indigo-500'
                    : 'border-slate-200 hover:border-slate-300'
                "
                @click="form.proxyMode = opt.value as ProxyMode"
              >
                <div class="text-sm font-semibold text-slate-900">{{ opt.label }}</div>
                <div class="text-xs text-slate-500 mt-0.5">{{ opt.desc }}</div>
              </button>
            </div>
          </div>

          <!-- Custom Proxy Panel -->
          <div
            v-if="form.proxyMode === 'custom'"
            class="rounded-xl border border-amber-200 bg-amber-50/50 p-4 space-y-3"
          >
            <div class="text-xs font-semibold text-amber-900">独立代理配置</div>
            <div class="grid grid-cols-12 gap-3">
              <div class="col-span-3">
                <label for="app-customProtocol" class="block text-[11px] font-medium text-slate-600 mb-1">协议</label>
                <select
                  v-model="form.customProtocol"
                  id="app-customProtocol"
                  class="w-full rounded-lg border border-slate-300 bg-white px-2.5 py-1.5 text-sm"
                >
                  <option value="http">HTTP</option>
                  <option value="https">HTTPS</option>
                  <option value="socks5">SOCKS5</option>
                </select>
              </div>
              <div class="col-span-6">
                <label for="app-customHost" class="block text-[11px] font-medium text-slate-600 mb-1">主机</label>
                <input
                  v-model="form.customHost"
                  id="app-customHost"
                  :aria-invalid="invalidField === 'app-customHost' || undefined"
                  :aria-describedby="invalidField === 'app-customHost' ? 'app-edit-error' : undefined"
                  type="text"
                  class="w-full rounded-lg border border-slate-300 bg-white px-2.5 py-1.5 text-sm font-mono"
                />
              </div>
              <div class="col-span-3">
                <label for="app-customPort" class="block text-[11px] font-medium text-slate-600 mb-1">端口</label>
                <input
                  v-model.number="form.customPort"
                  id="app-customPort"
                  :aria-invalid="invalidField === 'app-customPort' || undefined"
                  :aria-describedby="invalidField === 'app-customPort' ? 'app-edit-error' : undefined"
                  type="number"
                  min="1"
                  max="65535"
                  class="w-full rounded-lg border border-slate-300 bg-white px-2.5 py-1.5 text-sm font-mono"
                />
              </div>
            </div>
            <div class="grid grid-cols-2 gap-3">
              <div>
                <label for="app-customUsername" class="block text-[11px] font-medium text-slate-600 mb-1">用户名（可选）</label>
                <input
                  v-model="form.customUsername"
                  id="app-customUsername"
                  type="text"
                  class="w-full rounded-lg border border-slate-300 bg-white px-2.5 py-1.5 text-sm"
                />
              </div>
              <div>
                <label for="app-customPassword" class="block text-[11px] font-medium text-slate-600 mb-1">密码（可选）</label>
                <input
                  v-model="form.customPassword"
                  id="app-customPassword"
                  type="password"
                  class="w-full rounded-lg border border-slate-300 bg-white px-2.5 py-1.5 text-sm"
                />
              </div>
            </div>
            <div>
              <label for="app-customNoProxy" class="block text-[11px] font-medium text-slate-600 mb-1">NO_PROXY（逗号分隔）</label>
              <input
                v-model="form.customNoProxy"
                id="app-customNoProxy"
                type="text"
                class="w-full rounded-lg border border-slate-300 bg-white px-2.5 py-1.5 text-xs font-mono"
              />
            </div>
          </div>

          <!-- Advanced Flags -->
          <div class="rounded-xl border border-slate-200 bg-slate-50/70 p-4 space-y-3">
            <div class="text-xs font-semibold text-slate-700">高级启动与防冲突选项</div>
            <label v-if="form.kind === 'gui'" class="flex items-start gap-2.5 cursor-pointer">
              <input
                v-model="form.singleInstanceWarning"
                type="checkbox"
                class="mt-0.5 rounded border-slate-300 text-indigo-600 focus:ring-indigo-500"
              />
              <div>
                <div class="text-xs font-medium text-slate-800">启动前检测旧进程冲突</div>
                <div class="text-[11px] text-slate-500">
                  Electron / 单实例应用存在后台旧进程时弹窗提醒并提供一键重启
                </div>
              </div>
            </label>
            <label v-if="form.kind === 'gui'" class="flex items-start gap-2.5 cursor-pointer">
              <input
                v-model="form.passChromiumProxyFlag"
                type="checkbox"
                class="mt-0.5 rounded border-slate-300 text-indigo-600 focus:ring-indigo-500"
              />
              <div>
                <div class="text-xs font-medium text-slate-800">附加 Chromium 代理启动参数（--proxy-server）</div>
                <div class="text-[11px] text-slate-500">
                  适合 Antigravity / Electron 应用，确保内置网络栈与子进程同样生效
                </div>
              </div>
            </label>

            <div class="grid grid-cols-2 gap-3 pt-1">
              <div>
                <label for="app-processNamesText" class="block text-[11px] font-medium text-slate-600 mb-1">进程名（逗号分隔）</label>
                <input
                  v-model="form.processNamesText"
                  id="app-processNamesText"
                  type="text"
                  placeholder="Antigravity.exe"
                  class="w-full rounded-lg border border-slate-300 bg-white px-2.5 py-1.5 text-xs font-mono"
                />
              </div>
              <div>
                <label class="block text-[11px] font-medium text-slate-600 mb-1" for="app-extra-args">附加命令行参数（JSON 数组）</label>
                <input
                  id="app-extra-args"
                  :aria-invalid="invalidField === 'app-extra-args' || undefined"
                  :aria-describedby="invalidField === 'app-extra-args' ? 'app-edit-error' : undefined"
                  v-model="form.extraArgsText"
                  type="text"
                  placeholder='["--disable-gpu", "--label=two words"]'
                  class="w-full rounded-lg border border-slate-300 bg-white px-2.5 py-1.5 text-xs font-mono"
                />
              </div>
            </div>

            <div>
              <label for="app-extraEnvText" class="block text-[11px] font-medium text-slate-600 mb-1">
                额外环境变量（每行 KEY=VALUE）
              </label>
              <textarea
                v-model="form.extraEnvText"
                id="app-extraEnvText"
                :aria-invalid="invalidField === 'app-extraEnvText' || undefined"
                :aria-describedby="invalidField === 'app-extraEnvText' ? 'app-edit-error' : undefined"
                rows="2"
                placeholder="NODE_USE_ENV_PROXY=1"
                class="w-full rounded-lg border border-slate-300 bg-white px-2.5 py-1.5 text-xs font-mono"
              />
            </div>

            <div>
              <label for="app-description" class="block text-[11px] font-medium text-slate-600 mb-1">备注说明</label>
              <input
                v-model="form.description"
                id="app-description"
                type="text"
                placeholder="可选的应用说明"
                class="w-full rounded-lg border border-slate-300 bg-white px-2.5 py-1.5 text-xs"
              />
            </div>
          </div>
          </fieldset>
        </form>
        <p v-if="formError" id="app-edit-error" role="alert" class="shrink-0 border-t border-rose-200 bg-rose-50 px-4 py-2 text-sm text-rose-800">{{ formError }}</p>

        <DialogNotices />
        <section v-if="deleteArmed" aria-labelledby="delete-confirm-title" class="shrink-0 border-t border-rose-200 bg-rose-50 px-5 py-3">
          <h3 id="delete-confirm-title" class="text-sm font-semibold text-rose-900">删除“{{ app?.name }}”的配置？</h3>
          <p class="mt-1 text-xs text-rose-800">只移除此应用在 ProxyHub 中的配置，不会卸载应用。此操作不能撤销。</p>
          <div class="mt-3 flex justify-end gap-2">
            <button ref="keepButton" type="button" :disabled="pending"
              class="rounded-lg border border-slate-300 bg-white px-3 py-2 text-sm" @click="disarmDelete">保留配置</button>
            <button type="button" :disabled="pending"
              class="rounded-lg bg-rose-700 px-3 py-2 text-sm font-semibold text-white"
              @click="emit('delete', form.id, app?.name ?? form.name)">{{ pending ? "删除中…" : "确认删除配置" }}</button>
          </div>
        </section>
        <div v-else class="flex flex-wrap items-center justify-between gap-2 border-t border-slate-200 px-6 py-4 bg-slate-50">
          <button
            v-if="!isNew"
            type="button"
            class="inline-flex items-center gap-1.5 rounded-lg px-3 py-2 text-xs font-medium text-rose-600 hover:bg-rose-50"
            ref="deleteTrigger"
            @click="armDelete"
            :disabled="pending"
          >
            <Trash2 class="h-4 w-4" />
            删除应用
          </button>
          <div v-else />
          <div class="flex items-center gap-2.5">
            <button
              type="button"
              class="rounded-lg border border-slate-300 bg-white px-4 py-2 text-sm font-medium text-slate-700 hover:bg-slate-50"
              @click="emit('close')"
              :disabled="pending"
            >
              取消
            </button>
            <button
              type="submit" form="app-edit-form"
              class="rounded-lg bg-indigo-600 px-4 py-2 text-sm font-medium text-white shadow-sm hover:bg-indigo-700"
              :disabled="pending"
            >
              {{ pending ? "处理中…" : "保存配置" }}
            </button>
          </div>
        </div>
      </div>
  </ModalFrame>
</template>
