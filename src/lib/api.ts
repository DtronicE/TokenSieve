import { invoke } from "@tauri-apps/api/core";
import type * as T from "../types";

export const inTauri = (): boolean => typeof window !== "undefined" && "__TAURI_INTERNALS__" in window;

/** All heavy lifting happens in the Rust engine; the UI never re-implements it. */
export async function call<R>(cmd: string, args?: Record<string, unknown>): Promise<R> {
  if (!inTauri()) {
    throw new Error("This action runs in the TokenSieve desktop app (Rust engine). Start it with `npm run tauri dev`.");
  }
  try {
    return await invoke<R>(cmd, args);
  } catch (e) {
    throw new Error(typeof e === "string" ? e : e instanceof Error ? e.message : JSON.stringify(e));
  }
}

export const api = {
  models: () => call<T.ModelInfo[]>("list_models"),
  count: (text: string, modelId: string) => call<T.TokenEstimate>("count_tokens", { text, modelId }),
  optimize: (request: T.OptimizationRequest) => call<T.OptimizationResult>("optimize_text", { request }),
  readTextFile: (path: string) => call<T.FileText>("read_text_file", { path }),
  writeTextFile: (path: string, content: string) => call<void>("write_text_file", { path, content }),

  loadDocument: (path: string) => call<T.DocSummary>("load_document", { path }),
  docPage: (id: string, page: number) => call<string>("doc_page", { id, page }),
  docSearch: (id: string, query: string) => call<T.SearchHit[]>("doc_search", { id, query }),
  docExtract: (id: string, options: T.ExtractOptions) => call<T.Extraction>("doc_extract", { id, options }),
  docFullText: (id: string) => call<string>("doc_full_text", { id }),
  cancelJob: () => call<void>("cancel_job"),

  loadImage: (path: string) => call<T.LoadedImage>("load_image", { path }),
  transformImage: (id: string, options: T.TransformOptions) => call<T.TransformedImage>("transform_image", { id, options }),
  saveImage: (id: string, path: string) => call<void>("save_image", { id, path }),

  historyList: () => call<T.HistoryEntry[]>("history_list"),
  historyAdd: (entry: Omit<T.HistoryEntry, "id" | "timestamp">, original: string, optimized: string) =>
    call<T.HistoryEntry | null>("history_add", { entry, original, optimized }),
  historyDelete: (id: string) => call<void>("history_delete", { id }),
  historyClear: () => call<void>("history_clear"),

  getSettings: () => call<T.Settings>("get_settings"),
  saveSettings: (settings: T.Settings) => call<void>("save_settings", { settings }),
  appInfo: () => call<T.AppInfo>("app_info"),
  runBenchmarks: (modelId: string) => call<T.BenchRow[]>("run_benchmarks", { modelId }),
};

export const DEFAULT_SETTINGS: T.Settings = {
  theme: "dark", default_mode: "balanced", default_model: "openai-o200k", auto_copy: false,
  history_enabled: true, history_store_content: false, max_file_mb: 50, pdf_strip_boilerplate: true,
  context_before: 1, context_after: 1, image_quality: 85, image_format: "same_as_input",
};
