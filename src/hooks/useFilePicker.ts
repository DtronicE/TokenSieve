import { open, save } from "@tauri-apps/plugin-dialog";
import { inTauri } from "../lib/api";

function need() {
  if (!inTauri()) throw new Error("File dialogs are available in the TokenSieve desktop app.");
}

export async function pickFile(filters: { name: string; extensions: string[] }[]): Promise<string | null> {
  need();
  const r = await open({ multiple: false, directory: false, filters });
  return typeof r === "string" ? r : null;
}

export async function pickSavePath(defaultPath: string, filters: { name: string; extensions: string[] }[]): Promise<string | null> {
  need();
  return (await save({ defaultPath, filters })) ?? null;
}
