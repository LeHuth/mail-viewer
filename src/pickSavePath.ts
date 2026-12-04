import { save } from "@tauri-apps/plugin-dialog";
import { isTauri } from "./api";

/** Native save dialog for a JPG in Tauri; in a browser the dev server writes to a path typed in. */
export async function pickSavePath(defaultName: string): Promise<string | null> {
  if (!isTauri) {
    const typed = window.prompt("Path of the JPG, as seen by the dev server:", defaultName);
    return typed?.trim() || null;
  }
  const picked = await save({ defaultPath: defaultName, filters: [{ name: "JPEG image", extensions: ["jpg", "jpeg"] }] });
  return picked ?? null;
}
