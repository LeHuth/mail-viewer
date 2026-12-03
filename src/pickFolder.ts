import { open } from "@tauri-apps/plugin-dialog";
import { isTauri } from "./api";

/** Native folder picker in Tauri; in a browser the dev server can only read a path typed in. */
export async function pickFolder(): Promise<string | null> {
  if (!isTauri) {
    const typed = window.prompt("Path to the templates folder, as seen by the dev server:");
    return typed?.trim() || null;
  }
  const picked = await open({ directory: true, multiple: false });
  return typeof picked === "string" ? picked : null;
}
