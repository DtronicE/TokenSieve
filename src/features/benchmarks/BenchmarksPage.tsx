import { useState } from "react";
import { BarChart3, Play } from "lucide-react";
import type { BenchRow } from "../../types";
import { Badge, Button, EmptyState, ErrorBanner, PageHeader, Select } from "../../components/ui";
import { api } from "../../lib/api";
import { fmtInt, fmtPct } from "../../lib/format";
import { useSettings } from "../../hooks/useSettings";

export function BenchmarksPage() {
  const { models, settings } = useSettings();
  const [model, setModel] = useState(settings.default_model);
  const [rows, setRows] = useState<BenchRow[] | null>(null);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);

  const run = async () => {
    setBusy(true); setError(null);
    try { setRows(await api.runBenchmarks(model)); } catch (e) { setError((e as Error).message); } finally { setBusy(false); }
  };
  const errors = rows?.reduce((a, r) => a + r.errors, 0) ?? 0;

  return (
    <>
      <PageHeader title="Benchmarks" subtitle="Runs the bundled test corpus through every mode with the real engine."
        actions={<>
          <Select label="Tokenizer" value={model} onChange={setModel} options={(models.length ? models : [{ id: model, name: model, accuracy: "exact", method: "" }]).map((m) => ({ value: m.id, label: m.name }))} className="min-w-[220px]" />
          <Button variant="primary" onClick={run} busy={busy} icon={<Play size={14} />}>Run benchmarks</Button>
        </>} />
      <div className="flex-1 min-h-0 overflow-auto p-4 flex flex-col gap-3">
        <ErrorBanner message={error} onDismiss={() => setError(null)} />
        {!rows ? (
          <EmptyState icon={<BarChart3 size={30} />} title="No results yet">
            The corpus covers prompts, code, requirements, logs, JSON, CSV, Markdown, mixed languages, conflicting requirements and paginated text. A high reduction is <b>not</b> evidence that meaning was preserved: the constraint column is a heuristic check, and no external model is used to judge quality.
          </EmptyState>
        ) : (
          <>
            <div className="flex items-center gap-2 text-[13px]">
              <span>{rows.length} runs.</span>
              <Badge tone={errors === 0 ? "ok" : "danger"}>{errors} unexplained loss error(s)</Badge>
            </div>
            <div className="overflow-auto border border-line rounded-md">
              <table className="w-full text-[12.5px]">
                <thead className="bg-panel text-[11px] uppercase text-muted"><tr>{["Case", "Type", "Mode", "Original", "Optimized", "Reduction", "Constraints kept", "Changes", "Warn", "Err"].map((h) => <th key={h} className="text-left font-normal px-2 py-1.5 whitespace-nowrap">{h}</th>)}</tr></thead>
                <tbody>
                  {rows.map((r, i) => (
                    <tr key={i} className="border-t border-line">
                      <td className="px-2 py-1.5 whitespace-nowrap">{r.case}</td><td className="px-2">{r.content_type}</td><td className="px-2">{r.mode}</td>
                      <td className="px-2 mono text-right">{fmtInt(r.original_tokens)}</td><td className="px-2 mono text-right">{fmtInt(r.optimized_tokens)}</td>
                      <td className="px-2 mono text-right text-ok">{fmtPct(Math.max(r.reduction_percent, 0))}</td>
                      <td className="px-2 mono text-right">{r.constraints_preserved}/{r.constraints_total}</td>
                      <td className="px-2 mono text-right">{r.changes}</td><td className="px-2 mono text-right">{r.warnings}</td><td className={`px-2 mono text-right ${r.errors ? "text-danger" : ""}`}>{r.errors}</td>
                    </tr>
                  ))}
                </tbody>
              </table>
            </div>
            <p className="text-xs text-muted">Limitations: synthetic cases; token counts depend on the selected tokenizer (exact only for OpenAI vocabularies); “constraints kept” is word-overlap based, not semantic; case 06 is run with an objective so low-relevance paragraphs may be pruned.</p>
          </>
        )}
      </div>
    </>
  );
}
