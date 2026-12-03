<script setup lang="ts">
import { computed, ref } from "vue";
import { ChevronDown, CircleAlert, Plus, TriangleAlert } from "lucide-vue-next";
import { applyFix, fixLabel, state } from "../store";
import type { Fix, Issue, IssueLevel } from "../types";

const open = ref(true);

const levelLabels: Record<IssueLevel, string> = {
  error: "Error",
  stub: "Missing",
  warning: "Warning",
  notice: "Notice",
  deprecated: "Deprecated",
};

const errors = computed(() => {
  const list: { message: string; issue?: Issue }[] = [];
  if (state.renderError) list.push({ message: state.renderError });
  if (state.result?.error) list.push({ message: state.result.error.message, issue: state.result.error });
  return list;
});
const warnings = computed(() => state.result?.warnings ?? []);

function fixTitle(fix: Fix): string {
  const target = fix.target === "fixture" ? "the fixture" : "settings.json";
  return `Add ${fixLabel(fix)} = ${JSON.stringify(fix.value)} to ${target}`;
}

function location(issue: Issue): string {
  if (!issue.file) return "";
  return issue.line ? `${issue.file}:${issue.line}` : issue.file;
}
</script>

<template>
  <div v-if="errors.length || warnings.length" class="issues">
    <div v-for="error in errors" :key="error.message" class="issue-row error">
      <CircleAlert :size="14" />
      <span class="message">{{ error.message }}</span>
      <span v-if="error.issue" class="location mono">{{ location(error.issue) }}</span>
      <button v-if="error.issue?.fix" class="add-fix" :title="fixTitle(error.issue.fix)" @click="applyFix(error.issue.fix)">
        <Plus :size="12" /> Add
      </button>
    </div>
    <template v-if="warnings.length">
      <button class="issue-toggle" @click="open = !open">
        <TriangleAlert :size="14" />
        {{ warnings.length }} {{ warnings.length === 1 ? "warning" : "warnings" }}
        <ChevronDown :size="12" :class="{ collapsed: !open }" />
      </button>
      <ul v-if="open" class="warning-list">
        <li v-for="warning in warnings" :key="`${warning.level}|${warning.message}|${location(warning)}`" class="issue-row">
          <span class="level" :class="warning.level">{{ levelLabels[warning.level] }}</span>
          <span class="message">{{ warning.message }}</span>
          <span v-if="warning.count > 1" class="count numeric">×{{ warning.count }}</span>
          <span class="location mono">{{ location(warning) }}</span>
          <button v-if="warning.fix" class="add-fix" :title="fixTitle(warning.fix)" @click="applyFix(warning.fix)">
            <Plus :size="12" /> Add
          </button>
        </li>
      </ul>
    </template>
  </div>
</template>

<style scoped>
.issues {
  display: flex;
  flex-direction: column;
  gap: 6px;
  max-width: 880px;
  margin: 0 auto 14px;
}

.issue-row {
  display: flex;
  align-items: baseline;
  gap: 8px;
  padding: 6px 10px;
  border-radius: 7px;
}

.issue-row.error {
  align-items: center;
  border: 1px solid #f1cfcd;
  background: var(--bad-band);
  color: var(--bad);
}

.issue-row.error svg {
  flex: none;
}

.message {
  flex: 1;
  min-width: 0;
  overflow-wrap: anywhere;
}

.location {
  color: var(--text-3);
  white-space: nowrap;
}

.count {
  color: var(--text-2);
  font-size: 12px;
}

.issue-toggle {
  display: inline-flex;
  align-items: center;
  align-self: flex-start;
  gap: 6px;
  border: 0;
  background: none;
  padding: 2px 4px;
  color: var(--warn);
  font-weight: 500;
}

.issue-toggle .collapsed {
  transform: rotate(-90deg);
}

.warning-list {
  margin: 0;
  padding: 4px;
  list-style: none;
  border: 1px solid var(--panel-border);
  border-radius: 8px;
  background: var(--panel);
  max-height: 220px;
  overflow: auto;
}

.warning-list .issue-row:hover {
  background: var(--hover);
}

.add-fix {
  display: inline-flex;
  align-items: center;
  align-self: center;
  gap: 3px;
  flex: none;
  height: 22px;
  padding: 0 8px;
  border: 1px solid var(--border);
  border-radius: 999px;
  background: var(--panel);
  color: var(--text-1);
  font-size: 12px;
}

.add-fix:hover {
  background: var(--hover);
}

.level {
  flex: none;
  width: 76px;
  color: var(--text-2);
  font-size: 12px;
  font-weight: 500;
}

.level.stub,
.level.warning {
  color: var(--warn);
}
</style>
