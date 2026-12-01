<script setup lang="ts">
import ModalFrame from "./ModalFrame.vue";
import DialogNotices from "./DialogNotices.vue";
import { AlertTriangle, RefreshCw, Play, X } from "lucide-vue-next";
import type { ProcessInstance } from "../types";

defineProps<{
  open: boolean;
  appName: string;
  message: string;
  instances: ProcessInstance[];
}>();

const emit = defineEmits<{
  (e: "close"): void;
  (e: "force-restart"): void;
  (e: "launch-anyway"): void;
}>();
</script>

<template>
  <ModalFrame :open="open" labelled-by="conflict-title" @close="emit('close')">
      <div class="w-full max-w-md rounded-2xl bg-white shadow-2xl border border-slate-200 max-h-full overflow-y-auto">
        <div class="flex items-start justify-between px-5 pt-5 pb-3">
          <div class="flex items-center gap-3">
            <div class="flex h-10 w-10 items-center justify-center rounded-xl bg-amber-100 text-amber-600">
              <AlertTriangle class="h-5 w-5" />
            </div>
            <div>
              <h3 id="conflict-title" class="text-base font-semibold text-slate-900">检测到旧进程运行中</h3>
              <p class="text-xs text-slate-500">{{ appName }} · 单实例环境变量防失效提醒</p>
            </div>
          </div>
          <button
            type="button"
            aria-label="关闭冲突提醒"
            class="rounded-lg p-1 text-slate-400 hover:bg-slate-100 hover:text-slate-600"
            @click="emit('close')"
          >
            <X class="h-4 w-4" />
          </button>
        </div>

        <div class="px-5 py-3 space-y-3">
          <p class="text-sm text-slate-600 leading-relaxed">{{ message }}</p>
          <div class="rounded-xl bg-slate-50 border border-slate-200 p-3 max-h-36 overflow-y-auto space-y-1.5">
            <div class="text-[11px] font-semibold uppercase tracking-wide text-slate-400">
              检测到的活跃进程 ({{ instances.length }})
            </div>
            <div
              v-for="inst in instances"
              :key="inst.pid"
              class="flex items-center justify-between text-xs font-mono text-slate-700"
            >
              <span class="truncate">{{ inst.name }}</span>
              <span class="rounded bg-slate-200 px-1.5 py-0.5 text-[11px] text-slate-600">
                PID {{ inst.pid }}
              </span>
            </div>
          </div>
        </div>

        <DialogNotices />
        <p class="px-5 pb-3 text-xs text-slate-600">结束旧进程可能丢失未保存的工作。可先取消，保存工作后再启动。</p>
        <div class="flex flex-wrap items-center justify-end gap-2 bg-slate-50 border-t border-slate-200 px-5 py-3.5">
          <button type="button" autofocus class="rounded-lg px-3 py-2 text-xs font-medium text-slate-700 hover:bg-slate-100" @click="emit('close')">取消启动</button>
          <button
            type="button"
            class="rounded-lg border border-slate-300 bg-white px-3 py-2 text-xs font-medium text-slate-700 hover:bg-slate-100 inline-flex items-center gap-1.5"
            @click="emit('launch-anyway')"
          >
            <Play class="h-3.5 w-3.5" />
            仍直接启动
          </button>
          <button
            type="button"
            class="rounded-lg bg-amber-600 px-3.5 py-2 text-xs font-semibold text-white shadow-sm hover:bg-amber-700 inline-flex items-center gap-1.5"
            @click="emit('force-restart')"
          >
            <RefreshCw class="h-3.5 w-3.5" />
            结束旧进程并重启
          </button>
        </div>
      </div>
  </ModalFrame>
</template>
