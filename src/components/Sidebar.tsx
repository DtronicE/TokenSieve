import { BarChart3, FileText, History, Image as ImageIcon, Scissors, Settings as SettingsIcon } from "lucide-react";

export type PageId = "optimizer" | "documents" | "images" | "history" | "benchmarks" | "settings";

const items: { id: PageId; label: string; icon: React.ReactNode }[] = [
  { id: "optimizer", label: "Optimizer", icon: <Scissors size={16} /> },
  { id: "documents", label: "Documents", icon: <FileText size={16} /> },
  { id: "images", label: "Images", icon: <ImageIcon size={16} /> },
  { id: "history", label: "History", icon: <History size={16} /> },
  { id: "benchmarks", label: "Benchmarks", icon: <BarChart3 size={16} /> },
  { id: "settings", label: "Settings", icon: <SettingsIcon size={16} /> },
];

export function Sidebar({ page, onNavigate }: { page: PageId; onNavigate: (p: PageId) => void }) {
  return (
    <nav aria-label="Main" className="w-48 shrink-0 border-r border-line bg-panel flex flex-col">
      <div className="h-14 px-4 flex items-center gap-2 border-b border-line">
        <svg width="20" height="20" viewBox="0 0 24 24" aria-hidden fill="none" stroke="rgb(var(--accent))" strokeWidth="2" strokeLinecap="round">
          <path d="M3 5h18M6 10h12M9 15h6M11.5 20h1" />
        </svg>
        <span className="font-semibold tracking-tight">TokenSieve</span>
      </div>
      <ul className="p-2 flex flex-col gap-0.5">
        {items.map((it) => (
          <li key={it.id}>
            <button
              onClick={() => onNavigate(it.id)}
              aria-current={page === it.id ? "page" : undefined}
              className={`w-full flex items-center gap-2.5 px-2.5 h-8 rounded-md text-[13px] ${page === it.id ? "bg-panel2 text-fg" : "text-muted hover:text-fg hover:bg-panel2/60"}`}
            >
              {it.icon}
              {it.label}
            </button>
          </li>
        ))}
      </ul>
      <div className="mt-auto p-3 text-[11px] text-muted leading-snug border-t border-line">
        Keep the meaning.
        <br />
        Cut the tokens.
        <div className="mt-1 text-muted/70">100% local · no network</div>
      </div>
    </nav>
  );
}
