<script setup lang="ts">
import { computed, reactive, ref, watch } from "vue";
import { ChevronDown, Code, Eye, FolderOpen, GitPullRequestDraft, Search, Settings } from "lucide-vue-next";
import TemplateTree from "./TemplateTree.vue";
import { chooseTemplatesDir, selectTemplate, state, type View } from "../store";
import { ancestorFolders, buildTemplateTree } from "../templateTree";

const OPEN_FOLDERS_KEY = "mail-viewer:open-folders";

const templatesOpen = ref(true);
const search = ref("");
const openFolders = reactive(new Set<string>(recallOpenFolders()));

const navigation: { view: View; label: string; icon: typeof Eye }[] = [
  { view: "preview", label: "Preview", icon: Eye },
  { view: "source", label: "HTML", icon: Code },
  { view: "drafts", label: "Drafts", icon: GitPullRequestDraft },
  { view: "settings", label: "Settings", icon: Settings },
];

const query = computed(() => search.value.trim().toLowerCase());
const tree = computed(() =>
  buildTemplateTree(state.templates.filter((entry) => !query.value || entry.path.toLowerCase().includes(query.value))),
);

// The selected template stays visible, also after a reload.
watch(
  () => state.selected,
  (selected) => {
    if (selected) ancestorFolders(selected).forEach((folder) => openFolders.add(folder));
  },
  { immediate: true },
);
watch(openFolders, rememberOpenFolders);

function toggleFolder(path: string) {
  if (openFolders.has(path)) openFolders.delete(path);
  else openFolders.add(path);
}

function recallOpenFolders(): string[] {
  try {
    const stored: unknown = JSON.parse(localStorage.getItem(OPEN_FOLDERS_KEY) ?? "[]");
    return Array.isArray(stored) ? stored.filter((entry): entry is string => typeof entry === "string") : [];
  } catch {
    return [];
  }
}

function rememberOpenFolders() {
  try {
    localStorage.setItem(OPEN_FOLDERS_KEY, JSON.stringify([...openFolders]));
  } catch {
    // Storage can be unavailable; folders then start closed next time.
  }
}

const phpLine = computed(() => {
  const status = state.status;
  if (!status) return "";
  return status.phpVersion ? `PHP ${status.phpVersion}` : (status.phpError ?? "");
});

function open(template: string) {
  state.view = state.view === "settings" || state.view === "drafts" ? "preview" : state.view;
  void selectTemplate(template);
}
</script>

<template>
  <aside class="sidebar">
    <div class="workspace">
      <span class="workspace-name">Mail Viewer</span>
    </div>

    <nav class="group">
      <button
        v-for="item in navigation"
        :key="item.view"
        class="nav-item"
        :class="{ active: state.view === item.view }"
        @click="state.view = item.view"
      >
        <component :is="item.icon" :size="15" :stroke-width="1.8" />
        {{ item.label }}
        <span v-if="item.view === 'drafts' && state.drafts.length" class="badge numeric">{{ state.drafts.length }}</span>
      </button>
    </nav>

    <div class="group templates">
      <div class="group-header">
        <button class="group-title" :title="state.status?.templatesDir ?? ''" @click="templatesOpen = !templatesOpen">
          Templates <ChevronDown :size="12" :class="{ collapsed: !templatesOpen }" />
        </button>
        <button class="group-action" title="Choose templates folder" @click="chooseTemplatesDir">
          <FolderOpen :size="14" />
        </button>
      </div>
      <template v-if="templatesOpen">
        <label v-if="state.templates.length > 8" class="filter">
          <Search :size="13" class="muted" />
          <input v-model="search" placeholder="Filter" />
        </label>
        <div class="template-list">
          <TemplateTree
            :folder="tree"
            :depth="0"
            :selected="state.selected"
            :force-open="query !== ''"
            :open-folders="openFolders"
            @select="open"
            @toggle="toggleFolder"
          />
          <p v-if="query && !state.templates.some((entry) => entry.path.toLowerCase().includes(query))" class="no-match">
            No template matches.
          </p>
        </div>
      </template>
    </div>

    <footer class="php" :class="{ failed: !state.status?.phpVersion }">{{ phpLine }}</footer>
  </aside>
</template>

<style scoped>
.sidebar {
  display: flex;
  flex-direction: column;
  gap: 18px;
  width: 260px;
  flex: none;
  padding: 14px 10px 12px 14px;
  overflow: hidden;
}

.workspace {
  display: flex;
  align-items: center;
  gap: 8px;
  padding: 2px 4px;
}

.workspace-name {
  font-weight: 600;
  font-size: 14px;
}

.group {
  display: flex;
  flex-direction: column;
  gap: 1px;
}

.templates {
  flex: 1;
  min-height: 0;
}

.group-header {
  display: flex;
  align-items: center;
  justify-content: space-between;
  padding-right: 4px;
}

.group-action {
  display: grid;
  place-items: center;
  width: 22px;
  height: 22px;
  margin-bottom: 4px;
  border: 0;
  border-radius: 5px;
  background: transparent;
  color: var(--text-2);
}

.group-action:hover {
  background: var(--hover);
  color: var(--text-1);
}

.group-title {
  display: flex;
  align-items: center;
  gap: 4px;
  border: 0;
  background: none;
  padding: 2px 6px 6px;
  color: var(--text-2);
  font-size: 12px;
  font-weight: 500;
}

.group-title .collapsed {
  transform: rotate(-90deg);
}

.filter {
  display: flex;
  align-items: center;
  gap: 6px;
  margin: 0 4px 6px 2px;
  padding: 0 8px;
  height: 28px;
  border: 1px solid var(--border);
  border-radius: var(--radius);
  background: var(--panel);
}

.filter:focus-within {
  border-color: var(--focus);
}

.filter input {
  flex: 1;
  min-width: 0;
  border: 0;
  outline: none;
  background: transparent;
}

.template-list {
  display: flex;
  flex-direction: column;
  gap: 1px;
  overflow-y: auto;
  min-height: 0;
}

.nav-item {
  display: flex;
  align-items: center;
  gap: 9px;
  min-height: 30px;
  padding: 4px 8px;
  border: 0;
  border-radius: var(--radius);
  background: transparent;
  color: var(--text-1);
  text-align: left;
  cursor: pointer;
}

.nav-item svg {
  color: var(--text-2);
  flex: none;
}

.nav-item:hover {
  background: var(--hover);
}

.nav-item.active {
  background: var(--selected);
  font-weight: 500;
}

.badge {
  margin-left: auto;
  min-width: 18px;
  padding: 0 6px;
  border-radius: 999px;
  background: var(--warn-band);
  color: var(--warn);
  font-size: 11.5px;
  font-weight: 500;
  text-align: center;
}

.no-match {
  margin: 4px 8px;
  color: var(--text-3);
  font-size: 12px;
}

.php {
  padding: 0 6px;
  color: var(--text-3);
  font-size: 11.5px;
  overflow-wrap: anywhere;
}

.php.failed {
  color: var(--bad);
}
</style>
