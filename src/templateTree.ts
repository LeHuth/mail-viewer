import type { TemplateEntry } from "./types";

export interface TemplateFile extends TemplateEntry {
  name: string;
}

export interface TemplateFolder {
  /** One folder name, or several joined with "/" when folders only hold one folder each. */
  name: string;
  /** From the templates folder, with "/" separators; identifies the folder across renders. */
  path: string;
  folders: TemplateFolder[];
  files: TemplateFile[];
}

/** Builds the folder tree of the template paths; the root stands for the templates folder. */
export function buildTemplateTree(entries: TemplateEntry[]): TemplateFolder {
  const root: TemplateFolder = { name: "", path: "", folders: [], files: [] };
  for (const entry of entries) {
    const segments = entry.path.split("/");
    const name = segments.pop() ?? entry.path;
    let folder = root;
    for (const segment of segments) {
      const path = folder.path ? `${folder.path}/${segment}` : segment;
      let child = folder.folders.find((candidate) => candidate.path === path);
      if (!child) {
        child = { name: segment, path, folders: [], files: [] };
        folder.folders.push(child);
      }
      folder = child;
    }
    folder.files.push({ ...entry, name });
  }
  root.folders = root.folders.map(compactFolder);
  return root;
}

/** Joins chains like protected → views into one "protected/views" row, as code editors do. */
function compactFolder(folder: TemplateFolder): TemplateFolder {
  let compacted = folder;
  while (compacted.files.length === 0 && compacted.folders.length === 1) {
    const [only] = compacted.folders;
    compacted = { ...only, name: `${compacted.name}/${only.name}` };
  }
  return { ...compacted, folders: compacted.folders.map(compactFolder) };
}

/** Every folder path above a template, so the tree can open the way to it. */
export function ancestorFolders(templatePath: string): string[] {
  const segments = templatePath.split("/").slice(0, -1);
  return segments.map((_, index) => segments.slice(0, index + 1).join("/"));
}
