// Mirrors the serialized Rust types in crates/mail-core.

export interface Status {
  workspaceDir: string;
  settingsError: string | null;
  templatesDir: string | null;
  templatesDirError: string | null;
  language: string;
  languages: string[];
  phpVersion: string | null;
  phpError: string | null;
  /** Where Claude Code connects; null when the host serves no MCP endpoint. */
  mcpUrl: string | null;
  mcpToken: string | null;
}

export interface TemplateEntry {
  path: string;
  hasFixture: boolean;
  hasDraft: boolean;
}

/** A draft that Claude Code wrote through the MCP server, waiting for Apply or Discard. */
export interface DraftSummary {
  path: string;
  /** Null when the file is no longer a template or the layout of the workspace. */
  kind: "template" | "layout" | null;
  /** The real file changed since the draft started. */
  conflict: boolean;
}

export interface DraftDetail {
  path: string;
  /** The real file's text when the draft started. */
  base: string;
  text: string;
  /** The real file now; null when it can't be read. */
  current: string | null;
  conflict: boolean;
}

export interface FixtureText {
  text: string;
  /** False when the text is a skeleton built from the template's annotations. */
  saved: boolean;
}

/** A JPG written by the export. Width and height are in pixels, twice the CSS size. */
export interface ExportedImage {
  path: string;
  width: number;
  height: number;
  /** The mail is taller than the browser window and was cut off. */
  truncated: boolean;
}

/** "stub" marks a value the fixture or settings don't provide. */
export type IssueLevel = "error" | "warning" | "notice" | "deprecated" | "stub";

export interface Issue {
  level: IssueLevel;
  message: string;
  file: string | null;
  line: number | null;
  count: number;
  fix: Fix | null;
}

/** The value that would resolve an issue: where it goes, its JSON path there, and a default value. */
export interface Fix {
  target: "fixture" | "settings";
  path: (string | number)[];
  value: unknown;
}

export interface RenderOutput {
  html: string;
  warnings: Issue[];
  error: Issue | null;
  durationMs: number;
  /** The real files whose drafts this render included. */
  usedDrafts: string[];
}
