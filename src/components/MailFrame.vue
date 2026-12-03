<script setup lang="ts">
import { onBeforeUnmount, ref } from "vue";

defineProps<{ html: string; width: string }>();

const frame = ref<HTMLIFrameElement>();
const height = ref(600);
let resizeObserver: ResizeObserver | undefined;

// The frame grows with the mail, so the canvas scrolls like a mail client.
// It keeps its height until the next document loads, so a re-render doesn't jump.
function fitToContent() {
  const document = frame.value?.contentDocument;
  if (!document) return;
  const measure = () => (height.value = Math.max(document.documentElement.scrollHeight, 200));
  measure();
  resizeObserver?.disconnect();
  resizeObserver = new ResizeObserver(measure);
  resizeObserver.observe(document.documentElement);
}

onBeforeUnmount(() => resizeObserver?.disconnect());
</script>

<template>
  <!-- allow-same-origin without allow-scripts: the parent can measure the mail, the mail runs no code. -->
  <iframe
    ref="frame"
    class="mail-frame"
    title="Rendered mail"
    sandbox="allow-same-origin"
    :srcdoc="html"
    :style="{ width, height: `${height}px` }"
    @load="fitToContent"
  />
</template>

<style scoped>
.mail-frame {
  display: block;
  margin: 0 auto;
  max-width: 100%;
  border: 0;
  border-radius: 6px;
  background: #ffffff;
  box-shadow:
    0 1px 3px rgba(0, 0, 0, 0.08),
    0 8px 28px rgba(0, 0, 0, 0.06);
  transition: width 220ms cubic-bezier(0.2, 0.7, 0.2, 1);
}
</style>
