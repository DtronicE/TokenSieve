import { useCallback, useEffect, useMemo, useState } from "react";
import { listen } from "@tauri-apps/api/event";
import { Copy, FileSearch, FileText, FileUp, Search, Send, XCircle } from "lucide-react";
import type { DocSummary, Extraction, Relevance, ScoredPassage, SearchHit } from "../../types";
import { Badge, Button, EmptyState, ErrorBanner, PageHeader, Tabs, Toast } from "../../components/ui";
import { Warnings } from "../../components/AnalysisPanel";
import { api, inTauri } from "../../lib/api";
import { copyToClipboard, fmtBytes, fmtInt } from "../../lib/format";
import { parsePageRanges } from "../../lib/pages";
import { useSettings } from "../../hooks/useSettings";
import { useToast } from "../../hooks/useToast";
import { pickFile } from "../../hooks/useFilePicker";
import type { Incoming } from "../../app/App";

const REL_TONE: Record<Relevance, "ok" | "accent" | "muted" | "warn"> = { high: "ok", medium: "accent", low: "warn", none: "muted" };

export function DocumentsPage({ incoming, onOpenInOptimizer }: { incoming: Incoming | null; onOpenInOptimizer: (name: string, text: string) => void }) {
  const { settings } = useSettings();
  const [doc, setDoc] = useState<DocSummary | null>(null);
  const [loading, setLoading] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const [page, setPage] = useState(1);
  const [pageText, setPageText] = useState("");
  const [rangeText, setRangeText] = useState("");
  const [searchQ, setSearchQ] = useState("");
  const [hits, setHits] = useState<SearchHit[] | null>(null);
  const [question, setQuestion] = useState("");
  const [includeLow, setIncludeLow] = useState(false);
  const [budget, setBudget] = useState("");
  const [extraction, setExtraction] = useState<Extraction | null>(null);
  const [extracting, setExtracting] = useState(false);
  const [progress, setProgress] = useState(0);
  const [tab, setTab] = useState<"context" | "included" | "omitted">("context");
  const [showRemoved, setShowRemoved] = useState(false);
  const toast = useToast();

  useEffect(() => {
    if (!inTauri()) return;
    let un: (() => void) | undefined;
    listen<number>("job-progress", (e) => setProgress(e.payload)).then((f) => (un = f)).catch(() => undefined);
    return () => un?.();
  }, []);

  const load = useCallback(async (path: string) => {
    setLoading(true); setError(null); setExtraction(null); setHits(null);
    try {
      const d = await api.loadDocument(path);
      setDoc(d); setPage(1); setRangeText("");
    } catch (e) { setDoc(null); setError((e as Error).message); } finally { setLoading(false); }
  }, []);

  useEffect(() => { if (incoming?.kind === "document" && incoming.path) void load(incoming.path); }, [incoming?.nonce]); // eslint-disable-line react-hooks/exhaustive-deps

  useEffect(() => {
    if (!doc) return;
    api.docPage(doc.id, page).then(setPageText).catch((e) => setError((e as Error).message));
  }, [doc, page]);

  const pick = async () => {
    try {
      const p = await pickFile([{ name: "Documents", extensions: ["pdf", "txt", "md", "markdown", "json", "csv"] }]);
      if (p) await load(p);
    } catch (e) { setError((e as Error).message); }
  };

  const filter = useMemo(() => (doc && rangeText.trim() ? parsePageRanges(rangeText, doc.page_count) : null), [doc, rangeText]);
  const rangeInvalid = !!doc && rangeText.trim() !== "" && filter === null;

  const doSearch = async () => {
    if (!doc || !searchQ.trim()) return;
    try { setHits(await api.docSearch(doc.id, searchQ)); } catch (e) { setError((e as Error).message); }
  };

  const extract = async () => {
    if (!doc) return;
    if (!question.trim()) { setError("Enter a question or objective first."); return; }
    if (rangeInvalid) { setError(`Page selection is not valid. Use something like 1-5, 9 (this document has ${doc.page_count} pages).`); return; }
    setExtracting(true); setError(null); setProgress(0);
    try {
      const b = Number(budget);
      const ex = await api.docExtract(doc.id, { question, page_filter: filter, context_before: settings.context_before, context_after: settings.context_after, include_low: includeLow, token_budget: budget.trim() && b > 0 ? b : null, model_id: settings.default_model });
      setExtraction(ex); setTab("context");
    } catch (e) { setError((e as Error).message); } finally { setExtracting(false); }
  };

  const cancel = () => { void api.cancelJob().catch(() => undefined); };

  const included = extraction?.passages.filter((p) => p.included) ?? [];
  const omitted = extraction?.passages.filter((p) => !p.included) ?? [];

  return (
    <>
      <PageHeader
        title="Documents"
        subtitle="PDF, TXT, Markdown, JSON, CSV. Extract only what a question needs. Nothing leaves this computer."
        actions={<Button onClick={pick} icon={<FileUp size={14} />} busy={loading}>Open document…</Button>}
      />
      <div className="flex-1 min-h-0 flex">
        {!doc ? (
          <div className="flex-1 overflow-auto p-4 flex flex-col gap-3">
            <ErrorBanner message={error} onDismiss={() => setError(null)} />
            <EmptyState icon={<FileText size={30} />} title={loading ? "Reading document…" : "No document open"}>
              Drop a PDF anywhere in this window, or use “Open document…”. TokenSieve will extract the text locally, strip repeated headers/footers, and let you pull out only the passages relevant to a question.
            </EmptyState>
          </div>
        ) : (
          <>
            <div className="w-56 shrink-0 border-r border-line bg-panel flex flex-col min-h-0">
              <div className="p-3 border-b border-line">
                <div className="font-medium truncate" title={doc.name}>{doc.name}</div>
                <div className="text-xs text-muted mono">{doc.page_count} page(s) · {fmtBytes(doc.bytes)} · {fmtInt(doc.total_chars)} chars</div>
                <label className="block mt-2 text-xs text-muted">Pages to consider
                  <input aria-label="Page selection" value={rangeText} onChange={(e) => setRangeText(e.target.value)} placeholder="all  (e.g. 1-10, 14)" className={`mt-1 h-8 px-2 w-full text-[13px] ${rangeInvalid ? "border-danger" : ""}`} />
                </label>
                {filter && <div className="text-[11px] text-muted mt-1">{filter.length} page(s) selected</div>}
              </div>
              <ul className="flex-1 overflow-auto p-1" aria-label="Pages">
                {Array.from({ length: doc.page_count }, (_, i) => i + 1).map((n) => {
                  const state = extraction ? (extraction.included_pages.includes(n) ? "in" : extraction.omitted_pages.includes(n) ? "out" : "na") : "na";
                  return (
                    <li key={n}>
                      <button onClick={() => setPage(n)} aria-current={page === n} className={`w-full flex items-center justify-between px-2 h-7 rounded text-[13px] ${page === n ? "bg-panel2" : "hover:bg-panel2/60"} ${filter && !filter.includes(n) ? "opacity-40" : ""}`}>
                        <span>Page {n}</span>
                        {state === "in" && <Badge tone="ok">used</Badge>}
                        {state === "out" && <Badge>omitted</Badge>}
                      </button>
                    </li>
                  );
                })}
              </ul>
            </div>

            <div className="flex-1 min-w-0 flex flex-col overflow-auto p-4 gap-3">
              <ErrorBanner message={error} onDismiss={() => setError(null)} />
              {doc.warnings.length > 0 && <ul className="text-xs text-warn list-disc pl-4">{doc.warnings.map((w, i) => <li key={i}>{w}</li>)}</ul>}
              {doc.removed_boilerplate.length > 0 && (
                <div className="text-xs text-muted">
                  Removed repeated headers/footers/page numbers ({doc.removed_boilerplate.length} pattern(s)).{" "}
                  <button className="underline" onClick={() => setShowRemoved(!showRemoved)}>{showRemoved ? "hide" : "inspect"}</button>
                  {showRemoved && <ul className="mt-1 mono">{doc.removed_boilerplate.map((r, i) => <li key={i}>{r.reason}: “{r.text}”</li>)}</ul>}
                </div>
              )}

              <section className="border border-line rounded-md bg-panel p-3 flex flex-col gap-2">
                <label className="text-xs text-muted flex flex-col gap-1">Question or objective
                  <textarea aria-label="Question or objective" value={question} onChange={(e) => setQuestion(e.target.value)} rows={2} placeholder="e.g. Find the requirements concerning electrical grounding" className="p-2 text-[13px] resize-y" />
                </label>
                <div className="flex flex-wrap items-center gap-3 text-xs text-muted">
                  <label className="flex items-center gap-1.5"><input type="checkbox" checked={includeLow} onChange={(e) => setIncludeLow(e.target.checked)} /> include weak matches</label>
                  <label className="flex items-center gap-1.5">token budget <input aria-label="Token budget" value={budget} onChange={(e) => setBudget(e.target.value.replace(/\D/g, ""))} placeholder="none" className="h-7 w-20 px-2 mono" /></label>
                  <span className="flex-1" />
                  {extracting && <><progress value={progress} max={1} className="h-2 w-28" aria-label="Extraction progress" /><Button variant="danger" onClick={cancel} icon={<XCircle size={14} />}>Cancel</Button></>}
                  <Button variant="primary" onClick={extract} busy={extracting} icon={<FileSearch size={14} />}>Extract relevant context</Button>
                </div>
                <p className="text-[11px] text-muted">Ranking method: <b>lexical BM25</b> (keyword statistics). It does not understand meaning and can miss passages that use different words. The result is not guaranteed to contain every answer.</p>
              </section>

              {extraction && (
                <section className="flex flex-col gap-2" aria-label="Extraction result">
                  <div className="flex flex-wrap items-center gap-2">
                    <Badge tone={extraction.tokens_context < extraction.tokens_considered ? "ok" : "warn"}>{fmtInt(extraction.tokens_context)} tokens in context</Badge>
                    <Badge>{fmtInt(extraction.tokens_considered)} tokens in scope</Badge>
                    <Badge>{included.length} passage(s) included</Badge>
                    <Badge title={extraction.method}>method: lexical BM25</Badge>
                    <span className="flex-1" />
                    <Button onClick={async () => { await copyToClipboard(extraction.context_text); toast.show("Context copied"); }} icon={<Copy size={14} />}>Copy context</Button>
                    <Button onClick={() => onOpenInOptimizer(`${doc.name} (context)`, extraction.context_text)} icon={<Send size={14} />}>Send to Optimizer</Button>
                  </div>
                  <Warnings warnings={extraction.warnings.map((m) => ({ severity: "warning" as const, message: m }))} />
                  <div className="text-xs text-muted">Omitted pages (no selected passage): <span className="mono text-fg">{extraction.omitted_ranges || "none"}</span> — inspect them in the “Omitted material” tab.</div>
                  <Tabs value={tab} onChange={setTab} tabs={[{ id: "context", label: "Context document" }, { id: "included", label: `Included (${included.length})` }, { id: "omitted", label: `Omitted material (${omitted.length})` }]} />
                  <div className="border border-line rounded-md bg-panel max-h-[46vh] overflow-auto">
                    {tab === "context" && <pre aria-label="Context document" className="mono text-[12.5px] leading-relaxed whitespace-pre-wrap break-words p-3">{extraction.context_text}</pre>}
                    {tab === "included" && <PassageList items={included} />}
                    {tab === "omitted" && <PassageList items={omitted.slice(0, 400)} more={Math.max(0, omitted.length - 400)} />}
                  </div>
                </section>
              )}

              <section className="flex flex-col gap-2">
                <div className="flex items-end gap-2">
                  <label className="text-xs text-muted flex flex-col gap-1 flex-1">Search in document
                    <input aria-label="Search in document" value={searchQ} onChange={(e) => setSearchQ(e.target.value)} onKeyDown={(e) => e.key === "Enter" && void doSearch()} placeholder="exact text, case-insensitive" className="h-8 px-2 text-[13px]" />
                  </label>
                  <Button onClick={doSearch} icon={<Search size={14} />}>Search</Button>
                </div>
                {hits && (
                  <ul className="border border-line rounded-md bg-panel divide-y divide-line max-h-48 overflow-auto" aria-label="Search results">
                    {hits.length === 0 && <li className="p-2 text-xs text-muted">No matches.</li>}
                    {hits.map((h, i) => <li key={i}><button className="w-full text-left p-2 hover:bg-panel2 text-[12.5px]" onClick={() => setPage(h.page)}><Badge>p.{h.page}</Badge> <span className="mono">{h.snippet}</span></button></li>)}
                  </ul>
                )}
              </section>

              <section className="flex flex-col gap-1">
                <div className="text-xs text-muted flex items-center gap-2">Page {page} of {doc.page_count} {filter && !filter.includes(page) && <Badge tone="warn">outside selected pages</Badge>}</div>
                <pre aria-label="Page text" className="mono text-[12.5px] leading-relaxed whitespace-pre-wrap break-words p-3 border border-line rounded-md bg-panel max-h-[40vh] overflow-auto">{pageText || "(no text on this page)"}</pre>
              </section>
            </div>
          </>
        )}
      </div>
      <Toast message={toast.message} />
    </>
  );
}

function PassageList({ items, more = 0 }: { items: ScoredPassage[]; more?: number }) {
  if (items.length === 0) return <div className="p-3 text-xs text-muted">Nothing here.</div>;
  return (
    <ul className="divide-y divide-line">
      {items.map((p) => (
        <li key={p.passage.id} className="p-3 text-[12.5px]">
          <div className="flex flex-wrap items-center gap-1.5 mb-1">
            <Badge>page {p.passage.page}</Badge>
            <Badge tone={p.context_only ? "muted" : REL_TONE[p.relevance]}>{p.context_only ? "context" : p.relevance}</Badge>
            <span className="mono text-[11px] text-muted">score {p.score.toFixed(2)}</span>
            {p.matched_terms.length > 0 && <span className="text-[11px] text-muted">matched: <span className="mono">{p.matched_terms.join(", ")}</span></span>}
            {p.passage.heading && <span className="text-[11px] text-muted truncate">§ {p.passage.heading}</span>}
          </div>
          <div className="mono whitespace-pre-wrap break-words text-fg/90">{p.passage.text}</div>
        </li>
      ))}
      {more > 0 && <li className="p-3 text-xs text-muted">…and {more} more.</li>}
    </ul>
  );
}
