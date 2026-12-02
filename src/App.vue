<script setup lang="ts">
import { defineAsyncComponent, nextTick, onMounted, ref } from "vue";
import {
  Activity,
  AppWindow,
  CheckCircle2,
  Info,
  Network,
  Settings2,
  ShieldAlert,
  X,
} from "lucide-vue-next";
import { useProxyHubStore } from "./stores/proxyhub";
import { dialogNoticeHost } from "./components/dialogNoticeHost";
import StartupRecovery from "./components/StartupRecovery.vue";
import AppsView from "./views/AppsView.vue";

const DiagnosticsView = defineAsyncComponent(() => import("./views/DiagnosticsView.vue"));
const ProxySettingsView = defineAsyncComponent(() => import("./views/ProxySettingsView.vue"));

type TabId = "apps" | "proxy" | "diagnostics";

const store = useProxyHubStore();
const activeTab = ref<TabId>("apps");
const diagnosticsTargetAppId = ref<string | null>(null);

function switchTab(tab: TabId) {
  if (tab !== activeTab.value) {
    diagnosticsTargetAppId.value = null;
    activeTab.value = tab;
  }
}

function openDiagnosticsForApp(appId: string) {
  diagnosticsTargetAppId.value = appId;
  activeTab.value = "diagnostics";
}

async function retryConfig() {
  if (store.startupPhase !== "failed" || !(await store.initialize())) return;
  await nextTick();
  document.getElementById("primary-apps-tab")?.focus();
}

async function reloadConflict() {
  if (!(await store.reloadConflictedConfig())) return;
  diagnosticsTargetAppId.value = null;
  await nextTick();
  document.getElementById(`primary-${activeTab.value}-tab`)?.focus();
}

onMounted(() => {
  void store.initialize();
});
</script>

