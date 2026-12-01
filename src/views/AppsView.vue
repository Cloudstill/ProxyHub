<script setup lang="ts">
import { ref } from "vue";
import {
  Activity,
  FileJson,
  FolderDown,
  Link2,
  Pencil,
  Play,
  Plus,
  RefreshCw,
  ScanSearch,
  Terminal,
} from "lucide-vue-next";
import { api, isTauriRuntime } from "../api/tauri";
import AppEditModal from "../components/AppEditModal.vue";
import ConflictModal from "../components/ConflictModal.vue";
import JsonExportModal from "../components/JsonExportModal.vue";
import { useProxyHubStore } from "../stores/proxyhub";
import { cloneAppProfile } from "../config";
import type { AppProfile, ProcessInstance, ProxyMode } from "../types";

const emit = defineEmits<{
  (e: "diagnose-app", appId: string): void;
}>();

const store = useProxyHubStore();
const editModalOpen = ref(false);
const editingApp = ref<AppProfile | null>(null);
const editPending = ref(false);
const previewImportInput = ref<HTMLInputElement | null>(null);
let previewImportEpoch = 0;
const exportModalOpen = ref(false);

const conflictState = ref<{
  open: boolean;
  appId: string;
  appName: string;
  message: string;
  instances: ProcessInstance[];
}>({
  open: false,
  appId: "",
  appName: "",
  message: "",
  instances: [],
});

function modeLabel(mode: ProxyMode): string {
  switch (mode) {
    case "local_proxy":
      return "本地代理";
    case "custom":
      return "自定义";
    case "system":
      return "系统默认";
    case "direct":
      return "直连配置";
  }
}

function modeBadgeClass(mode: ProxyMode): string {
  switch (mode) {
    case "local_proxy":
      return "bg-indigo-50 text-indigo-700 ring-indigo-200";
    case "custom":
      return "bg-amber-50 text-amber-700 ring-amber-200";
    case "system":
      return "bg-sky-50 text-sky-700 ring-sky-200";
    case "direct":
      return "bg-slate-100 text-slate-600 ring-slate-200";
  }
}

function endpointSummary(app: AppProfile): string {
  switch (app.proxyMode) {
    case "local_proxy":
      return `${store.config.globalProxy.host}:${store.config.globalProxy.port}`;
    case "custom":
      return app.customProxy
        ? `${app.customProxy.protocol}://${app.customProxy.host}:${app.customProxy.port}`
        : "独立代理配置";
    case "system":
      return "继承系统环境";
    case "direct":
      return "不设置应用代理";
  }
}

function isDetected(app: AppProfile): boolean {
  const discovered = store.discoveryMap[app.id];
  if (discovered) return discovered.installed;
  return app.executablePath.trim().length > 0;
}

function runningInstances(appId: string): ProcessInstance[] {
  return store.runtimeMap[appId]?.instances ?? [];
}

function openCreateModal() {
  editingApp.value = null;
  editModalOpen.value = true;
}

function openEditModal(app: AppProfile) {
  editingApp.value = cloneAppProfile(app);
  editModalOpen.value = true;
}

async function finishEdit(action: () => Promise<boolean>) {
  if (editPending.value) return;
  editPending.value = true;
  try {
    if (await action()) editModalOpen.value = false;
  } finally {
    editPending.value = false;
  }
}

function handleSaveApp(app: AppProfile) {
  return finishEdit(() => store.upsertApp(app));
}

function handleDeleteApp(id: string, name: string) {
  return finishEdit(() => store.deleteApp(id, name));
}

async function quickSwitchMode(app: AppProfile, nextMode: ProxyMode) {
  if (app.proxyMode === nextMode) return;
  const snapshot = cloneAppProfile(app);
  const updated: AppProfile = {
    ...snapshot,
    proxyMode: nextMode,
    customProxy:
      nextMode === "custom"
        ? snapshot.customProxy ?? {
            protocol: store.config.globalProxy.protocol,
            host: store.config.globalProxy.host,
            port: store.config.globalProxy.port,
            username: "",
            password: "",
            noProxy: [...store.config.globalProxy.noProxy],
          }
        : snapshot.customProxy,
  };
  await store.upsertApp(updated);
}

async function handleLaunch(app: AppProfile, forceRestart = false) {
  const res = await store.launchApp(app.id, forceRestart);
  if (res.status === "conflict") {
    conflictState.value = {
      open: true,
      appId: app.id,
      appName: app.name,
      message: res.message,
      instances: res.runningInstances,
    };
  }
}

async function handleConflictForceRestart() {
  const id = conflictState.value.appId;
  conflictState.value.open = false;
  await store.launchApp(id, true);
}

async function handleConflictLaunchAnyway() {
  const id = conflictState.value.appId;
  const app = store.config.apps.find((a) => a.id === id);
  conflictState.value.open = false;
  if (!app) return;
  // Temporarily bypass warning by launching directly if user explicitly chose so
  const saved = store.config.preferences.warnOnStaleProcess;
  if (saved) {
    await store.savePreferences({ ...store.config.preferences, warnOnStaleProcess: false });
    await store.launchApp(id, false);
    await store.savePreferences({ ...store.config.preferences, warnOnStaleProcess: true });
  } else {
    await store.launchApp(id, false);
  }
}

