import { useCallback, useEffect, useState } from "react";
import { getCurrentWebview } from "@tauri-apps/api/webview";
import { Sidebar, type PageId } from "../components/Sidebar";
import { OptimizerPage } from "../features/optimizer/OptimizerPage";
import { DocumentsPage } from "../features/documents/DocumentsPage";
import { ImagesPage } from "../features/images/ImagesPage";
import { HistoryPage } from "../features/history/HistoryPage";
import { BenchmarksPage } from "../features/benchmarks/BenchmarksPage";
import { SettingsPage } from "../features/settings/SettingsPage";
import { SettingsProvider } from "../hooks/useSettings";
import { inTauri } from "../lib/api";
import { DOC_EXTS, extOf, IMAGE_EXTS } from "../lib/format";

export interface Incoming {
  kind: "text" | "document" | "image" | "result";
  path?: string;
  name?: string;
  text?: string;
  nonce: number;
}

export function App() {
  return (
    <SettingsProvider>
      <Shell />
    </SettingsProvider>
  );
}

function Shell() {
  const [page, setPage] = useState<PageId>("optimizer");
  const [incoming, setIncoming] = useState<Incoming | null>(null);

  const route = useCallback((path: string) => {
    const ext = extOf(path);
    const nonce = Date.now();
    if (DOC_EXTS.includes(ext)) {
      setIncoming({ kind: "document", path, nonce });
      setPage("documents");
    } else if (IMAGE_EXTS.includes(ext)) {
      setIncoming({ kind: "image", path, nonce });
      setPage("images");
    } else {
      setIncoming({ kind: "text", path, nonce });
      setPage("optimizer");
    }
  }, []);

  // Native drag & drop (Tauri delivers real file paths; nothing is uploaded anywhere).
  useEffect(() => {
    if (!inTauri()) return;
    let un: (() => void) | undefined;
    getCurrentWebview()
      .onDragDropEvent((e) => {
        if (e.payload.type === "drop" && e.payload.paths.length > 0) route(e.payload.paths[0]);
      })
      .then((f) => (un = f))
      .catch((err) => console.error("drag-drop listener failed", err));
    return () => un?.();
  }, [route]);

  const openResult = (name: string, text: string) => {
    setIncoming({ kind: "result", name, text, nonce: Date.now() });
    setPage("optimizer");
  };

  return (
    <div className="h-full flex">
      <Sidebar page={page} onNavigate={setPage} />
      <main className="flex-1 min-w-0 flex flex-col">
        {/* Pages stay mounted so work in progress is never lost when switching tabs. */}
        <div className={page === "optimizer" ? "contents" : "hidden"}><OptimizerPage incoming={incoming} onRoute={route} /></div>
        <div className={page === "documents" ? "contents" : "hidden"}><DocumentsPage incoming={incoming} onOpenInOptimizer={openResult} /></div>
        <div className={page === "images" ? "contents" : "hidden"}><ImagesPage incoming={incoming} /></div>
        {page === "history" && <HistoryPage onOpen={openResult} />}
        {page === "benchmarks" && <BenchmarksPage />}
        {page === "settings" && <SettingsPage />}
      </main>
    </div>
  );
}
