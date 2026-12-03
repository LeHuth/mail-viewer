<script setup lang="ts">
import { Braces, ChevronRight, FileCode, Folder, FolderOpen, PencilLine } from "lucide-vue-next";
import type { TemplateFolder } from "../templateTree";

const props = defineProps<{
  folder: TemplateFolder;
  depth: number;
  selected: string | null;
  /** While filtering, every folder is open. */
  forceOpen: boolean;
  openFolders: Set<string>;
}>();

const emit = defineEmits<{ select: [path: string]; toggle: [path: string] }>();

const INDENT_PX = 14;
const BASE_PADDING_PX = 8;

function indent(depth: number) {
  return { paddingLeft: `${BASE_PADDING_PX + depth * INDENT_PX}px` };
}

function isOpen(path: string) {
  return props.forceOpen || props.openFolders.has(path);
}
</script>

<template>
  <template v-for="child in folder.folders" :key="child.path">
    <button class="nav-item folder" :style="indent(depth)" :title="child.path" @click="emit('toggle', child.path)">
      <ChevronRight :size="12" class="chevron" :class="{ open: isOpen(child.path) }" />
      <component :is="isOpen(child.path) ? FolderOpen : Folder" :size="15" :stroke-width="1.8" />
      <span class="label">{{ child.name }}</span>
    </button>
    <TemplateTree
      v-if="isOpen(child.path)"
      :folder="child"
      :depth="depth + 1"
      :selected="selected"
      :force-open="forceOpen"
      :open-folders="openFolders"
      @select="(path) => emit('select', path)"
      @toggle="(path) => emit('toggle', path)"
    />
  </template>
  <button
    v-for="file in folder.files"
    :key="file.path"
    class="nav-item template"
    :class="{ active: file.path === selected }"
    :style="indent(depth)"
    :title="file.path"
    @click="emit('select', file.path)"
  >
    <!-- Lines file icons up with the folder icons, which follow a chevron. -->
    <span class="chevron-space" />
    <FileCode :size="15" :stroke-width="1.8" />
    <span class="label">{{ file.name }}</span>
    <PencilLine v-if="file.hasDraft" :size="12" class="has-draft" aria-label="Has a draft from Claude Code" />
    <Braces v-if="file.hasFixture" :size="12" class="has-fixture" aria-label="Has a saved fixture" />
  </button>
</template>

<style scoped>
.nav-item {
  display: flex;
  align-items: center;
  gap: 6px;
  min-height: 28px;
  padding: 3px 8px;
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

.folder .label {
  color: var(--text-2);
}

.label {
  flex: 1;
  min-width: 0;
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}

.chevron {
  transition: transform 120ms ease;
}

.chevron.open {
  transform: rotate(90deg);
}

.chevron-space {
  width: 12px;
  flex: none;
}

.nav-item .has-fixture {
  color: var(--text-3);
}

.nav-item .has-draft {
  color: var(--warn);
}
</style>
