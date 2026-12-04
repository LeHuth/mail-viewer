import { computed, reactive } from "vue";
import { api } from "./api";
import { pickFolder } from "./pickFolder";
import { pickSavePath } from "./pickSavePath";
import type { DraftSummary, Fix, RenderOutput, Status, TemplateEntry } from "./types";

export type View = "preview" | "source" | "drafts" | "settings";
/** Frame width of the preview: a mail client pane, a phone, or the whole panel. */
export type FrameWidth = "desktop" | "mobile" | "fill";

export const state = reactive({
  status: null as Status | null,
  templates: [] as TemplateEntry[],
  drafts: [] as DraftSummary[],
  /** Render drafts instead of the real files they edit. */
  useDrafts: true,
  selected: null as string | null,
  view: "preview" as View,
  frameWidth: "desktop" as FrameWidth,
  /** Overrides the language of the fixture and settings; null keeps theirs. */
  language: null as string | null,
  fixtureOpen: true,
  /** `loadedText` is the text as last loaded or saved; `saved` says whether a fixture file exists. */
  fixture: { text: "", loadedText: "", saved: false },
  result: null as RenderOutput | null,
  /** A failure before PHP produced output, such as an invalid fixture or a timeout. */
  renderError: null as string | null,
  rendering: false,
  exporting: false,
  notice: null as string | null,
});

export const fixtureEdited = computed(() => state.fixture.text !== state.fixture.loadedText);
/** An unsaved skeleton counts as a change too, so Save stays available. */
export const fixtureDirty = computed(() => fixtureEdited.value || !state.fixture.saved);
export const fixtureError = computed(() => jsonObjectError(state.fixture.text));

export function jsonObjectError(text: string): string | null {
  try {
    const value: unknown = JSON.parse(text);
    return value !== null && typeof value === "object" && !Array.isArray(value) ? null : "Must be a JSON object.";
  } catch (error) {
    return (error as Error).message;
  }
}

const SELECTED_KEY = "mail-viewer:template";

function rememberSelected(template: string) {
  try {
    localStorage.setItem(SELECTED_KEY, template);
  } catch {
    // Storage can be unavailable; the first template is selected instead next time.
  }
}

function rememberedSelected(): string | null {
  try {
    return localStorage.getItem(SELECTED_KEY);
  } catch {
    return null;
  }
}

export async function refreshStatus() {
  state.status = await api.status();
}

/** Reloads the list and keeps the selection, or picks the remembered or first template. */
export async function refreshTemplates() {
  state.templates = await api.listTemplates();
  if (state.templates.some((entry) => entry.path === state.selected)) return;
  const remembered = rememberedSelected();
  const next = state.templates.find((entry) => entry.path === remembered) ?? state.templates[0];
  state.selected = null;
  state.result = null;
  if (next) await selectTemplate(next.path);
}

export async function selectTemplate(template: string) {
  if (state.selected === template) return;
  state.selected = template;
  rememberSelected(template);
  state.result = null;
  state.renderError = null;
  lastFingerprint = null;
  await loadFixture();
  await render();
}

export async function loadFixture() {
  if (!state.selected) return;
  const fixture = await api.getFixture(state.selected);
  state.fixture = { text: fixture.text, loadedText: fixture.text, saved: fixture.saved };
}

let latestRender = 0;

export async function render() {
  const template = state.selected;
  // The editor shows the JSON error; the last good preview stays.
  if (!template || fixtureError.value) return;
  const request = ++latestRender;
  state.rendering = true;
  try {
    const result = await api.render(template, state.language, state.fixture.text, state.useDrafts);
    if (request === latestRender) {
      state.result = result;
      state.renderError = null;
    }
  } catch (error) {
    if (request === latestRender) state.renderError = errorMessage(error);
  } finally {
    if (request === latestRender) state.rendering = false;
  }
}

/** Browser window width of the JPG export per frame width; the mail itself is at most 650 px wide. */
const exportWidths: Record<FrameWidth, number> = { desktop: 800, mobile: 375, fill: 800 };

/** Saves the preview as a JPG, rendered by a headless browser with the editor's fixture. */
export async function exportJpg() {
  const template = state.selected;
  if (!template || fixtureError.value || state.exporting) return;
  const name = template.replace(/\.php$/, "").split("/").pop() ?? "mail";
  const path = await pickSavePath(`${name}${state.language ? `-${state.language}` : ""}.jpg`);
  if (!path) return;
  state.exporting = true;
  try {
    const width = exportWidths[state.frameWidth];
    const image = await api.exportJpg(template, state.language, state.fixture.text, state.useDrafts, width, path);
    const cut = image.truncated ? " The mail is longer than the export window, so its end is cut off." : "";
    state.notice = `Saved ${image.path} (${image.width} × ${image.height} px).${cut}`;
  } catch (error) {
    state.notice = errorMessage(error);
  } finally {
    state.exporting = false;
  }
}

