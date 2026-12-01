import { shallowRef } from "vue";

// A native modal makes the rest of the page inert. Move the single notification
// stream inside its panel so that a failed operation remains visible and announced.
export const dialogNoticeHost = shallowRef<HTMLElement | null>(null);
