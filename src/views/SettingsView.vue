<script setup lang="ts">
import { computed, onMounted, ref } from "vue";
import { Check, Copy, RotateCcw, Save } from "lucide-vue-next";
import { api } from "../api";
import { errorMessage, jsonObjectError, reloadEverything, state } from "../store";
import { indentOnTab, isSaveShortcut } from "../editorKeys";

const text = ref("");
const loadedText = ref("");
const saveError = ref<string | null>(null);
const jsonError = computed(() => jsonObjectError(text.value));
const edited = computed(() => text.value !== loadedText.value);

const COPIED_FEEDBACK_MS = 1500;
const copied = ref(false);
const mcpCommand = computed(() => {
  const status = state.status;
  if (!status?.mcpUrl || !status.mcpToken) return null;
  return `claude mcp add --transport http mail-viewer ${status.mcpUrl} --header "Authorization: Bearer ${status.mcpToken}"`;
});

async function copyMcpCommand() {
  if (!mcpCommand.value) return;
  try {
    await navigator.clipboard.writeText(mcpCommand.value);
    copied.value = true;
    window.setTimeout(() => (copied.value = false), COPIED_FEEDBACK_MS);
  } catch (error) {
    state.notice = `Could not copy: ${errorMessage(error)}`;
  }
}

const keys: [string, string][] = [
  [
    "templatesDir",
    "Folder with the mail views. Relative paths are relative to the workspace folder. {language} stands for the language picked in the preview, as in messages/{language}/mail.",
  ],
  ["layout", '"builtin" (a stand-in SHARC layout), "none", or a layout file that echoes $content. Can use {language}.'],
  ["language", "Yii::app()->language and the language Yii::t translates to."],
  ["messagesDir", "Yii messages folder (<language>/<category>.php) for Yii::t; null shows the source strings."],
  ["baseUrl", "Used by createAbsoluteUrl and by the built-in layout's images."],
  ["php", "PHP binary that renders the templates."],
  ["theme", "The ThemeStyle defaults (dcwms ThemeStyle.php). params.design[group][key] overrides them, as in dcwms."],
  ["constants", "Global constants such as SHARC_SUPPORT_EMAIL."],
  ["classConstants", "Constants of model classes, such as Trailer::TYPE_AUTO_TRAILER."],
  ["staticMethods", "Return values of static calls on model classes, such as Trailer::fsk2String, whatever the arguments."],
  ["params", "Yii::app()->params."],
  ["models", "Model records for every template; a fixture's models replace them per class."],
  ["browser", "Chromium-based browser (Chrome, Chromium, Edge) that the JPG export runs headless. null looks for one on the PATH."],
  ["mcpToken", "The bearer token of the MCP endpoint. Generated on first start; change it to lock out an old Claude Code config."],
  [
    "aliases",
    "Folders of Yii path aliases for Yii::getPathOfAlias: one folder, or a list tried in order, such as [\"<overwrite>/protected\", \"<base>/protected\"]. Without an entry, application is the nearest protected folder above the templates and webroot the folder above it.",
  ],
];

async function load() {
  const settings = await api.getSettings();
  text.value = settings.text;
  loadedText.value = settings.text;
}

async function save() {
  if (jsonError.value) return;
  try {
    await api.saveSettings(text.value);
    loadedText.value = text.value;
    saveError.value = null;
    await reloadEverything();
  } catch (error) {
    saveError.value = errorMessage(error);
  }
}

function onKeydown(event: KeyboardEvent) {
  if (isSaveShortcut(event)) {
    event.preventDefault();
    void save();
    return;
  }
  indentOnTab(event, (updated) => (text.value = updated));
}

onMounted(async () => {
  try {
    await load();
  } catch (error) {
    state.notice = errorMessage(error);
  }
});
</script>

<template>
  <div class="settings">
    <div class="card editor-card">
      <div class="card-header">
        <span class="card-title">settings.json</span>
        <span class="muted mono path">{{ state.status?.workspaceDir }}</span>
        <span class="spacer" />
        <button class="icon-button" title="Revert" :disabled="!edited" @click="text = loadedText">
          <RotateCcw :size="13" />
        </button>
        <button class="pill" :class="{ active: edited }" title="Save (Ctrl+S)" :disabled="!edited || !!jsonError" @click="save">
          <Save :size="13" /> Save
        </button>
      </div>
      <textarea
        v-model="text"
        class="code-editor"
        :class="{ invalid: jsonError || saveError }"
        spellcheck="false"
        aria-label="Settings JSON"
        @keydown="onKeydown"
      />
      <p v-if="jsonError || saveError" class="field-error">{{ jsonError ?? saveError }}</p>
    </div>
    <div class="side">
      <div v-if="mcpCommand" class="card">
        <div class="card-header">
          <span class="card-title">Claude Code</span>
          <span class="spacer" />
          <button class="pill" @click="copyMcpCommand">
            <component :is="copied ? Check : Copy" :size="13" /> {{ copied ? "Copied" : "Copy" }}
          </button>
        </div>
        <p class="muted">
          Connect Claude Code to edit templates and the layout as drafts. Run this once in a terminal; drafts then appear
          under Drafts for you to apply.
        </p>
        <pre class="mono command">{{ mcpCommand }}</pre>
      </div>
      <div class="card legend">
        <div class="card-header"><span class="card-title">Keys</span></div>
        <dl>
          <template v-for="[key, description] in keys" :key="key">
            <dt class="mono">{{ key }}</dt>
            <dd>{{ description }}</dd>
          </template>
        </dl>
      </div>
    </div>
  </div>
</template>

<style scoped>
.settings {
  display: grid;
  grid-template-columns: minmax(0, 1fr) 340px;
  gap: 12px;
  height: 100%;
  padding: 10px 14px 16px;
}

.editor-card {
  display: flex;
  flex-direction: column;
  gap: 8px;
  padding-bottom: 14px;
}

.path {
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}

.side {
  display: flex;
  flex-direction: column;
  gap: 12px;
  min-height: 0;
}

.side p {
  margin: 0 0 8px;
}

.command {
  margin: 0 0 6px;
  padding: 8px 10px;
  border-radius: 7px;
  background: var(--band);
  white-space: pre-wrap;
  overflow-wrap: anywhere;
}

.legend {
  flex: 1;
  min-height: 0;
  overflow: auto;
}

dl {
  margin: 0;
}

dt {
  margin-top: 10px;
  color: var(--text-1);
}

dd {
  margin: 2px 0 0;
  color: var(--text-2);
}

button:disabled {
  opacity: 0.45;
  cursor: default;
}

.field-error {
  margin: 0;
}
</style>