export function revertFixture() {
  state.fixture.text = state.fixture.loadedText;
}

export async function saveFixture() {
  const template = state.selected;
  if (!template || fixtureError.value) return;
  const text = state.fixture.text;
  try {
    await api.saveFixture(template, text);
    state.fixture.loadedText = text;
    state.fixture.saved = true;
    const entry = state.templates.find((candidate) => candidate.path === template);
    if (entry) entry.hasFixture = true;
  } catch (error) {
    state.notice = errorMessage(error);
  }
}

/** Adds a missing value: to the fixture editor (unsaved, like any edit) or to settings.json. */
export async function applyFix(fix: Fix) {
  if (fix.target === "fixture") {
    if (fixtureError.value) {
      state.notice = "Fix the fixture JSON before adding values to it.";
      return;
    }
    const fixture = JSON.parse(state.fixture.text) as Record<string, unknown>;
    setAtPath(fixture, fix.path, fix.value);
    state.fixture.text = `${JSON.stringify(fixture, null, 2)}\n`;
    return;
  }
  try {
    await api.setSetting(fix.path.map(String), fix.value);
    await reloadEverything();
  } catch (error) {
    state.notice = errorMessage(error);
  }
}

type JsonContainer = Record<string | number, unknown>;

function setAtPath(root: JsonContainer, path: (string | number)[], value: unknown) {
  let container = root;
  path.slice(0, -1).forEach((key) => {
    const child = container[key];
    if (child === null || typeof child !== "object") container[key] = {};
    container = container[key] as JsonContainer;
  });
  container[path[path.length - 1]] = value;
}

/** "items[0].title" for ["variables", "items", 0, "title"]. */
export function fixLabel(fix: Fix): string {
  const segments = fix.target === "fixture" && fix.path[0] === "variables" ? fix.path.slice(1) : fix.path;
  return segments.reduce<string>((label, segment) => {
    if (typeof segment === "number") return `${label}[${segment}]`;
    return label ? `${label}.${segment}` : segment;
  }, "");
}

export async function chooseTemplatesDir() {
  const path = await pickFolder();
  if (!path) return;
  try {
    await api.setTemplatesDir(path);
    await reloadEverything();
  } catch (error) {
    state.notice = errorMessage(error);
  }
}

/** After the settings or the templates folder changed. */
export async function reloadEverything() {
  await refreshStatus();
  await refreshTemplates();
  await refreshDrafts();
  await render();
}

export async function refreshDrafts() {
  state.drafts = await api.listDrafts();
}

/** Writes the draft to the real file. `force` overwrites a real file that changed meanwhile. */
export async function applyDraft(path: string, force: boolean): Promise<boolean> {
  try {
    const { backup } = await api.applyDraft(path, force);
    state.notice = `Applied. The previous version is saved as ${backup}.`;
    await reloadEverything();
    return true;
  } catch (error) {
    state.notice = errorMessage(error);
    return false;
  }
}

export async function discardDraft(path: string) {
  try {
    await api.discardDraft(path);
    await reloadEverything();
  } catch (error) {
    state.notice = errorMessage(error);
  }
}

const WATCH_INTERVAL_MS = 1000;
let lastFingerprint: string | null = null;
let checking = false;

/** Re-renders when a template, the fixture, the layout, or the settings change on disk. */
export function watchFiles() {
  window.setInterval(async () => {
    if (checking || document.hidden) return;
    checking = true;
    try {
      const fingerprint = await api.fingerprint(state.selected, state.language);
      if (lastFingerprint !== null && fingerprint !== lastFingerprint) await reloadFromDisk();
      lastFingerprint = fingerprint;
    } catch {
      // Invalid settings fail here every second; the status line already reports them.
    } finally {
      checking = false;
    }
  }, WATCH_INTERVAL_MS);
}

async function reloadFromDisk() {
  await refreshStatus();
  await refreshTemplates();
  await refreshDrafts();
  // Edits in the editor win over the file on disk.
  if (!fixtureEdited.value) await loadFixture();
  await render();
}

export function errorMessage(error: unknown): string {
  return error instanceof Error ? error.message : String(error);
}
