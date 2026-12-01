import { useEffect, type ButtonHTMLAttributes, type ReactNode } from "react";
import { Loader2, X } from "lucide-react";

type BtnProps = ButtonHTMLAttributes<HTMLButtonElement> & { variant?: "primary" | "ghost" | "outline" | "danger"; busy?: boolean; icon?: ReactNode };

export function Button({ variant = "outline", busy, icon, children, className = "", disabled, ...rest }: BtnProps) {
  const styles = {
    primary: "bg-accent text-accent-fg hover:opacity-90 border border-transparent font-medium",
    outline: "bg-panel2 hover:bg-line/60 border border-line text-fg",
    ghost: "bg-transparent hover:bg-panel2 border border-transparent text-muted hover:text-fg",
    danger: "bg-transparent hover:bg-danger/10 border border-danger/50 text-danger",
  }[variant];
  return (
    <button
      {...rest}
      disabled={disabled || busy}
      className={`inline-flex items-center justify-center gap-1.5 h-8 px-3 rounded-md text-[13px] transition-colors disabled:opacity-50 disabled:cursor-not-allowed ${styles} ${className}`}
    >
      {busy ? <Loader2 size={14} className="animate-spin" aria-hidden /> : icon}
      {children}
    </button>
  );
}

export function Badge({ tone = "muted", children, title }: { tone?: "ok" | "warn" | "danger" | "muted" | "accent"; children: ReactNode; title?: string }) {
  const c = { ok: "text-ok border-ok/40 bg-ok/10", warn: "text-warn border-warn/40 bg-warn/10", danger: "text-danger border-danger/40 bg-danger/10", muted: "text-muted border-line bg-panel2", accent: "text-accent border-accent/40 bg-accent/10" }[tone];
  return <span title={title} className={`inline-flex items-center rounded px-1.5 py-0.5 text-[11px] border mono ${c}`}>{children}</span>;
}

export function Field({ label, children, hint }: { label: string; children: ReactNode; hint?: string }) {
  return (
    <label className="flex flex-col gap-1 text-xs text-muted">
      <span>{label}</span>
      {children}
      {hint && <span className="text-[11px] text-muted/80">{hint}</span>}
    </label>
  );
}

export function Select<T extends string>({ value, onChange, options, label, className = "" }: { value: T; onChange: (v: T) => void; options: { value: T; label: string }[]; label: string; className?: string }) {
  return (
    <select aria-label={label} value={value} onChange={(e) => onChange(e.target.value as T)} className={`h-8 px-2 text-[13px] ${className}`}>
      {options.map((o) => (
        <option key={o.value} value={o.value}>{o.label}</option>
      ))}
    </select>
  );
}

export function Toggle({ checked, onChange, label, hint }: { checked: boolean; onChange: (v: boolean) => void; label: string; hint?: string }) {
  return (
    <label className="flex items-start justify-between gap-4 py-2 cursor-pointer">
      <span>
        <span className="block text-[13px]">{label}</span>
        {hint && <span className="block text-xs text-muted mt-0.5">{hint}</span>}
      </span>
      <input type="checkbox" role="switch" checked={checked} onChange={(e) => onChange(e.target.checked)} className="mt-1 h-4 w-4 accent-[rgb(var(--accent))]" />
    </label>
  );
}

export function Tabs<T extends string>({ value, onChange, tabs }: { value: T; onChange: (v: T) => void; tabs: { id: T; label: string }[] }) {
  return (
    <div role="tablist" className="flex gap-1 border-b border-line">
      {tabs.map((t) => (
        <button key={t.id} role="tab" aria-selected={value === t.id} onClick={() => onChange(t.id)}
          className={`px-3 py-2 text-[13px] -mb-px border-b-2 ${value === t.id ? "border-accent text-fg" : "border-transparent text-muted hover:text-fg"}`}>
          {t.label}
        </button>
      ))}
    </div>
  );
}

export function Modal({ title, onClose, children }: { title: string; onClose: () => void; children: ReactNode }) {
  useEffect(() => {
    const h = (e: KeyboardEvent) => e.key === "Escape" && onClose();
    window.addEventListener("keydown", h);
    return () => window.removeEventListener("keydown", h);
  }, [onClose]);
  return (
    <div className="fixed inset-0 z-50 flex items-center justify-center bg-black/50 p-4" onMouseDown={onClose}>
      <div role="dialog" aria-modal="true" aria-label={title} onMouseDown={(e) => e.stopPropagation()} className="bg-panel border border-line rounded-lg w-full max-w-2xl max-h-[85vh] flex flex-col">
        <div className="flex items-center justify-between px-4 py-3 border-b border-line">
          <h2 className="font-medium">{title}</h2>
          <Button variant="ghost" aria-label="Close" onClick={onClose} icon={<X size={14} />} />
        </div>
        <div className="p-4 overflow-auto">{children}</div>
      </div>
    </div>
  );
}

export function ErrorBanner({ message, onDismiss }: { message: string | null; onDismiss?: () => void }) {
  if (!message) return null;
  return (
    <div role="alert" className="flex items-start justify-between gap-3 rounded-md border border-danger/50 bg-danger/10 text-danger px-3 py-2 text-[13px]">
      <span className="whitespace-pre-wrap break-words">{message}</span>
      {onDismiss && <button aria-label="Dismiss error" onClick={onDismiss}><X size={14} /></button>}
    </div>
  );
}

export function EmptyState({ icon, title, children }: { icon: ReactNode; title: string; children?: ReactNode }) {
  return (
    <div className="flex flex-col items-center justify-center text-center gap-2 py-16 text-muted">
      <div className="opacity-60">{icon}</div>
      <div className="text-fg font-medium">{title}</div>
      {children && <div className="max-w-md text-[13px]">{children}</div>}
    </div>
  );
}

export function PageHeader({ title, subtitle, actions }: { title: string; subtitle?: string; actions?: ReactNode }) {
  return (
    <header className="flex items-center justify-between gap-4 px-5 h-14 border-b border-line shrink-0">
      <div>
        <h1 className="text-[15px] font-semibold leading-tight">{title}</h1>
        {subtitle && <p className="text-xs text-muted">{subtitle}</p>}
      </div>
      <div className="flex items-center gap-2">{actions}</div>
    </header>
  );
}

export function Toast({ message }: { message: string | null }) {
  if (!message) return null;
  return <div role="status" className="fixed bottom-4 right-4 z-50 rounded-md bg-panel border border-line px-3 py-2 text-[13px] shadow-lg">{message}</div>;
}
