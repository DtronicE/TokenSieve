import type { Accuracy, CompressionReport } from "../types";
import { Badge } from "./ui";
import { fmtInt, fmtPct } from "../lib/format";

export function AccuracyBadge({ accuracy, method }: { accuracy: Accuracy; method: string }) {
  return <Badge tone={accuracy === "exact" ? "ok" : "warn"} title={method}>{accuracy === "exact" ? "exact count" : "approximate"}</Badge>;
}

export function TokenStats({ report }: { report: CompressionReport }) {
  const saved = report.reduction_tokens > 0;
  return (
    <div className="grid grid-cols-2 md:grid-cols-4 gap-px bg-line rounded-md overflow-hidden border border-line" data-testid="token-stats">
      <Stat label="Original" value={fmtInt(report.original.tokens)} sub="tokens" />
      <Stat label="Optimized" value={fmtInt(report.optimized.tokens)} sub="tokens" />
      <Stat label="Reduction" value={fmtInt(Math.max(report.reduction_tokens, 0))} sub="tokens" tone={saved ? "ok" : undefined} />
      <Stat label="Reduction %" value={fmtPct(Math.max(report.reduction_percent, 0))} sub={report.original.model_name} tone={saved ? "ok" : undefined} extra={<AccuracyBadge accuracy={report.original.accuracy} method={report.original.method} />} />
    </div>
  );
}

function Stat({ label, value, sub, tone, extra }: { label: string; value: string; sub: string; tone?: "ok"; extra?: React.ReactNode }) {
  return (
    <div className="bg-panel px-3 py-2.5 min-w-0">
      <div className="text-[11px] uppercase tracking-wide text-muted">{label}</div>
      <div className={`mono text-xl leading-tight ${tone === "ok" ? "text-ok" : ""}`}>{value}</div>
      <div className="flex items-center gap-1.5 text-[11px] text-muted truncate">
        <span className="truncate">{sub}</span>
        {extra}
      </div>
    </div>
  );
}
