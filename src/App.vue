<script setup lang="ts">
import { computed, onMounted, watch } from "vue";
import { Braces, ChevronRight, ImageDown, Maximize2, Monitor, RotateCw, Smartphone, X } from "lucide-vue-next";
import DraftsView from "./views/DraftsView.vue";
import AppSidebar from "./components/AppSidebar.vue";
import EmptyState from "./components/EmptyState.vue";
import PreviewView from "./views/PreviewView.vue";
import SourceView from "./views/SourceView.vue";
import SettingsView from "./views/SettingsView.vue";
import {
  errorMessage,
  exportJpg,
  refreshDrafts,
  refreshStatus,
  refreshTemplates,
  render,
  state,
  watchFiles,
  type FrameWidth,
  type View,
} from "./store";

const viewLabels: Record<View, string> = { preview: "Preview", source: "HTML", drafts: "Drafts", settings: "Settings" };
const viewComponents = { preview: PreviewView, source: SourceView, drafts: DraftsView, settings: SettingsView };
/** Views that make sense without a selected template. */
const standaloneViews: View[] = ["drafts", "settings"];
const frameWidths: { width: FrameWidth; label: string; icon: typeof Monitor }[] = [
  { width: "desktop", label: "800", icon: Monitor },
  { width: "mobile", label: "375", icon: Smartphone },
  { width: "fill", label: "Fill", icon: Maximize2 },
];

const folderName = computed(() => state.status?.templatesDir?.split(/[\\/]/).filter(Boolean).pop() ?? "No folder");
// Settings stay reachable without templates, so a broken templatesDir can be fixed there.
const showsEmptyState = computed(() => !standaloneViews.includes(state.view) && !state.selected);
const isStandaloneView = computed(() => standaloneViews.includes(state.view));
const warningCount = computed(() => state.result?.warnings.length ?? 0);
const hasError = computed(() => Boolean(state.renderError || state.result?.error));

// The view lives in the URL hash so a reload keeps it.
const hashView = window.location.hash.slice(1);
if (hashView in viewLabels) state.view = hashView as View;
watch(
  () => state.view,
  (view) => history.replaceState(null, "", `#${view}`),
);
watch(() => [state.language, state.useDrafts], render);

/** Keeps typing responsive: one render per pause, not per key. */
const RENDER_DELAY_MS = 300;
let renderTimer: number | undefined;
watch(
  () => state.fixture.text,
  () => {
    window.clearTimeout(renderTimer);
    renderTimer = window.setTimeout(render, RENDER_DELAY_MS);
  },
);

onMounted(async () => {
  try {
    await refreshStatus();
    await refreshTemplates();
    await refreshDrafts();
  } catch (error) {
    state.notice = errorMessage(error);
  }
  watchFiles();
});
</script>

