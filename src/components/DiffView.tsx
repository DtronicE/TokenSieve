import type { DiffSegment } from "../types";

export function DiffView({ diff }: { diff: DiffSegment[] }) {
  return (
    <pre className="mono text-[12.5px] leading-relaxed whitespace-pre-wrap break-words p-3" data-testid="diff-view">
      {diff.map((s, i) =>
        s.op === "equal" ? (
          <span key={i}>{s.text}</span>
        ) : s.op === "delete" ? (
          <del key={i} className="bg-danger/15 text-danger no-underline line-through decoration-danger/60" title="Removed">{s.text}</del>
        ) : (
          <ins key={i} className="bg-ok/15 text-ok no-underline" title="Added or rewritten">{s.text}</ins>
        ),
      )}
    </pre>
  );
}
