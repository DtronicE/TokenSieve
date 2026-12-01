import { useCallback, useEffect, useMemo, useRef, useState } from "react";
import { ClipboardPaste, Copy, Download, FileUp, Redo2, Scissors, Trash2, Undo2, Wand2 } from "lucide-react";
import type { ContentType, Mode, OptimizationResult, TokenEstimate } from "../../types";
import { Badge, Button, EmptyState, ErrorBanner, PageHeader, Select, Tabs, Toast } from "../../components/ui";
import { AnalysisPanel } from "../../components/AnalysisPanel";
import { DiffView } from "../../components/DiffView";
import { AccuracyBadge, TokenStats } from "../../components/TokenStats";
import { api } from "../../lib/api";
import { baseName, copyToClipboard, fmtBytes, fmtInt } from "../../lib/format";
import { useSettings } from "../../hooks/useSettings";
import { useToast } from "../../hooks/useToast";
import { pickFile, pickSavePath } from "../../hooks/useFilePicker";
import type { Incoming } from "../../app/App";

const MODES: { value: Mode; label: string }[] = [
  { value: "safe", label: "Safe — low risk" },
  { value: "balanced", label: "Balanced" },
  { value: "aggressive", label: "Aggressive — may lose nuance" },
];
const MODE_HELP: Record<Mode, string> = {
  safe: "Whitespace, exact duplicates, repeated headers. Wording is untouched.",
  balanced: "Also shortens filler wording and merges near-duplicate sentences. Constraint sentences are kept.",
  aggressive: "Also removes hedges and emphasis, prunes irrelevant paragraphs, restructures prompts. Review the diff.",
};
const TYPE_LABEL: Record<ContentType, string> = { empty: "empty", prose: "prose", prompt: "prompt", markdown: "markdown", code: "source code", json: "JSON", csv: "CSV", log: "log", };

