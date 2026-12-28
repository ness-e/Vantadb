// Native file pickers (Batch B2): inside Tauri use the dialog plugin +
// the fs plugin; in a plain browser fall back to a blob download for save
// and reject for open (no File System Access usage yet).
//
// FS SCOPE DECISION: no static `fs:scope` entries are configured in
// `capabilities/default.json`. The dialog plugin grants runtime scope for
// each user-picked path automatically (`scope.allow_file(&path)` in the
// dialog plugin's `commands.rs`, verified against tauri-plugin-dialog 2.8.4
// sources), so the picked file is readable/writable for the rest of the
// session without any broad pre-configured path access. The capability
// therefore enables ONLY the four commands this module invokes —
// `dialog:allow-open`, `dialog:allow-save`, `fs:allow-read-text-file`,
// `fs:allow-write-text-file`. A static `**` scope would defeat the capability
// sandbox for zero benefit, since dialog-picked paths are the only ones ever
// touched here.

function inTauri(): boolean {
  return typeof window !== "undefined" && "__TAURI_INTERNALS__" in window;
}

export interface SaveResult {
  saved: boolean;
  path?: string;
}

export interface OpenResult {
  cancelled: boolean;
  contents?: string;
  path?: string;
}

/** Prompt for a destination and write `contents` as UTF-8 text. */
export async function saveTextFile(
  suggestedName: string,
  contents: string,
): Promise<SaveResult> {
  if (!inTauri()) {
    const blob = new Blob([contents], { type: "text/plain;charset=utf-8" });
    const url = URL.createObjectURL(blob);
    const a = document.createElement("a");
    a.href = url;
    a.download = suggestedName;
    document.body.appendChild(a);
    a.click();
    a.remove();
    URL.revokeObjectURL(url);
    return { saved: true };
  }
  const { save } = await import("@tauri-apps/plugin-dialog");
  const { writeTextFile } = await import("@tauri-apps/plugin-fs");
  const path = await save({ defaultPath: suggestedName });
  if (path === null) return { saved: false };
  await writeTextFile(path, contents);
  return { saved: true, path };
}

/** Prompt for a file and read it as UTF-8 text. */
export async function openTextFile(): Promise<OpenResult> {
  if (!inTauri()) {
    throw new Error(
      "[vanta] openTextFile: native file picker unavailable in the web build (no File System Access usage yet)",
    );
  }
  const { open } = await import("@tauri-apps/plugin-dialog");
  const { readTextFile } = await import("@tauri-apps/plugin-fs");
  const picked = await open({ multiple: false, directory: false });
  if (picked === null) return { cancelled: true };
  const path = Array.isArray(picked) ? picked[0] : picked;
  if (path === undefined) return { cancelled: true };
  const contents = await readTextFile(path);
  return { cancelled: false, contents, path };
}
