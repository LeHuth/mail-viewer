<script setup lang="ts">
import { computed, ref, watch } from "vue";
import { Check, FileCode, LayoutTemplate, TriangleAlert, Trash2 } from "lucide-vue-next";
import { api } from "../api";
import { applyDraft, discardDraft, errorMessage, state } from "../store";
import { lineDiff } from "../lineDiff";
import type { DraftDetail } from "../types";

const selectedPath = ref<string | null>(null);
const detail = ref<DraftDetail | null>(null);

// Keeps a valid selection while drafts come and go.
watch(
  () => state.drafts.map((draft) => draft.path).join("\n"),
  () => {
    if (!state.drafts.some((draft) => draft.path === selectedPath.value)) {
      selectedPath.value = state.drafts[0]?.path ?? null;
    }
  },
  { immediate: true },
);

// Reloads the diff when the selection changes and whenever the draft list refreshes,
// which happens each time Claude Code writes a draft.
watch(
  [selectedPath, () => state.drafts],
  async ([path]) => {
    if (!path) {
      detail.value = null;
      return;
    }
    try {
      detail.value = await api.getDraft(path);
    } catch (error) {
      state.notice = errorMessage(error);
    }
  },
  { immediate: true },
);

/** What Apply changes: the real file as it is now, against the draft. */
const diff = computed(() => (detail.value ? lineDiff(detail.value.current ?? detail.value.base, detail.value.text) : []));
const changedLines = computed(() => diff.value.filter((line) => line.kind !== "same").length);

function fileName(path: string) {
  return path.split("/").pop() ?? path;
}

function folder(path: string) {
  return path.split("/").slice(0, -1).join("/");
}

async function apply(force: boolean) {
  if (!detail.value) return;
  if (force && !window.confirm("The real file changed since the draft started. Overwrite it with the draft?")) return;
  await applyDraft(detail.value.path, force);
}

async function discard() {
  if (!detail.value) return;
  if (!window.confirm(`Discard the draft of ${fileName(detail.value.path)}?`)) return;
  await discardDraft(detail.value.path);
}
</script>

<template>
  <div v-if="!state.drafts.length" class="empty">
    <h1>No drafts</h1>
    <p class="muted">When Claude Code edits a template or the layout through the MCP server, the draft shows up here.</p>
  </div>
  <div v-else class="drafts">
    <ul class="draft-list">
      <li v-for="draft in state.drafts" :key="draft.path">
        <button class="draft-item" :class="{ active: draft.path === selectedPath }" :title="draft.path" @click="selectedPath = draft.path">
          <component :is="draft.kind === 'layout' ? LayoutTemplate : FileCode" :size="15" :stroke-width="1.8" />
          <span class="draft-label">
            <span class="draft-name">{{ fileName(draft.path) }}</span>
            <span class="draft-folder">{{ folder(draft.path) }}</span>
          </span>
          <TriangleAlert v-if="draft.conflict" :size="13" class="conflict-icon" aria-label="The real file changed" />
        </button>
      </li>
    </ul>

    <div v-if="detail" class="card diff-card">
      <div class="card-header">
        <span class="card-title">{{ fileName(detail.path) }}</span>
        <span class="muted numeric">{{ changedLines }} changed {{ changedLines === 1 ? "line" : "lines" }}</span>
        <span class="spacer" />
        <button class="pill" @click="discard"><Trash2 :size="13" /> Discard</button>
        <button v-if="!detail.conflict" class="pill active" @click="apply(false)"><Check :size="13" /> Apply</button>
        <button v-else class="pill danger" @click="apply(true)"><TriangleAlert :size="13" /> Apply anyway</button>
      </div>
      <p v-if="detail.conflict" class="conflict">
        The real file changed since the draft started. The diff shows the real file as it is now against the draft;
        Apply anyway would replace those changes too.
      </p>
      <p class="path mono">{{ detail.path }}</p>
      <div class="diff mono">
        <div v-for="(line, index) in diff" :key="index" class="diff-line" :class="line.kind">
          <span class="number">{{ line.oldNumber ?? "" }}</span>
          <span class="number">{{ line.newNumber ?? "" }}</span>
          <span class="sign">{{ line.kind === "added" ? "+" : line.kind === "removed" ? "−" : " " }}</span>
          <span class="text">{{ line.text }}</span>
        </div>
      </div>
    </div>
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

.empty h1 {
  margin: 0;
  font-size: 20px;
  font-weight: 500;
}

.empty p {
  max-width: 460px;
}

.drafts {
  display: grid;
  grid-template-columns: 260px minmax(0, 1fr);
  gap: 12px;
  height: 100%;
  padding: 10px 14px 16px;
}

.draft-list {
  margin: 0;
  padding: 0;
  list-style: none;
  overflow-y: auto;
}

.draft-item {
  display: flex;
  align-items: center;
  gap: 8px;
  width: 100%;
  min-height: 34px;
  padding: 4px 8px;
  border: 0;
  border-radius: var(--radius);
  background: transparent;
  text-align: left;
}

.draft-item svg {
  flex: none;
  color: var(--text-2);
}

.draft-item:hover {
  background: var(--hover);
}

.draft-item.active {
  background: var(--selected);
  font-weight: 500;
}

.draft-label {
  display: flex;
  flex-direction: column;
  flex: 1;
  min-width: 0;
  line-height: 1.25;
}

.draft-name,
.draft-folder {
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}

.draft-folder {
  color: var(--text-3);
  font-size: 11.5px;
  font-weight: 400;
  direction: rtl;
  text-align: left;
}

.draft-item .conflict-icon {
  color: var(--warn);
}

.diff-card {
  display: flex;
  flex-direction: column;
  min-height: 0;
}

.pill.danger {
  border-color: #f1cfcd;
  background: var(--bad-band);
  color: var(--bad);
}

.conflict {
  margin: 0 0 8px;
  padding: 8px 10px;
  border-radius: 7px;
  background: var(--warn-band);
  color: var(--warn);
}

.path {
  margin: 0 0 8px;
  color: var(--text-3);
  overflow-wrap: anywhere;
}

.diff {
  flex: 1;
  min-height: 0;
  overflow: auto;
  border-radius: 8px;
  background: var(--band);
  padding: 6px 0;
  line-height: 1.55;
}

.diff-line {
  display: grid;
  grid-template-columns: 44px 44px 18px max-content;
  white-space: pre;
}

.diff-line.added {
  background: #e6f4ea;
}

.diff-line.removed {
  background: var(--bad-band);
}

.number {
  padding-right: 8px;
  color: var(--text-3);
  text-align: right;
  user-select: none;
}

.sign {
  color: var(--text-2);
  user-select: none;
}

.added .sign {
  color: var(--good);
}

.removed .sign {
  color: var(--bad);
}
</style>
