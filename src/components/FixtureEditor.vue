<script setup lang="ts">
import { computed } from "vue";
import { RotateCcw, Save } from "lucide-vue-next";
import { fixtureDirty, fixtureEdited, fixtureError, revertFixture, saveFixture, state } from "../store";
import { indentOnTab, isSaveShortcut } from "../editorKeys";

const statusLabel = computed(() => {
  if (!state.fixture.saved) return "Generated from @var, not saved";
  return fixtureEdited.value ? "Unsaved changes" : "Saved";
});

function onKeydown(event: KeyboardEvent) {
  if (isSaveShortcut(event)) {
    event.preventDefault();
    void saveFixture();
    return;
  }
  indentOnTab(event, (text) => (state.fixture.text = text));
}
</script>

<template>
  <aside class="fixture">
    <div class="card-header">
      <span class="card-title">Fixture</span>
      <span class="status" :class="{ pending: fixtureDirty }">{{ statusLabel }}</span>
      <span class="spacer" />
      <button class="icon-button" title="Revert to the last loaded fixture" :disabled="!fixtureEdited" @click="revertFixture">
        <RotateCcw :size="13" />
      </button>
      <button class="pill" :class="{ active: fixtureDirty }" title="Save (Ctrl+S)" :disabled="!fixtureDirty || !!fixtureError" @click="saveFixture">
        <Save :size="13" /> Save
      </button>
    </div>
    <textarea
      v-model="state.fixture.text"
      class="code-editor"
      :class="{ invalid: fixtureError }"
      spellcheck="false"
      aria-label="Fixture JSON"
      @keydown="onKeydown"
    />
    <p v-if="fixtureError" class="field-error">{{ fixtureError }}</p>
    <p v-else class="hint">
      <span class="mono">variables</span> become the view's variables; objects answer property reads and method calls
      (<span class="mono">"getName()": "…"</span>). <span class="mono">models</span> holds the records that
      <span class="mono">Class::model()</span> finders search.
    </p>
  </aside>
</template>

<style scoped>
.fixture {
  display: flex;
  flex-direction: column;
  gap: 8px;
  width: 400px;
  flex: none;
  padding: 12px 14px 14px;
  border-left: 1px solid var(--panel-border);
  background: var(--panel);
}

.status {
  color: var(--text-3);
  font-size: 12px;
}

.status.pending {
  color: var(--warn);
}

.hint {
  margin: 0;
  color: var(--text-3);
  font-size: 12px;
}

button:disabled {
  opacity: 0.45;
  cursor: default;
}
</style>
