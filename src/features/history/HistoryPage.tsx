import { useCallback, useEffect, useState } from "react";
import { Copy, History as HistoryIcon, Send, Trash2 } from "lucide-react";
import type { HistoryEntry } from "../../types";
import { Badge, Button, EmptyState, ErrorBanner, Modal, PageHeader, Toast } from "../../components/ui";
import { api } from "../../lib/api";
import { copyToClipboard, fmtInt, fmtPct } from "../../lib/format";
import { useSettings } from "../../hooks/useSettings";
import { useToast } from "../../hooks/useToast";

export function HistoryPage({ onOpen }: { onOpen: (name: string, text: string) => void }) {
  const { settings } = useSettings();
  const [items, setItems] = useState<HistoryEntry[]>([]);
  const [sel, setSel] = useState<HistoryEntry | null>(null);
  const [confirm, setConfirm] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const toast = useToast();

  const refresh = useCallback(() => { api.historyList().then(setItems).catch((e) => setError((e as Error).message)); }, []);
  useEffect(refresh, [refresh]);

  const del = async (id: string) => { try { await api.historyDelete(id); if (sel?.id === id) setSel(null); refresh(); } catch (e) { setError((e as Error).message); } };
  const clear = async () => { try { await api.historyClear(); setSel(null); setConfirm(false); refresh(); toast.show("History cleared"); } catch (e) { setError((e as Error).message); } };

  return (
    <>
      <PageHeader title="History" subtitle={settings.history_enabled ? (settings.history_store_content ? "Saving statistics and text content locally." : "Saving statistics only — never your text. Change this in Settings.") : "History is turned off. Nothing is being recorded."}
        actions={<Button variant="danger" onClick={() => setConfirm(true)} disabled={items.length === 0} icon={<Trash2 size={14} />}>Clear all…</Button>} />
      <div className="flex-1 min-h-0 flex">
        <div className="flex-1 overflow-auto p-4 flex flex-col gap-3">
          <ErrorBanner message={error} onDismiss={() => setError(null)} />
          {items.length === 0 ? (
            <EmptyState icon={<HistoryIcon size={30} />} title="No history">{settings.history_enabled ? "Optimizations you run will appear here." : "History is disabled in Settings."}</EmptyState>
          ) : (
            <table className="w-full text-[13px]">
              <thead><tr className="text-left text-[11px] uppercase text-muted"><th className="py-1 font-normal">When</th><th className="font-normal">Source</th><th className="font-normal">Mode</th><th className="font-normal text-right">Tokens</th><th className="font-normal text-right">Saved</th><th className="font-normal text-right">Constraints</th></tr></thead>
              <tbody>
                {items.map((h) => (
                  <tr key={h.id} onClick={() => setSel(h)} className={`border-t border-line cursor-pointer hover:bg-panel2 ${sel?.id === h.id ? "bg-panel2" : ""}`}>
                    <td className="py-2 mono text-xs">{new Date(h.timestamp).toLocaleString()}</td>
                    <td className="max-w-[220px] truncate">{h.source}</td>
                    <td><Badge>{h.mode}</Badge></td>
                    <td className="mono text-right">{fmtInt(h.original_tokens)} → {fmtInt(h.optimized_tokens)}</td>
                    <td className="mono text-right text-ok">{fmtPct(Math.max(h.reduction_percent, 0))}</td>
                    <td className="mono text-right">{h.constraints_preserved}/{h.constraints_total}</td>
                  </tr>
                ))}
              </tbody>
            </table>
          )}
        </div>
        {sel && (
          <aside className="w-[380px] shrink-0 border-l border-line bg-panel overflow-auto p-4 flex flex-col gap-3" aria-label="History details">
            <div className="font-medium">{sel.source}</div>
            <div className="text-xs text-muted mono">{new Date(sel.timestamp).toLocaleString()} · {sel.model_id} ({sel.accuracy}) · {sel.content_type}</div>
            <div className="text-[13px]"><span className="mono">{fmtInt(sel.original_tokens)} → {fmtInt(sel.optimized_tokens)}</span> tokens · {sel.warnings} warning(s)</div>
            {sel.optimized_text ? (
              <>
                <pre className="mono text-[12px] whitespace-pre-wrap break-words border border-line rounded p-2 max-h-72 overflow-auto bg-bg">{sel.optimized_text}</pre>
                <div className="flex gap-2">
                  <Button onClick={async () => { await copyToClipboard(sel.optimized_text ?? ""); toast.show("Copied"); }} icon={<Copy size={14} />}>Copy result</Button>
                  <Button onClick={() => onOpen(sel.source, sel.original_text ?? sel.optimized_text ?? "")} icon={<Send size={14} />}>Open in Optimizer</Button>
                </div>
              </>
            ) : <p className="text-xs text-muted">The text of this optimization was not stored (content history is off), so only statistics are available.</p>}
            <Button variant="danger" onClick={() => del(sel.id)} icon={<Trash2 size={14} />}>Delete this entry</Button>
          </aside>
        )}
      </div>
      {confirm && (
        <Modal title="Clear all history?" onClose={() => setConfirm(false)}>
          <p className="mb-4 text-[13px]">This permanently deletes all {items.length} saved entries from this computer. It cannot be undone.</p>
          <div className="flex justify-end gap-2"><Button onClick={() => setConfirm(false)}>Cancel</Button><Button variant="danger" onClick={clear}>Delete everything</Button></div>
        </Modal>
      )}
      <Toast message={toast.message} />
    </>
  );
}