async function handleImportConfig() {
  if (!isTauriRuntime()) {
    previewImportInput.value?.click();
    return;
  }
  try {
    const path = await api.pickJsonImportFile();
    if (!path) return;
    const raw = await api.readTextFile(path);
    await store.importConfigFromString(raw);
  } catch (err) {
    store.notify("error", `读取配置文件失败: ${String(err)}`);
  }
}

async function handlePreviewImport(event: Event) {
  const input = event.target as HTMLInputElement;
  const file = input.files?.[0];
  input.value = "";
  if (!file) return;
  const request = ++previewImportEpoch;
  try {
    const raw = await file.text();
    if (request === previewImportEpoch) await store.importConfigFromString(raw);
  } catch (err) {
    if (request === previewImportEpoch) store.notify("error", `读取配置文件失败: ${String(err)}`);
  }
}
</script>

<template>
  <div class="space-y-5">
    <!-- Toolbar -->
    <div class="flex flex-wrap items-center justify-between gap-3">
      <div>
        <h2 class="text-base font-semibold text-slate-900">已管理的 AI 开发工具</h2>
        <p class="text-xs text-slate-500 mt-0.5">
          为每个应用独立分配代理策略，点击启动时仅注入进程级环境变量
        </p>
      </div>
      <div class="flex flex-wrap items-center gap-2">
        <button
          type="button"
          class="inline-flex items-center gap-1.5 rounded-lg border border-slate-200 bg-white px-3 py-1.5 text-xs font-medium text-slate-700 shadow-xs hover:bg-slate-50 disabled:opacity-50"
          :disabled="store.scanning"
          @click="store.scanApps(true, false)"
        >
          <ScanSearch class="h-3.5 w-3.5" :class="store.scanning ? 'animate-pulse text-indigo-600' : ''" />
          {{ store.scanning ? "扫描中..." : "自动发现应用" }}
        </button>
        <button
          type="button"
          class="inline-flex items-center gap-1.5 rounded-lg border border-slate-200 bg-white px-3 py-1.5 text-xs font-medium text-slate-700 shadow-xs hover:bg-slate-50"
          @click="store.refreshRuntimeStatuses()"
        >
          <RefreshCw class="h-3.5 w-3.5" />
          刷新运行态
        </button>
        <button
          type="button"
          class="inline-flex items-center gap-1.5 rounded-lg border border-slate-200 bg-white px-3 py-1.5 text-xs font-medium text-slate-700 shadow-xs hover:bg-slate-50"
          @click="handleImportConfig"
        >
          <FolderDown class="h-3.5 w-3.5" />
          导入 JSON
        </button>
        <button
          type="button"
          class="inline-flex items-center gap-1.5 rounded-lg border border-slate-200 bg-white px-3 py-1.5 text-xs font-medium text-slate-700 shadow-xs hover:bg-slate-50"
          @click="exportModalOpen = true"
        >
          <FileJson class="h-3.5 w-3.5" />
          导出配置 JSON
        </button>
        <button
          type="button"
          class="inline-flex items-center gap-1.5 rounded-lg bg-indigo-600 px-3.5 py-1.5 text-xs font-semibold text-white shadow-xs hover:bg-indigo-700"
          id="add-app-button"
          @click="openCreateModal"
        >
          <Plus class="h-3.5 w-3.5" />
          添加应用
        </button>
      </div>
    </div>

    <!-- App Cards Grid -->
    <div class="grid grid-cols-1 md:grid-cols-2 gap-4">
      <div
        v-for="app in store.config.apps"
        :key="app.id"
        class="group rounded-2xl border border-slate-200/90 bg-white p-4 shadow-xs transition-all hover:border-indigo-200 hover:shadow-md flex flex-col justify-between gap-3.5"
      >
        <!-- Top Row -->
        <div class="flex items-start justify-between gap-3">
          <div class="flex items-start gap-3.5 min-w-0">
            <div
              class="flex h-11 w-11 shrink-0 items-center justify-center rounded-xl text-white font-bold text-base shadow-xs"
              :style="{ backgroundColor: app.accentColor || '#4f46e5' }"
            >
              {{ app.iconText }}
            </div>
            <div class="min-w-0">
              <div class="flex items-center gap-2 flex-wrap">
                <h3 class="text-sm font-semibold text-slate-900 truncate">{{ app.name }}</h3>
                <span
                  class="rounded-md px-1.5 py-0.5 text-[10px] font-semibold uppercase tracking-wide"
                  :class="
                    app.kind === 'cli'
                      ? 'bg-slate-900 text-slate-100'
                      : 'bg-slate-100 text-slate-600'
                  "
                >
                  {{ app.kind }}
                </span>
                <span
                  v-if="runningInstances(app.id).length > 0"
                  class="inline-flex items-center gap-1 rounded-full bg-emerald-50 px-2 py-0.5 text-[10px] font-medium text-emerald-700 ring-1 ring-inset ring-emerald-200"
                >
                  <span class="h-1.5 w-1.5 rounded-full bg-emerald-500 animate-pulse" />
                  运行中 ({{ runningInstances(app.id).length }})
                </span>
              </div>

              <div class="mt-1 flex items-center gap-2 text-xs text-slate-500 font-mono truncate">
                <span>{{ endpointSummary(app) }}</span>
              </div>
            </div>
          </div>

          <!-- Mode Pill -->
          <span
            class="shrink-0 rounded-full px-2.5 py-1 text-[11px] font-semibold ring-1 ring-inset"
            :class="modeBadgeClass(app.proxyMode)"
          >
            {{ modeLabel(app.proxyMode) }}
          </span>
        </div>

        <!-- Path / Discovery hint -->
        <div class="flex items-center justify-between text-[11px] text-slate-500 bg-slate-50 rounded-lg px-2.5 py-1.5 border border-slate-100">
          <span class="truncate font-mono" :title="app.executablePath || app.cliCommand">
            {{
              app.executablePath
                ? app.executablePath
                : app.cliCommand
                  ? `CLI: ${app.cliCommand}`
                  : "尚未配置路径（点击编辑或自动扫描）"
            }}
          </span>
          <span
            class="ml-2 shrink-0 font-medium"
            :class="isDetected(app) ? 'text-emerald-600' : 'text-amber-600'"
          >
            {{ isDetected(app) ? "就绪" : "未定位" }}
          </span>
        </div>

        <!-- Quick Mode Switch + Actions -->
        <div class="flex flex-wrap items-center justify-between gap-2 pt-0.5">
          <div class="inline-flex rounded-lg bg-slate-100 p-0.5 text-[11px]">
            <button
              v-for="m in (['local_proxy', 'custom', 'system', 'direct'] as ProxyMode[])"
              :key="m"
              type="button"
              class="rounded-md px-2 py-1 font-medium transition-colors"
              :class="
                app.proxyMode === m
                  ? 'bg-white text-slate-900 shadow-2xs'
                  : 'text-slate-500 hover:text-slate-700'
              "
              @click="quickSwitchMode(app, m)"
            >
              {{ modeLabel(m) }}
            </button>
          </div>

          <div class="flex items-center gap-1.5">
            <button
              type="button"
              class="rounded-lg p-1.5 text-slate-500 hover:bg-slate-100 hover:text-indigo-600"
              :title="app.kind === 'gui' ? '创建桌面代理快捷方式' : '生成非侵入式 CLI Shim 包装脚本'"
              @click="app.kind === 'gui' ? store.createShortcut(app.id) : store.createCliShim(app.id)"
            >
              <Link2 class="h-4 w-4" />
            </button>
            <button
              type="button"
              class="rounded-lg p-1.5 text-slate-500 hover:bg-slate-100 hover:text-indigo-600"
              title="诊断此应用的代理链路"
              @click="emit('diagnose-app', app.id)"
            >
              <Activity class="h-4 w-4" />
            </button>
            <button
              type="button"
              class="rounded-lg p-1.5 text-slate-500 hover:bg-slate-100 hover:text-slate-800"
              title="编辑配置"
              @click="openEditModal(app)"
            >
              <Pencil class="h-4 w-4" />
            </button>
            <button
              type="button"
              class="inline-flex items-center gap-1.5 rounded-lg bg-slate-900 px-3 py-1.5 text-xs font-medium text-white hover:bg-indigo-600 transition-colors"
              @click="handleLaunch(app, false)"
            >
              <Terminal v-if="app.kind === 'cli'" class="h-3.5 w-3.5" />
              <Play v-else class="h-3.5 w-3.5" />
              {{ app.kind === "cli" ? "代理终端" : "启动" }}
            </button>
          </div>
        </div>
      </div>
    </div>

    <!-- Modals -->
    <input
      v-if="!store.isDesktop"
      ref="previewImportInput"
      type="file"
      accept=".json,application/json"
      hidden
      aria-label="导入本地配置文件"
      @change="handlePreviewImport"
    />

    <AppEditModal
      :open="editModalOpen"
      :app="editingApp"
      :pending="editPending"
      :default-host="store.config.globalProxy.host"
      :default-port="store.config.globalProxy.port"
      @close="editPending || (editModalOpen = false)"
      @save="handleSaveApp"
      @delete="handleDeleteApp"
    />

    <ConflictModal
      :open="conflictState.open"
      :app-name="conflictState.appName"
      :message="conflictState.message"
      :instances="conflictState.instances"
      @close="conflictState.open = false"
      @force-restart="handleConflictForceRestart"
      @launch-anyway="handleConflictLaunchAnyway"
    />

    <JsonExportModal :open="exportModalOpen" @close="exportModalOpen = false" />
  </div>
</template>