export function OptimizerPage({ incoming, onRoute }: { incoming: Incoming | null; onRoute: (path: string) => void }) {
  const { settings, models } = useSettings();
  const [text, setText] = useState("");
  const [source, setSource] = useState("Pasted text");
  const [mode, setMode] = useState<Mode>(settings.default_mode);
  const [modelId, setModelId] = useState(settings.default_model);
  const [objective, setObjective] = useState("");
  const [threshold, setThreshold] = useState(0.85);
  const [result, setResult] = useState<OptimizationResult | null>(null);
  const [view, setView] = useState<"output" | "compare" | "diff">("output");
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const [live, setLive] = useState<TokenEstimate | null>(null);
  const [undo, setUndo] = useState<{ text: string; source: string }[]>([]);
  const toast = useToast();
  const inputRef = useRef<HTMLTextAreaElement>(null);

  // defaults follow settings once they load
  useEffect(() => { setMode(settings.default_mode); setModelId(settings.default_model); }, [settings.default_mode, settings.default_model]);

  // live token count (computed by the Rust tokenizer, debounced)
  useEffect(() => {
    if (!text.trim()) { setLive(null); return; }
    const h = window.setTimeout(() => { api.count(text, modelId).then(setLive).catch(() => setLive(null)); }, 250);
    return () => window.clearTimeout(h);
  }, [text, modelId]);

  const load = useCallback(async (path: string) => {
    setError(null);
    try {
      const f = await api.readTextFile(path);
      setUndo((u) => (text ? [...u, { text, source }] : u));
      setText(f.text); setSource(f.name); setResult(null);
    } catch (e) { setError((e as Error).message); }
  }, [text, source]);

  useEffect(() => {
    if (!incoming) return;
    if (incoming.kind === "text" && incoming.path) void load(incoming.path);
    if (incoming.kind === "result" && incoming.text !== undefined) { setText(incoming.text); setSource(incoming.name ?? "History"); setResult(null); }
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [incoming?.nonce]);

  const optimize = useCallback(async () => {
    if (!text.trim()) { setError("Paste some text or open a file first."); return; }
    setBusy(true); setError(null);
    try {
      const res = await api.optimize({ text, mode, model_id: modelId, objective: objective.trim() || null, similarity_threshold: threshold });
      setResult(res); setView("output");
      const r = res.report;
      if (settings.history_enabled) {
        void api.historyAdd({ source, mode, model_id: modelId, content_type: r.content_type, original_tokens: r.original.tokens, optimized_tokens: r.optimized.tokens, reduction_percent: r.reduction_percent, accuracy: r.original.accuracy, constraints_total: r.preservation.constraints_total, constraints_preserved: r.preservation.constraints_verbatim + r.preservation.constraints_heuristic, warnings: r.warnings.filter((w) => w.severity !== "info").length }, text, res.optimized).catch(() => undefined);
      }
      if (settings.auto_copy) { await copyToClipboard(res.optimized); toast.show("Optimized text copied"); }
    } catch (e) { setError((e as Error).message); } finally { setBusy(false); }
  }, [text, mode, modelId, objective, threshold, source, settings.history_enabled, settings.auto_copy, toast]);

  const copy = useCallback(async () => {
    if (!result) return;
    try { await copyToClipboard(result.optimized); toast.show("Copied optimized text"); } catch (e) { setError((e as Error).message); }
  }, [result, toast]);

  const exportFile = async () => {
    if (!result) return;
    try {
      const ext = result.report.content_type === "json" ? "json" : result.report.content_type === "csv" ? "csv" : result.report.content_type === "markdown" ? "md" : "txt";
      const p = await pickSavePath(`${baseName(source).replace(/\.[^.]+$/, "") || "optimized"}.sieved.${ext}`, [{ name: "Text", extensions: [ext, "txt"] }]);
      if (p) { await api.writeTextFile(p, result.optimized); toast.show("Exported"); }
    } catch (e) { setError((e as Error).message); }
  };

  const paste = async () => {
    try {
      const t = await navigator.clipboard.readText();
      if (!t) { setError("The clipboard is empty."); return; }
      setUndo((u) => (text ? [...u, { text, source }] : u));
      setText(t); setSource("Pasted text"); setResult(null); setError(null);
    } catch { setError("Could not read the clipboard. Click in the text box and press Ctrl/Cmd+V instead."); }
  };

  const openFile = async () => {
    try {
      const p = await pickFile([{ name: "Text, JSON, CSV, Markdown, PDF", extensions: ["txt", "md", "markdown", "json", "csv", "tsv", "log", "pdf", "rs", "c", "h", "py", "js", "ts"] }]);
      if (p) onRoute(p);
    } catch (e) { setError((e as Error).message); }
  };

  const clear = () => { if (text) setUndo((u) => [...u, { text, source }]); setText(""); setResult(null); setError(null); setSource("Pasted text"); inputRef.current?.focus(); };
  const undoLast = () => { const last = undo[undo.length - 1]; if (!last) return; setUndo(undo.slice(0, -1)); setText(last.text); setSource(last.source); setResult(null); };
  const useOutput = () => { if (!result) return; setUndo((u) => [...u, { text, source }]); setText(result.optimized); setResult(null); };

  useEffect(() => {
    const h = (e: KeyboardEvent) => {
      const mod = e.ctrlKey || e.metaKey;
      if (mod && e.key === "Enter") { e.preventDefault(); void optimize(); }
      if (mod && e.shiftKey && e.key.toLowerCase() === "c" && result) { e.preventDefault(); void copy(); }
    };
    window.addEventListener("keydown", h);
    return () => window.removeEventListener("keydown", h);
  }, [optimize, copy, result]);

  const modelOptions = useMemo(() => (models.length ? models.map((m) => ({ value: m.id, label: `${m.name}${m.accuracy === "exact" ? "" : " (approx.)"}` })) : [{ value: modelId, label: modelId }]), [models, modelId]);
  const sourceBytes = useMemo(() => new Blob([text]).size, [text]);

  return (
    <>
      <PageHeader
        title="Optimizer"
        subtitle="Paste text or open a file. Everything is processed on this computer."
        actions={
          <>
            <Button onClick={paste} icon={<ClipboardPaste size={14} />}>Paste</Button>
            <Button onClick={openFile} icon={<FileUp size={14} />}>Open file…</Button>
            <Button variant="ghost" onClick={undoLast} disabled={undo.length === 0} icon={<Undo2 size={14} />} aria-label="Undo last input change">Undo</Button>
            <Button variant="ghost" onClick={clear} disabled={!text} icon={<Trash2 size={14} />}>Clear</Button>
          </>
        }
      />
      <div className="flex-1 min-h-0 flex">
        <div className="flex-1 min-w-0 flex flex-col p-4 gap-3 overflow-auto">
          <ErrorBanner message={error} onDismiss={() => setError(null)} />
          <div className="flex flex-wrap items-end gap-3">
            <label className="text-xs text-muted flex flex-col gap-1">Target model
              <Select label="Target model" value={modelId} onChange={setModelId} options={modelOptions} className="min-w-[240px]" />
            </label>
            <label className="text-xs text-muted flex flex-col gap-1">Strategy
              <Select label="Compression strategy" value={mode} onChange={setMode} options={MODES} />
            </label>
            <label className="text-xs text-muted flex flex-col gap-1 flex-1 min-w-[200px]">Task or question (optional, enables relevance pruning)
              <input value={objective} onChange={(e) => setObjective(e.target.value)} placeholder="e.g. find the authentication requirements" className="h-8 px-2 text-[13px]" />
            </label>
            <Button variant="primary" onClick={optimize} busy={busy} icon={<Wand2 size={14} />} title="Ctrl/Cmd + Enter">Optimize</Button>
          </div>
          <p className="text-xs text-muted -mt-1">{MODE_HELP[mode]}</p>
          <details className="text-xs text-muted">
            <summary className="cursor-pointer select-none">Advanced</summary>
            <label className="flex items-center gap-2 mt-2">Near-duplicate similarity threshold
              <input type="range" min={0.6} max={1} step={0.01} value={threshold} onChange={(e) => setThreshold(Number(e.target.value))} aria-label="Similarity threshold" />
              <span className="mono">{threshold.toFixed(2)}</span>
              <span>(Balanced/Aggressive; higher = only near-identical sentences are merged)</span>
            </label>
          </details>

          <div className="flex flex-col gap-1 min-h-[180px]">
            <div className="flex items-center justify-between text-xs text-muted">
              <span className="flex items-center gap-2">Input <Badge>{source}</Badge></span>
              <span className="mono flex items-center gap-2">
                {live ? <>{fmtInt(live.tokens)} tokens <AccuracyBadge accuracy={live.accuracy} method={live.method} /> · {fmtInt(live.chars)} chars · {fmtInt(live.words)} words · {fmtBytes(sourceBytes)}</> : "0 tokens"}
              </span>
            </div>
            <textarea
              ref={inputRef}
              aria-label="Input text"
              value={text}
              onChange={(e) => { setText(e.target.value); setSource("Pasted text"); }}
              spellCheck={false}
              placeholder="Paste a prompt, document text, log, JSON or code here — or drop a file anywhere in this window."
              className={`mono text-[12.5px] leading-relaxed p-3 resize-y ${result ? "h-40" : "h-[46vh]"} min-h-[140px] w-full`}
            />
          </div>

          {!result ? (
            <EmptyState icon={<Scissors size={28} />} title="Nothing optimized yet">
              Choose a strategy and press <kbd className="mono border border-line rounded px-1">Ctrl/Cmd</kbd>+<kbd className="mono border border-line rounded px-1">Enter</kbd>. You will see the original, the optimized text, a word-level diff and every change that was made.
            </EmptyState>
          ) : (
            <div className="flex flex-col gap-3">
              <TokenStats report={result.report} />
              <div className="flex flex-wrap items-center gap-2">
                <Badge tone="accent">{TYPE_LABEL[result.report.content_type]}</Badge>
                <Badge>{result.report.strategy.replace(/_/g, " ")}</Badge>
                <span className="flex-1" />
                <Button onClick={copy} icon={<Copy size={14} />} title="Ctrl/Cmd + Shift + C">Copy optimized</Button>
                <Button onClick={exportFile} icon={<Download size={14} />}>Export…</Button>
                <Button variant="ghost" onClick={useOutput} icon={<Redo2 size={14} />} title="Replace the input with the optimized text so you can optimize it again">Use as input</Button>
              </div>
              <Tabs value={view} onChange={setView} tabs={[{ id: "output", label: "Optimized" }, { id: "compare", label: "Side by side" }, { id: "diff", label: "Diff" }]} />
              <div className="border border-line rounded-md bg-panel max-h-[50vh] overflow-auto">
                {view === "output" && <pre aria-label="Optimized text" className="mono text-[12.5px] leading-relaxed whitespace-pre-wrap break-words p-3">{result.optimized}</pre>}
                {view === "compare" && (
                  <div className="grid grid-cols-1 lg:grid-cols-2 divide-y lg:divide-y-0 lg:divide-x divide-line">
                    <div><div className="px-3 pt-2 text-[11px] uppercase text-muted">Original</div><pre className="mono text-[12.5px] leading-relaxed whitespace-pre-wrap break-words p-3">{text}</pre></div>
                    <div><div className="px-3 pt-2 text-[11px] uppercase text-muted">Optimized</div><pre className="mono text-[12.5px] leading-relaxed whitespace-pre-wrap break-words p-3">{result.optimized}</pre></div>
                  </div>
                )}
                {view === "diff" && <DiffView diff={result.diff} />}
              </div>
            </div>
          )}
        </div>
        {result && (
          <div className="w-[340px] shrink-0 border-l border-line bg-panel overflow-auto hidden xl:block">
            <AnalysisPanel result={result} />
          </div>
        )}
      </div>
      {result && <div className="xl:hidden border-t border-line bg-panel max-h-[38vh] overflow-auto"><AnalysisPanel result={result} /></div>}
      <Toast message={toast.message} />
    </>
  );
}
