import { invoke } from "@tauri-apps/api/core";
import type { DraftDetail, DraftSummary, ExportedImage, FixtureText, RenderOutput, Status, TemplateEntry } from "./types";

export const isTauri = "__TAURI_INTERNALS__" in window;

/** Every command runs in Rust (mail-core `Session::handle`), via Tauri IPC or the dev server. */
async function call<T>(command: string, args: object = {}): Promise<T> {
  if (isTauri) {
    return invoke<T>("call", { command, args });
  }
  const response = await fetch(`/api/${command}`, {
    method: "POST",
    headers: { "Content-Type": "application/json" },
    body: JSON.stringify(args),
  });
  const body = await response.json();
  if (!response.ok) {
    throw new Error(body.error ?? `${command} failed with ${response.status}`);
  }
  return body as T;
}

export const api = {
  status: () => call<Status>("status"),
  listTemplates: () => call<TemplateEntry[]>("listTemplates"),
  setTemplatesDir: (path: string) => call<null>("setTemplatesDir", { path }),
  getFixture: (template: string) => call<FixtureText>("getFixture", { template }),
  saveFixture: (template: string, text: string) => call<null>("saveFixture", { template, text }),
  render: (template: string, language: string | null, fixture: string, useDrafts: boolean) =>
    call<RenderOutput>("render", { template, language, fixture, useDrafts }),
  exportJpg: (template: string, language: string | null, fixture: string, useDrafts: boolean, width: number, path: string) =>
    call<ExportedImage>("exportJpg", { template, language, fixture, useDrafts, width, path }),
  getSettings: () => call<{ text: string }>("getSettings"),
  saveSettings: (text: string) => call<null>("saveSettings", { text }),
  setSetting: (path: string[], value: unknown) => call<null>("setSetting", { path, value }),
  listDrafts: () => call<DraftSummary[]>("listDrafts"),
  getDraft: (path: string) => call<DraftDetail>("getDraft", { path }),
  applyDraft: (path: string, force: boolean) => call<{ backup: string }>("applyDraft", { path, force }),
  discardDraft: (path: string) => call<null>("discardDraft", { path }),
  fingerprint: (template: string | null, language: string | null) => call<string>("fingerprint", { template, language }),
};
