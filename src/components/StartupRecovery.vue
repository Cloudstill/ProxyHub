<script setup lang="ts">
import { FileWarning, RefreshCw } from "lucide-vue-next";

defineProps<{ phase: "idle" | "loading" | "failed" | "retrying"; path: string }>();
const emit = defineEmits<{ (event: "retry"): void }>();
</script>

<template>
  <section
    v-if="phase === 'failed' || phase === 'retrying'"
    aria-labelledby="config-recovery-title"
    class="mx-auto max-w-xl rounded-2xl border border-amber-200 bg-white p-5 shadow-xs sm:p-6"
  >
    <div :role="phase === 'failed' ? 'alert' : undefined">
      <div class="flex items-center gap-3">
        <div class="flex h-10 w-10 shrink-0 items-center justify-center rounded-xl bg-amber-100 text-amber-800">
          <FileWarning class="h-5 w-5" aria-hidden="true" />
        </div>
        <h2 id="config-recovery-title" class="text-base font-semibold text-slate-900">无法读取本地配置</h2>
      </div>
      <p class="mt-3 text-sm leading-relaxed text-slate-700">
        为保护现有配置，已暂停编辑、自动发现和启动应用。请先备份原文件，检查文件权限或修复 JSON，也可以使用已知可用的备份恢复。
      </p>
    </div>
    <dl class="mt-4 rounded-lg border border-slate-200 bg-slate-50 p-3">
      <dt class="text-xs font-medium text-slate-700">配置文件位置</dt>
      <dd class="mt-1 text-sm text-slate-800">
        <code v-if="path" class="select-all break-all">{{ path }}</code>
        <span v-else>路径暂不可用</span>
      </dd>
    </dl>
    <div class="mt-4 flex flex-wrap items-center gap-3">
      <button
        type="button"
        class="inline-flex min-h-10 items-center gap-2 rounded-lg bg-indigo-600 px-4 py-2 text-sm font-semibold text-white hover:bg-indigo-700 focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-indigo-700 aria-disabled:opacity-60"
        :aria-disabled="phase === 'retrying'"
        @click="emit('retry')"
      >
        <RefreshCw class="h-4 w-4" :class="phase === 'retrying' ? 'motion-safe:animate-spin' : ''" aria-hidden="true" />
        {{ phase === "retrying" ? "正在重新读取…" : "重新读取配置" }}
      </button>
      <p class="text-xs text-slate-600">处理好文件后，无需重启程序。</p>
    </div>
  </section>
  <p v-else role="status" class="mx-auto max-w-xl rounded-2xl border border-slate-200 bg-white px-5 py-4 text-sm text-slate-700">
    正在读取本地配置…
  </p>
</template>
