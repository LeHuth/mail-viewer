<script setup lang="ts">
import { computed } from "vue";
import FixtureEditor from "../components/FixtureEditor.vue";
import IssueList from "../components/IssueList.vue";
import MailFrame from "../components/MailFrame.vue";
import { state, type FrameWidth } from "../store";

const frameWidths: Record<FrameWidth, string> = { desktop: "800px", mobile: "375px", fill: "100%" };
const frameWidth = computed(() => frameWidths[state.frameWidth]);
</script>

<template>
  <div class="preview">
    <div class="canvas">
      <IssueList />
      <MailFrame v-if="state.result" :html="state.result.html" :width="frameWidth" />
    </div>
    <FixtureEditor v-if="state.fixtureOpen" />
  </div>
</template>

<style scoped>
.preview {
  display: flex;
  height: 100%;
  min-height: 0;
}

.canvas {
  flex: 1;
  min-width: 0;
  overflow: auto;
  padding: 18px 18px 28px;
  background: var(--canvas);
}
</style>
