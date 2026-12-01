<script setup lang="ts">
import { onBeforeUnmount, ref, watch } from "vue";

const props = defineProps<{
  open: boolean;
  labelledBy: string;
  drawer?: boolean;
  busy?: boolean;
  fallbackFocusId?: string;
}>();
const emit = defineEmits<{ (event: "close"): void }>();
const dialog = ref<HTMLDialogElement | null>(null);
let opener: Element | null = null;

watch(() => [dialog.value, props.open] as const, ([el, open]) => {
  if (!el) return;
  if (open && !el.open) {
    opener = document.activeElement;
    el.showModal();
  } else if (!open && el.open) {
    el.close();
    // Native restoration has no target if the user just deleted the originating card.
    if (!opener?.isConnected && props.fallbackFocusId) {
      document.getElementById(props.fallbackFocusId)?.focus();
    }
    opener = null;
  }
}, { flush: "post" });

onBeforeUnmount(() => dialog.value?.close());

function requestClose() {
  if (!props.busy) emit("close");
}
</script>

<template>
  <Teleport to="body">
    <dialog
      ref="dialog"
      class="modal-frame"
      :class="{ 'modal-frame--drawer': drawer }"
      :aria-labelledby="labelledBy"
      :aria-busy="busy || undefined"
      @cancel.prevent="requestClose"
      @click.self="requestClose"
    >
      <slot v-if="open" />
    </dialog>
  </Teleport>
</template>

<style>
.modal-frame {
  position: fixed;
  inset: 0;
  margin: 0;
  border: 0;
  width: 100%;
  max-width: none;
  height: 100%;
  max-height: none;
  color: inherit;
  background: transparent;
  padding: 1rem;
  overflow: auto;
}
.modal-frame[open] {
  display: flex;
  align-items: center;
  justify-content: center;
}
.modal-frame--drawer[open] {
  justify-content: flex-end;
  padding: 0;
}
.modal-frame::backdrop {
  background: rgb(15 23 42 / 45%);
  backdrop-filter: blur(2px);
}
html:has(.modal-frame[open]) { overflow: hidden; }
.modal-frame :focus-visible {
  outline: 2px solid #4338ca;
  outline-offset: 2px;
}
</style>