<template>
  <div class="min-h-screen bg-slate-50 text-slate-900 flex flex-col">
    <!-- Top Header -->
    <header class="sticky top-0 z-30 border-b border-slate-200/80 bg-white/90 backdrop-blur-md">
      <div class="mx-auto max-w-6xl px-5 py-3.5 flex flex-wrap items-center justify-between gap-4">
        <!-- Brand -->
        <div class="flex items-center gap-3">
          <div
            class="flex h-10 w-10 items-center justify-center rounded-xl bg-gradient-to-br from-indigo-700 to-indigo-500 text-white shadow-sm"
          >
            <Network class="h-5 w-5" />
          </div>
          <div>
            <div class="flex items-center gap-2">
              <h1 class="text-base font-bold tracking-tight text-slate-900">ProxyHub</h1>
              <span
                class="rounded-full bg-indigo-50 px-2 py-0.5 text-[10px] font-semibold text-indigo-700 ring-1 ring-inset ring-indigo-200"
              >
                v0.1.0
              </span>
              <span
                v-if="!store.isDesktop"
                class="rounded-full bg-amber-50 px-2 py-0.5 text-[10px] font-semibold text-amber-700 ring-1 ring-inset ring-amber-200"
              >
                Web 预览模式
              </span>
            </div>
            <p class="text-xs text-slate-500">AI Application Proxy Manager</p>
          </div>
        </div>

        <!-- Primary Nav Tabs -->
        <nav v-if="store.startupPhase === 'ready'" aria-label="主导航" class="inline-flex rounded-xl bg-slate-100 p-1">
          <button
            v-for="tab in [
              { id: 'apps', label: '应用管理', icon: AppWindow },
              { id: 'proxy', label: '代理设置', icon: Settings2 },
              { id: 'diagnostics', label: '网络诊断', icon: Activity },
            ]"
            :key="tab.id"
            :id="`primary-${tab.id}-tab`"
            type="button"
            class="inline-flex items-center gap-1.5 rounded-lg px-3.5 py-1.5 text-xs font-semibold transition-all"
            :class="
              activeTab === tab.id
                ? 'bg-white text-indigo-700 shadow-xs'
                : 'text-slate-600 hover:text-slate-900'
            "
            @click="switchTab(tab.id as TabId)"
          >
            <component :is="tab.icon" class="h-3.5 w-3.5" />
            {{ tab.label }}
          </button>
        </nav>
      </div>
    </header>

    <!-- Main Container -->
    <main class="mx-auto w-full max-w-6xl flex-1 px-5 py-6 space-y-6">
      <StartupRecovery
        v-if="store.startupPhase !== 'ready'"
        :phase="store.startupPhase"
        :path="store.configPath"
        @retry="retryConfig"
      />
      <template v-else>
        <!-- Top Summary Stats (matching prototype) -->
        <section class="grid grid-cols-1 sm:grid-cols-3 gap-4">
          <div class="rounded-2xl border border-slate-200 bg-white px-5 py-4 shadow-xs flex items-center justify-between">
            <div>
              <div class="text-xs font-medium text-slate-500">已配置应用</div>
              <div class="mt-1 text-2xl font-bold text-slate-900">{{ store.totalAppsCount }}</div>
              <div class="mt-0.5 text-[11px] text-slate-400">
                本机已定位 {{ store.installedCount }} 个可执行入口
              </div>
            </div>
            <div class="flex h-11 w-11 items-center justify-center rounded-xl bg-slate-100 text-slate-600">
              <AppWindow class="h-5 w-5" />
            </div>
          </div>

          <div class="rounded-2xl border border-slate-200 bg-white px-5 py-4 shadow-xs flex items-center justify-between">
            <div>
              <div class="text-xs font-medium text-slate-500">独立代理</div>
              <div class="mt-1 text-2xl font-bold text-indigo-600">{{ store.independentProxyCount }}</div>
              <div class="mt-0.5 text-[11px] text-slate-400">
                本地代理 / 自定义进程级注入
              </div>
            </div>
            <div class="flex h-11 w-11 items-center justify-center rounded-xl bg-indigo-50 text-indigo-600">
              <Network class="h-5 w-5" />
            </div>
          </div>

          <div class="rounded-2xl border border-slate-200 bg-white px-5 py-4 shadow-xs flex items-center justify-between">
            <div>
              <div class="text-xs font-medium text-slate-500">默认端口</div>
              <div class="mt-1 flex items-baseline gap-2">
                <span class="text-2xl font-bold font-mono text-slate-900">
                  {{ store.config.globalProxy.port }}
                </span>
                <span
                  class="inline-flex items-center gap-1 rounded-full px-2 py-0.5 text-[10px] font-semibold"
                  :class="
                    store.defaultPortOnline
                      ? 'bg-emerald-50 text-emerald-700'
                      : 'bg-slate-100 text-slate-500'
                  "
                >
                  <span
                    class="h-1.5 w-1.5 rounded-full"
                    :class="store.defaultPortOnline ? 'bg-emerald-500' : 'bg-slate-400'"
                  />
                  {{ store.defaultPortOnline ? "端口活跃" : "未探测到监听" }}
                </span>
              </div>
              <div class="mt-0.5 text-[11px] font-mono text-slate-400">
                {{ store.config.globalProxy.protocol }}://{{ store.config.globalProxy.host }}
              </div>
            </div>
            <div class="flex h-11 w-11 items-center justify-center rounded-xl bg-emerald-50 text-emerald-600">
              <Activity class="h-5 w-5" />
            </div>
          </div>
        </section>

        <!-- A deliberate reload discards the old editor, including open modal drafts. -->
        <section :key="store.configEpoch">
          <AppsView v-if="activeTab === 'apps'" @diagnose-app="openDiagnosticsForApp" />
          <ProxySettingsView v-else-if="activeTab === 'proxy'" />
          <DiagnosticsView v-else :initial-app-id="diagnosticsTargetAppId" />
        </section>
      </template>
    </main>

    <!-- Toast Notifications -->
    <Teleport :to="dialogNoticeHost ?? 'body'" :disabled="!dialogNoticeHost">
    <div v-if="store.toasts.length || store.revisionConflict" class="flex flex-col gap-2"
      :class="dialogNoticeHost ? 'px-4 py-2' : 'fixed bottom-4 inset-x-4 z-50 sm:left-auto sm:max-w-sm'">
      <section v-if="store.revisionConflict" aria-labelledby="conflict-title"
        class="rounded-xl border border-amber-300 bg-amber-50 p-3 text-sm text-amber-950 shadow-md">
        <h2 id="conflict-title" class="font-semibold">磁盘上的配置已更改</h2>
        <p role="alert" class="mt-1 text-xs">为避免覆盖其他改动，已暂停保存。可以先复制未保存的内容，再重新读取。</p>
        <p v-if="store.reloadConflictError" role="alert" class="mt-2 text-xs">
          读取失败。请检查文件权限或从备份修复配置后重试。
          <code v-if="store.configPath" class="break-all select-all">{{ store.configPath }}</code>
        </p>
        <button type="button" :aria-disabled="store.reloadingConflict" @click="reloadConflict"
          class="mt-2 min-h-9 rounded-lg bg-amber-900 px-3 text-xs font-semibold text-white focus-visible:outline-2 focus-visible:outline-offset-2 aria-disabled:opacity-60">
          {{ store.reloadingConflict ? "正在重新读取…" : "放弃未保存的编辑并重新读取" }}
        </button>
      </section>
      <div
        v-for="toast in store.toasts"
        :key="toast.id"
        :role="toast.type === 'error' ? 'alert' : 'status'"
        class="flex items-start gap-2.5 rounded-xl border px-3.5 py-2.5 shadow-lg text-xs backdrop-blur-md"
        :class="{
          'bg-emerald-50/95 border-emerald-200 text-emerald-900': toast.type === 'success',
          'bg-amber-50/95 border-amber-200 text-amber-900': toast.type === 'warning',
          'bg-rose-50/95 border-rose-200 text-rose-900': toast.type === 'error',
          'bg-slate-900/95 border-slate-700 text-white': toast.type === 'info',
        }"
      >
        <CheckCircle2 v-if="toast.type === 'success'" class="h-4 w-4 text-emerald-600 shrink-0 mt-0.5" />
        <ShieldAlert v-else-if="toast.type === 'error' || toast.type === 'warning'" class="h-4 w-4 shrink-0 mt-0.5" />
        <Info v-else class="h-4 w-4 shrink-0 mt-0.5" />
        <span class="flex-1 leading-relaxed">{{ toast.text }}</span>
        <button
          type="button"
          class="opacity-60 hover:opacity-100"
          aria-label="关闭通知"
          @click="store.dismissToast(toast.id)"
        >
          <X class="h-3.5 w-3.5" />
        </button>
      </div>
    </div>
    </Teleport>
  </div>
</template>