<template>
  <div class="layout">
    <AppSidebar />
    <main class="panel">
      <header class="topbar">
        <span class="crumb" :title="state.status?.templatesDir ?? ''">{{ folderName }}</span>
        <ChevronRight :size="14" class="crumb-separator" />
        <span class="crumb current">{{ isStandaloneView ? viewLabels[state.view] : (state.selected ?? "No template") }}</span>
        <span v-if="state.result && !isStandaloneView" class="crumb-meta numeric">
          <span v-if="hasError" class="meta-error">Error</span>
          <span v-if="warningCount" class="meta-warning">{{ warningCount }} {{ warningCount === 1 ? "warning" : "warnings" }}</span>
          <span>{{ state.result.durationMs }} ms</span>
        </span>
      </header>

      <div v-if="state.view === 'preview' && state.selected" class="viewbar">
        <div class="segmented" role="group" aria-label="Frame width">
          <button
            v-for="option in frameWidths"
            :key="option.width"
            :class="{ active: state.frameWidth === option.width }"
            @click="state.frameWidth = option.width"
          >
            <component :is="option.icon" :size="13" /> {{ option.label }}
          </button>
        </div>
        <div v-if="(state.status?.languages.length ?? 0) > 1" class="segmented" role="group" aria-label="Language">
          <button :class="{ active: state.language === null }" title="Language from the fixture or settings" @click="state.language = null">
            Default
          </button>
          <button
            v-for="language in state.status?.languages"
            :key="language"
            :class="{ active: state.language === language }"
            @click="state.language = language"
          >
            {{ language }}
          </button>
        </div>
        <div v-if="state.drafts.length" class="segmented" role="group" aria-label="Drafts in the preview">
          <button :class="{ active: state.useDrafts }" title="Render Claude's drafts instead of the real files" @click="state.useDrafts = true">
            Drafts
            <span v-if="state.result?.usedDrafts.length" class="draft-dot" />
          </button>
          <button :class="{ active: !state.useDrafts }" title="Render the real files" @click="state.useDrafts = false">Original</button>
        </div>
        <span class="spacer" />
        <button class="icon-button" title="Render again" @click="render"><RotateCw :size="13" /></button>
        <button class="pill" :disabled="state.exporting" title="Save the preview as a JPG" @click="exportJpg">
          <ImageDown :size="13" /> {{ state.exporting ? "Saving…" : "JPG" }}
        </button>
        <button class="pill" :class="{ active: state.fixtureOpen }" @click="state.fixtureOpen = !state.fixtureOpen">
          <Braces :size="13" /> Fixture
        </button>
      </div>

      <div v-if="state.notice" class="notice">
        {{ state.notice }}
        <button class="icon-button" @click="state.notice = null"><X :size="13" /></button>
      </div>

      <Transition name="fade">
        <div v-if="state.rendering" class="progress" role="progressbar" aria-label="Rendering"><span /></div>
      </Transition>

      <section class="content">
        <EmptyState v-if="showsEmptyState" />
        <Transition v-else name="swap" mode="out-in">
          <component :is="viewComponents[state.view]" :key="state.view" />
        </Transition>
      </section>
    </main>
  </div>
</template>

<style scoped>
.layout {
  display: flex;
  height: 100%;
}

.panel {
  position: relative;
  display: flex;
  flex-direction: column;
  flex: 1;
  min-width: 0;
  margin: 8px 8px 8px 0;
  border: 1px solid var(--panel-border);
  border-radius: 10px;
  background: var(--panel);
  box-shadow: 0 1px 4px rgba(0, 0, 0, 0.03);
  overflow: hidden;
}

.topbar {
  display: flex;
  align-items: center;
  gap: 6px;
  height: 46px;
  padding: 0 18px;
  border-bottom: 1px solid var(--panel-border);
  flex: none;
}

.crumb {
  color: var(--text-2);
}

.crumb.current {
  color: var(--text-1);
  font-weight: 500;
}

.crumb-separator {
  color: var(--text-3);
}

.crumb-meta {
  display: flex;
  gap: 10px;
  margin-left: auto;
  color: var(--text-3);
  font-size: 12px;
}

.meta-error {
  color: var(--bad);
  font-weight: 500;
}

.meta-warning {
  color: var(--warn);
}

.viewbar {
  display: flex;
  align-items: center;
  gap: 8px;
  padding: 8px 14px;
  border-bottom: 1px solid var(--panel-border);
  flex: none;
}

.draft-dot {
  width: 6px;
  height: 6px;
  border-radius: 50%;
  background: var(--warn);
}

.viewbar .spacer {
  flex: 1;
}

.notice {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 12px;
  margin: 8px 14px;
  padding: 8px 12px;
  border-radius: 8px;
  background: var(--band);
  border: 1px solid var(--panel-border);
}

.content {
  flex: 1;
  min-height: 0;
  overflow: hidden;
}

.progress {
  position: absolute;
  top: 0;
  left: 0;
  right: 0;
  height: 2px;
  overflow: hidden;
  z-index: 3;
}

.progress span {
  position: absolute;
  inset: 0 auto 0 0;
  width: 35%;
  background: var(--text-2);
  animation: progress-slide 1.1s ease-in-out infinite;
}

@keyframes progress-slide {
  from {
    transform: translateX(-100%);
  }
  to {
    transform: translateX(300%);
  }
}

.fade-enter-active,
.fade-leave-active {
  transition: opacity 200ms ease;
}

.fade-enter-from,
.fade-leave-to {
  opacity: 0;
}
</style>
