<script setup lang="ts">
import ModalFrame from "./ModalFrame.vue";
import DialogNotices from "./DialogNotices.vue";
import { onBeforeUnmount, ref, watch } from "vue";
import { Check, Copy, Download, ShieldCheck, X } from "lucide-vue-next";
import { api, isTauriRuntime } from "../api/tauri";
import { useProxyHubStore } from "../stores/proxyhub";

const props = defineProps<{
  open: boolean;
}>();

const emit = defineEmits<{
  (e: "close"): void;
}>();

const store = useProxyHubStore();
const sanitize = ref(true);
const jsonContent = ref("");
const copied = ref(false);
const busy = ref(false);
let copiedTimer: ReturnType<typeof setTimeout> | undefined;

watch(() => props.open, (isOpen) => {
  if (!isOpen) {
    sanitize.value = true;
    copied.value = false;
    clearTimeout(copiedTimer);
  }
});

onBeforeUnmount(() => clearTimeout(copiedTimer));


watch(
  () => [props.open, sanitize.value] as const,
  async ([isOpen, redact], _previous, onCleanup) => {
    let current = true;
    onCleanup(() => (current = false));
    jsonContent.value = "";
    if (!isOpen) return;
    try {
      const content = await store.getExportJson(redact);
      if (current) jsonContent.value = content;
    } catch (err) {
      if (current) store.notify("error", `生成导出预览失败: ${String(err)}`);
    }
  },
  { immediate: true }
);

function requestClose() {
  if (!busy.value) emit("close");
}

async function copyJson() {
  if (!jsonContent.value || busy.value) return;
  const content = jsonContent.value;
  busy.value = true;
  try {
    await navigator.clipboard.writeText(content);
    copied.value = true;
    store.notify("success", "已复制配置 JSON 到剪贴板");
    clearTimeout(copiedTimer);
    copiedTimer = setTimeout(() => (copied.value = false), 2000);
  } catch (err) {
    store.notify("error", `复制配置失败: ${String(err)}`);
  } finally {
    busy.value = false;
  }
}

async function saveToFile() {
  if (!jsonContent.value || busy.value) return;
  const content = jsonContent.value;
  busy.value = true;
  try {
    if (!isTauriRuntime()) {
      const blob = new Blob([content], { type: "application/json" });
      const url = URL.createObjectURL(blob);
      try {
        const a = document.createElement("a");
        a.href = url;
        a.download = "proxyhub-config.json";
        a.click();
      } finally {
        URL.revokeObjectURL(url);
      }
      store.notify("success", "已下载 proxyhub-config.json");
      return;
    }
    const target = await api.pickSaveFile("proxyhub-config.json", "json", "JSON 配置文件");
    if (target) {
      await api.saveTextFile(target, content);
      store.notify("success", `配置已导出至 ${target}`);
    }
  } catch (err) {
    store.notify("error", `导出配置失败: ${String(err)}`);
  } finally {
    busy.value = false;
  }
}
</script>

<template>
  <ModalFrame :open="open" :busy="busy" labelled-by="export-title" @close="emit('close')">
      <div class="w-full max-w-2xl rounded-2xl bg-white shadow-2xl border border-slate-200 overflow-hidden flex flex-col max-h-[85vh]">
        <div class="flex items-center justify-between border-b border-slate-200 px-5 py-4">
          <div>
            <h3 id="export-title" class="text-base font-semibold text-slate-900">导出 ProxyHub 配置 JSON</h3>
            <p class="text-xs text-slate-500 mt-0.5">可用于备份、多机同步或分享给团队成员</p>
          </div>
          <button
            type="button"
            class="rounded-lg p-1.5 text-slate-400 hover:bg-slate-100 hover:text-slate-600"
            @click="requestClose"
            :disabled="busy"
            aria-label="关闭配置导出" autofocus
          >
            <X class="h-4 w-4" />
          </button>
        </div>

        <div class="flex items-center justify-between bg-slate-50 px-5 py-2.5 border-b border-slate-200">
          <label class="inline-flex items-center gap-2 text-xs text-slate-700 cursor-pointer">
            <input
              v-model="sanitize"
              :disabled="busy"
              type="checkbox"
              class="rounded border-slate-300 text-indigo-600 focus:ring-indigo-500"
            />
            <ShieldCheck class="h-4 w-4 text-emerald-600" />
            脱敏导出（隐藏代理密码与 Clash Controller Secret）
          </label>
        </div>

        <div class="min-h-0 flex-1 overflow-auto bg-slate-950 p-4">
          <pre class="text-xs font-mono text-slate-200 leading-relaxed whitespace-pre-wrap">{{ jsonContent }}</pre>
        </div>

        <DialogNotices />
        <div class="flex flex-wrap items-center justify-end gap-2.5 border-t border-slate-200 bg-white px-5 py-3.5">
          <button
            type="button"
            class="inline-flex items-center gap-1.5 rounded-lg border border-slate-300 bg-white px-3.5 py-2 text-xs font-medium text-slate-700 hover:bg-slate-50"
            @click="copyJson"
            :disabled="!jsonContent || busy"
          >
            <Check v-if="copied" class="h-3.5 w-3.5 text-emerald-600" />
            <Copy v-else class="h-3.5 w-3.5" />
            {{ copied ? "已复制" : "复制 JSON" }}
          </button>
          <button
            type="button"
            class="inline-flex items-center gap-1.5 rounded-lg bg-indigo-600 px-3.5 py-2 text-xs font-semibold text-white shadow-sm hover:bg-indigo-700"
            @click="saveToFile"
            :disabled="!jsonContent || busy"
          >
            <Download class="h-3.5 w-3.5" />
            保存为文件
          </button>
        </div>
      </div>
  </ModalFrame>
</template>
