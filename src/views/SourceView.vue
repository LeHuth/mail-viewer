<script setup lang="ts">
import { ref } from "vue";
import { Check, Copy } from "lucide-vue-next";
import { errorMessage, state } from "../store";

const COPIED_FEEDBACK_MS = 1500;
const copied = ref(false);

async function copy() {
  if (!state.result) return;
  try {
    await navigator.clipboard.writeText(state.result.html);
    copied.value = true;
    window.setTimeout(() => (copied.value = false), COPIED_FEEDBACK_MS);
  } catch (error) {
    state.notice = `Could not copy: ${errorMessage(error)}`;
  }
}
</script>

<template>
  <div class="source">
    <div class="card">
      <div class="card-header">
        <span class="card-title">Rendered HTML</span>
        <span v-if="state.result" class="muted numeric">{{ state.result.html.length.toLocaleString() }} characters</span>
        <span class="spacer" />
        <button class="pill" :disabled="!state.result" @click="copy">
          <component :is="copied ? Check : Copy" :size="13" /> {{ copied ? "Copied" : "Copy" }}
        </button>
      </div>
      <pre class="mono">{{ state.result?.html ?? "" }}</pre>
    </div>
  </div>
</template>

<style scoped>
.source {
  height: 100%;
  padding: 10px 14px 16px;
}

.card {
  display: flex;
  flex-direction: column;
  height: 100%;
}

pre {
  flex: 1;
  margin: 0;
  padding: 10px 12px;
  overflow: auto;
  border-radius: 8px;
  background: var(--band);
  line-height: 1.55;
}
</style>
