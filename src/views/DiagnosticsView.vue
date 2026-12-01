<script setup lang="ts">
import { ref, watch } from "vue";
import {
  Activity,
  AlertTriangle,
  Check,
  CheckCircle2,
  Copy,
  Download,
  FileSearch,
  Info,
  Play,
  Sparkles,
  XCircle,
} from "lucide-vue-next";
import { api, isTauriRuntime } from "../api/tauri";
import { useProxyHubStore } from "../stores/proxyhub";

const props = defineProps<{
  initialAppId: string | null;
}>();

const store = useProxyHubStore();
const selectedAppId = ref<string>(props.initialAppId ?? "");
const logInput = ref("");
const copiedReport = ref(false);

watch(
  () => props.initialAppId,
  (val) => {
    if (val) {
      selectedAppId.value = val;
      void handleRunDiagnostics();
    }
  },
  { immediate: true }
);

async function handleRunDiagnostics() {
  await store.runDiagnostics(selectedAppId.value || null);
}

async function copyMarkdownReport() {
  if (!store.diagnosticReport) return;
  await navigator.clipboard.writeText(store.diagnosticReport.markdown);
  copiedReport.value = true;
  store.notify("success", "已复制 Markdown 诊断报告");
  setTimeout(() => (copiedReport.value = false), 2000);
}

async function saveMarkdownReport() {
  if (!store.diagnosticReport) return;
  const content = store.diagnosticReport.markdown;
  if (!isTauriRuntime()) {
    const blob = new Blob([content], { type: "text/markdown" });
    const url = URL.createObjectURL(blob);
    const a = document.createElement("a");
    a.href = url;
    a.download = "proxyhub-diagnostics.md";
    a.click();
    URL.revokeObjectURL(url);
    return;
  }
  const target = await api.pickSaveFile("proxyhub-diagnostics.md", "md", "Markdown 报告");
  if (target) {
    await api.saveTextFile(target, content);
    store.notify("success", `诊断报告已保存至 ${target}`);
  }
}

function fillSampleLog(kind: "antigravity" | "refused" | "fakeip") {
  if (kind === "antigravity") {
    logInput.value =
      'ERROR auth_client: Post "https://oauth2.googleapis.com/token": unexpected EOF\nERROR tls: TLS handshake failed while connecting to cloudcode-pa.googleapis.com:443';
  } else if (kind === "refused") {
    logInput.value =
      "FetchError: request to https://api.openai.com/v1/responses failed, reason: connect ECONNREFUSED 127.0.0.1:7897";
  } else {
    logInput.value =
      "ERROR net: dial tcp 198.18.0.42:443: i/o timeout (fake-ip route mismatch)";
  }
  void store.analyzeLog(logInput.value);
}

function statusStyle(status: string) {
  switch (status) {
    case "pass":
      return { badge: "bg-emerald-50 text-emerald-700 ring-emerald-200", label: "通过" };
    case "warn":
      return { badge: "bg-amber-50 text-amber-700 ring-amber-200", label: "警告" };
    case "fail":
      return { badge: "bg-rose-50 text-rose-700 ring-rose-200", label: "异常" };
    default:
      return { badge: "bg-slate-100 text-slate-600 ring-slate-200", label: "信息" };
  }
}
</script>

