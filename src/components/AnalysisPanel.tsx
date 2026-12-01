import { useState } from "react";
import { AlertTriangle, CheckCircle2, ChevronDown, ChevronRight, Info, XCircle } from "lucide-react";
import type { DetectedConstraint, OptimizationResult, OptimizationWarning } from "../types";
import { Badge } from "./ui";

const sevIcon = { error: <XCircle size={14} className="text-danger shrink-0 mt-0.5" />, warning: <AlertTriangle size={14} className="text-warn shrink-0 mt-0.5" />, info: <Info size={14} className="text-muted shrink-0 mt-0.5" /> };

export function Warnings({ warnings }: { warnings: OptimizationWarning[] }) {
  if (!warnings.length) return null;
  return (
    <ul className="flex flex-col gap-1.5" aria-label="Warnings">
      {warnings.map((w, i) => (
        <li key={i} className="flex gap-2 text-[12.5px] leading-snug">
          {sevIcon[w.severity]}
          <span className={w.severity === "error" ? "text-danger" : w.severity === "warning" ? "text-warn" : "text-muted"}>{w.message}</span>
        </li>
      ))}
    </ul>
  );
}

function Section({ title, count, defaultOpen = false, children }: { title: string; count?: number; defaultOpen?: boolean; children: React.ReactNode }) {
  const [open, setOpen] = useState(defaultOpen);
  return (
    <section className="border-t border-line first:border-t-0">
      <button className="w-full flex items-center gap-1.5 px-4 py-2.5 text-left text-[13px] font-medium hover:bg-panel2" aria-expanded={open} onClick={() => setOpen(!open)}>
        {open ? <ChevronDown size={14} /> : <ChevronRight size={14} />}
        {title}
        {count !== undefined && <span className="text-muted mono text-xs">({count})</span>}
      </button>
      {open && <div className="px-4 pb-3">{children}</div>}
    </section>
  );
}

function ConstraintRow({ c }: { c: DetectedConstraint }) {
  const tone = c.validation === "verbatim" ? "ok" : c.validation === "heuristic" ? "warn" : "danger";
  const label = c.validation === "verbatim" ? "verbatim" : c.validation === "heuristic" ? "reworded (heuristic)" : "not found";
  return (
    <li className="text-[12.5px] py-1.5 border-b border-line/60 last:border-0">
      <div className="flex flex-wrap items-center gap-1.5 mb-0.5">
        <Badge tone={tone}>{label}</Badge>
        <Badge>{c.kind}</Badge>
        <span className="text-[11px] text-muted mono">conf {c.confidence.toFixed(2)}</span>
        {c.ambiguous && <Badge tone="warn" title="Low-confidence cue: could be a suggestion rather than a hard requirement">ambiguous</Badge>}
      </div>
      <div className="mono text-[12px] text-fg/90 break-words">{c.text}</div>
    </li>
  );
}

export function AnalysisPanel({ result }: { result: OptimizationResult }) {
  const r = result.report;
  const p = r.preservation;
  return (
    <aside aria-label="Analysis" className="flex flex-col text-[13px]">
      <div className="px-4 py-3 flex flex-col gap-2">
        <div className="text-[11px] uppercase tracking-wide text-muted">Warnings</div>
        {r.warnings.length ? <Warnings warnings={r.warnings} /> : <div className="flex gap-2 text-muted"><CheckCircle2 size={14} className="text-ok" /> No warnings.</div>}
      </div>
      <Section title="Changes" count={r.changes.length} defaultOpen>
        {r.changes.length === 0 ? <p className="text-muted text-xs">Nothing was changed.</p> : (
          <ul className="flex flex-col gap-1">
            {r.changes.map((c, i) => (
              <li key={i} className="text-[12.5px]"><span className="mono text-accent">{c.count}</span> {c.kind === "Preserved" ? "" : "× "}{c.description}</li>
            ))}
          </ul>
        )}
      </Section>
      <Section title="Detected constraints" count={result.constraints.length}>
        <p className="text-[11px] text-muted mb-2">Heuristic pattern matching. “Verbatim” means the exact text is in the output; “reworded” is checked by word overlap and negation, not by meaning.</p>
        {result.constraints.length === 0 ? <p className="text-xs text-muted">None detected.</p> : <ul>{result.constraints.map((c) => <ConstraintRow key={c.id} c={c} />)}</ul>}
        <div className="mt-2 text-[11px] text-muted mono">
          {p.constraints_verbatim} verbatim · {p.constraints_heuristic} reworded · {p.constraints_missing} not found
        </div>
      </Section>
      <Section title="Removed or rewritten" count={result.removed.length}>
        {result.removed.length === 0 ? <p className="text-xs text-muted">Nothing removed.</p> : (
          <ul className="flex flex-col gap-2">
            {result.removed.slice(0, 200).map((s, i) => (
              <li key={i} className="text-[12px]">
                <div className="text-muted mb-0.5">{s.reason}</div>
                <div className="mono bg-danger/10 text-danger/90 rounded px-1.5 py-1 break-words whitespace-pre-wrap max-h-28 overflow-auto">{s.text}</div>
                {s.replacement !== null && <div className="mono bg-ok/10 text-ok rounded px-1.5 py-1 mt-0.5 break-words whitespace-pre-wrap max-h-28 overflow-auto">{s.replacement}</div>}
              </li>
            ))}
            {result.removed.length > 200 && <li className="text-xs text-muted">…and {result.removed.length - 200} more.</li>}
          </ul>
        )}
      </Section>
      <Section title="Preserved content" count={result.protected.length}>
        <ul className="text-[12px] flex flex-col gap-1">
          {result.protected.slice(0, 100).map((s, i) => (
            <li key={i} className="flex gap-2"><Badge tone={s.preserved ? "ok" : "danger"}>{s.kind}</Badge><span className="mono truncate" title={s.text}>{s.text.replace(/\s+/g, " ").slice(0, 80)}</span></li>
          ))}
          {result.protected.length === 0 && <li className="text-muted">No code blocks, tables, URLs or paths found.</li>}
        </ul>
      </Section>
    </aside>
  );
}
