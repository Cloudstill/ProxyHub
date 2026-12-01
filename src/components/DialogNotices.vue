<script setup lang="ts">
import { onBeforeUnmount, onMounted, ref } from "vue";
import { dialogNoticeHost } from "./dialogNoticeHost";

const host = ref<HTMLElement | null>(null);
onMounted(() => { dialogNoticeHost.value = host.value; });
onBeforeUnmount(() => {
  if (dialogNoticeHost.value === host.value) dialogNoticeHost.value = null;
});
</script>

<template><div ref="host" class="shrink-0 max-h-[24vh] overflow-y-auto" /></template>