<template>
  <div class="space-y-5">
    <!-- Top Control Panel -->
    <div class="rounded-2xl border border-slate-200 bg-white p-5 shadow-xs">
      <div class="flex flex-wrap items-center justify-between gap-4">
        <div class="flex items-center gap-3">
          <div class="flex h-10 w-10 items-center justify-center rounded-xl bg-indigo-50 text-indigo-600">
            <Activity class="h-5 w-5" />
          </div>
          <div>
            <h2 class="text-sm font-semibold text-slate-900">全链路自动化网络诊断</h2>
            <p class="text-xs text-slate-500 mt-0.5">
              分层检测代理端口、DNS / Fake-IP、Clash TUN、主流 AI API TLS 握手与旧进程冲突
            </p>
          </div>
        </div>

        <div class="flex flex-wrap items-center gap-2.5">
          <select
            v-model="selectedAppId"
            class="rounded-lg border border-slate-300 bg-white px-3 py-2 text-xs font-medium text-slate-700 focus:border-indigo-500 focus:outline-none"
          >
            <option value="">全局默认代理 ({{ store.config.globalProxy.host }}:{{ store.config.globalProxy.port }})</option>
            <option v-for="app in store.config.apps" :key="app.id" :value="app.id">
              按应用诊断：{{ app.name }}
            </option>
          </select>

          <button
            type="button"
            class="inline-flex items-center gap-1.5 rounded-lg bg-indigo-600 px-4 py-2 text-xs font-semibold text-white shadow-xs hover:bg-indigo-700 disabled:opacity-50"
            :disabled="store.runningDiagnostics"
            @click="handleRunDiagnostics"
          >
            <Play class="h-3.5 w-3.5" :class="store.runningDiagnostics ? 'animate-pulse' : ''" />
            {{ store.runningDiagnostics ? "正在分层检测..." : "开始一键诊断" }}
          </button>

          <template v-if="store.diagnosticReport">
            <button
              type="button"
              class="inline-flex items-center gap-1.5 rounded-lg border border-slate-200 bg-white px-3 py-2 text-xs font-medium text-slate-700 hover:bg-slate-50"
              @click="copyMarkdownReport"
            >
              <Check v-if="copiedReport" class="h-3.5 w-3.5 text-emerald-600" />
              <Copy v-else class="h-3.5 w-3.5" />
              {{ copiedReport ? "已复制" : "复制报告" }}
            </button>
            <button
              type="button"
              class="inline-flex items-center gap-1.5 rounded-lg border border-slate-200 bg-white px-3 py-2 text-xs font-medium text-slate-700 hover:bg-slate-50"
              @click="saveMarkdownReport"
            >
              <Download class="h-3.5 w-3.5" />
              导出 .md
            </button>
          </template>
        </div>
      </div>

      <!-- Diagnostic Results -->
      <div v-if="store.diagnosticReport" class="mt-5 space-y-3">
        <div
          class="flex flex-wrap items-center justify-between gap-2 rounded-xl px-4 py-2.5 text-xs border"
          :class="{
            'bg-emerald-50/70 border-emerald-200 text-emerald-800':
              store.diagnosticReport.summaryStatus === 'healthy',
            'bg-amber-50/70 border-amber-200 text-amber-800':
              store.diagnosticReport.summaryStatus === 'warning',
            'bg-rose-50/70 border-rose-200 text-rose-800':
              store.diagnosticReport.summaryStatus === 'critical',
          }"
        >
          <div class="font-semibold">
            诊断目标：{{ store.diagnosticReport.targetAppName }}
            <span class="font-normal opacity-80 ml-2">
              生效代理：{{ store.diagnosticReport.effectiveProxy || "无（系统默认 / 直连）" }}
            </span>
          </div>
          <span class="font-mono text-[11px] opacity-80">
            {{ new Date(store.diagnosticReport.generatedAt).toLocaleString() }}
          </span>
        </div>

        <div class="grid grid-cols-1 md:grid-cols-2 gap-3">
          <div
            v-for="item in store.diagnosticReport.items"
            :key="item.id"
            class="rounded-xl border border-slate-200 bg-slate-50/40 p-3.5 space-y-2"
          >
            <div class="flex items-start justify-between gap-2">
              <div class="flex items-start gap-2 min-w-0">
                <CheckCircle2 v-if="item.status === 'pass'" class="h-4 w-4 text-emerald-600 shrink-0 mt-0.5" />
                <AlertTriangle v-else-if="item.status === 'warn'" class="h-4 w-4 text-amber-500 shrink-0 mt-0.5" />
                <XCircle v-else-if="item.status === 'fail'" class="h-4 w-4 text-rose-600 shrink-0 mt-0.5" />
                <Info v-else class="h-4 w-4 text-slate-400 shrink-0 mt-0.5" />
                <div class="min-w-0">
                  <div class="text-[10px] font-semibold uppercase tracking-wide text-slate-400">
                    {{ item.category }}
                  </div>
                  <div class="text-xs font-semibold text-slate-900">{{ item.title }}</div>
                </div>
              </div>
              <div class="flex items-center gap-1.5 shrink-0">
                <span v-if="item.latencyMs !== null" class="font-mono text-[11px] text-slate-500">
                  {{ item.latencyMs }} ms
                </span>
                <span
                  class="rounded-full px-2 py-0.5 text-[10px] font-semibold ring-1 ring-inset"
                  :class="statusStyle(item.status).badge"
                >
                  {{ statusStyle(item.status).label }}
                </span>
              </div>
            </div>

            <p class="text-xs text-slate-600 leading-relaxed break-words">{{ item.detail }}</p>

            <div
              v-if="item.suggestion"
              class="rounded-lg bg-amber-50 border border-amber-200/80 px-2.5 py-2 text-[11px] text-amber-900 leading-relaxed"
            >
              <strong>建议：</strong>{{ item.suggestion }}
            </div>
          </div>
        </div>
      </div>

      <div
        v-else
        class="mt-5 rounded-xl border border-dashed border-slate-200 bg-slate-50/50 py-8 text-center"
      >
        <p class="text-xs text-slate-500">
          点击右上角「开始一键诊断」，系统将检测本地代理、DNS/Fake-IP、Google / OpenAI / Anthropic TLS 连通性与进程冲突。
        </p>
      </div>
    </div>

    <!-- Error Log Analyzer -->
    <div class="rounded-2xl border border-slate-200 bg-white p-5 shadow-xs space-y-4">
      <div class="flex flex-wrap items-center justify-between gap-3">
        <div class="flex items-center gap-2.5">
          <div class="flex h-9 w-9 items-center justify-center rounded-xl bg-amber-50 text-amber-600">
            <FileSearch class="h-4 w-4" />
          </div>
          <div>
            <h3 class="text-sm font-semibold text-slate-900">报错日志智能诊断</h3>
            <p class="text-xs text-slate-500">粘贴 Antigravity / Claude / Codex / Gemini 报错输出，自动定位网络根因</p>
          </div>
        </div>
        <div class="flex items-center gap-1.5 text-[11px]">
          <span class="text-slate-400">示例日志：</span>
          <button
            type="button"
            class="rounded-md bg-slate-100 px-2 py-1 font-medium text-slate-600 hover:bg-slate-200"
            @click="fillSampleLog('antigravity')"
          >
            登录 EOF / TLS
          </button>
          <button
            type="button"
            class="rounded-md bg-slate-100 px-2 py-1 font-medium text-slate-600 hover:bg-slate-200"
            @click="fillSampleLog('refused')"
          >
            端口拒绝
          </button>
          <button
            type="button"
            class="rounded-md bg-slate-100 px-2 py-1 font-medium text-slate-600 hover:bg-slate-200"
            @click="fillSampleLog('fakeip')"
          >
            Fake-IP 异常
          </button>
        </div>
      </div>

      <textarea
        v-model="logInput"
        rows="4"
        placeholder="粘贴客户端或终端中的报错信息（例如 unexpected EOF、TLS handshake timeout、ECONNREFUSED 127.0.0.1:7897 等）..."
        class="w-full rounded-xl border border-slate-300 bg-slate-50/50 p-3 text-xs font-mono text-slate-800 focus:border-indigo-500 focus:bg-white focus:outline-none"
      />

      <div class="flex justify-end">
        <button
          type="button"
          class="inline-flex items-center gap-1.5 rounded-lg bg-slate-900 px-4 py-2 text-xs font-semibold text-white hover:bg-indigo-600"
          @click="store.analyzeLog(logInput)"
        >
          <Sparkles class="h-3.5 w-3.5" />
          分析错误日志
        </button>
      </div>

      <div v-if="store.logAnalysis" class="space-y-3 pt-1">
        <div class="text-xs font-medium text-slate-700 bg-slate-100 rounded-lg px-3 py-2">
          {{ store.logAnalysis.summary }}
        </div>

        <div
          v-for="hit in store.logAnalysis.hits"
          :key="hit.ruleId"
          class="rounded-xl border p-4 space-y-2.5"
          :class="
            hit.severity === 'critical'
              ? 'border-rose-200 bg-rose-50/40'
              : 'border-amber-200 bg-amber-50/40'
          "
        >
          <div class="flex items-center justify-between">
            <h4 class="text-sm font-semibold text-slate-900">{{ hit.title }}</h4>
            <span
              class="rounded-full px-2 py-0.5 text-[10px] font-semibold uppercase"
              :class="
                hit.severity === 'critical'
                  ? 'bg-rose-100 text-rose-700'
                  : 'bg-amber-100 text-amber-700'
              "
            >
              {{ hit.severity === "critical" ? "高危根因" : "注意" }}
            </span>
          </div>

          <div
            v-if="hit.matchedSnippet"
            class="rounded-lg bg-slate-900 px-3 py-1.5 font-mono text-[11px] text-amber-300 overflow-x-auto"
          >
            {{ hit.matchedSnippet }}
          </div>

          <p class="text-xs text-slate-700 leading-relaxed">{{ hit.explanation }}</p>

          <ul class="list-disc pl-4 space-y-1 text-xs text-slate-800">
            <li v-for="(rec, idx) in hit.recommendations" :key="idx">{{ rec }}</li>
          </ul>
        </div>
      </div>
    </div>
  </div>
</template>
