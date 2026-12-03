<script setup lang="ts">
import { FolderOpen } from "lucide-vue-next";
import { chooseTemplatesDir, state } from "../store";
</script>

<template>
  <div class="empty">
    <template v-if="state.status?.settingsError">
      <h1>Invalid settings</h1>
      <p class="muted">{{ state.status.settingsError }}</p>
      <button class="pill" @click="state.view = 'settings'">Open settings</button>
    </template>
    <template v-else>
      <h1>{{ state.status?.templatesDir ? "No templates" : "No templates folder" }}</h1>
      <p class="muted">
        <template v-if="state.status?.templatesDirError">{{ state.status.templatesDirError }}</template>
        <template v-else-if="state.status?.templatesDir">No .php files in {{ state.status.templatesDir }}.</template>
        <template v-else>Choose the folder with the mail views in your local checkout.</template>
      </p>
      <button class="pill active" @click="chooseTemplatesDir"><FolderOpen :size="14" /> Choose folder</button>
      <p class="hint">Only the views are read. No application code or configuration is loaded.</p>
    </template>
  </div>
</template>

<style scoped>
.empty {
  display: grid;
  justify-items: center;
  align-content: center;
  gap: 6px;
  height: 100%;
  padding: 0 24px;
  text-align: center;
}

h1 {
  margin: 0;
  font-size: 20px;
  font-weight: 500;
}

p {
  margin: 0 0 14px;
  max-width: 520px;
}

.hint {
  margin-top: 12px;
  color: var(--text-3);
  font-size: 12px;
}
</style>
