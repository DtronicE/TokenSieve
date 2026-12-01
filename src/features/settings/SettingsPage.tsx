import { useEffect, useState } from "react";
import type { AppInfo, Mode, OutFormat, Settings } from "../../types";
import { Button, Field, Modal, PageHeader, Select, Toggle } from "../../components/ui";
import { api, inTauri } from "../../lib/api";
import { useSettings } from "../../hooks/useSettings";

const LICENSES: [string, string][] = [
  ["Tauri", "MIT OR Apache-2.0"], ["React / React DOM", "MIT"], ["Vite", "MIT"], ["Tailwind CSS", "MIT"], ["lucide-react", "ISC"],
  ["tiktoken-rs (OpenAI BPE vocabularies, offline)", "MIT"], ["pdf-extract", "MIT"], ["image", "MIT OR Apache-2.0"],
  ["webp / libwebp", "MIT / BSD-3-Clause"], ["similar", "Apache-2.0"], ["serde, serde_json, regex, thiserror, once_cell, unicode-segmentation, clap", "MIT OR Apache-2.0"],
];

function Section({ title, children }: { title: string; children: React.ReactNode }) {
  return <section className="border border-line rounded-md bg-panel p-4 flex flex-col gap-2"><h2 className="text-[13px] font-medium mb-1">{title}</h2>{children}</section>;
}

export function SettingsPage() {
  const { settings, update, models } = useSettings();
  const [info, setInfo] = useState<AppInfo | null>(null);
  const [licenses, setLicenses] = useState(false);
  const [err, setErr] = useState<string | null>(null);
  useEffect(() => { if (inTauri()) api.appInfo().then(setInfo).catch(() => undefined); }, []);
  const set = <K extends keyof Settings>(k: K, v: Settings[K]) => { update({ [k]: v } as Partial<Settings>).catch((e) => setErr((e as Error).message)); };

  return (
    <>
      <PageHeader title="Settings" />
      <div className="flex-1 overflow-auto p-4"><div className="max-w-2xl flex flex-col gap-4">
        {err && <div role="alert" className="text-danger text-[13px]">{err}</div>}
        <Section title="Appearance">
          <Field label="Theme"><Select label="Theme" value={settings.theme} onChange={(v) => set("theme", v)} options={[{ value: "dark", label: "Dark" }, { value: "light", label: "Light" }, { value: "system", label: "Follow system" }]} /></Field>
        </Section>
        <Section title="Defaults">
          <Field label="Default compression mode"><Select<Mode> label="Default compression mode" value={settings.default_mode} onChange={(v) => set("default_mode", v)} options={[{ value: "safe", label: "Safe" }, { value: "balanced", label: "Balanced" }, { value: "aggressive", label: "Aggressive" }]} /></Field>
          <Field label="Default target model / tokenizer" hint="Only OpenAI vocabularies give exact counts; all others are labelled approximate."><Select label="Default target model" value={settings.default_model} onChange={(v) => set("default_model", v)} options={(models.length ? models : [{ id: settings.default_model, name: settings.default_model, accuracy: "exact", method: "" }]).map((m) => ({ value: m.id, label: `${m.name}${m.accuracy === "exact" ? "" : " (approx.)"}` }))} /></Field>
          <Toggle checked={settings.auto_copy} onChange={(v) => set("auto_copy", v)} label="Copy optimized text to the clipboard automatically" hint="Off by default. TokenSieve never reads the clipboard unless you press Paste." />
        </Section>
        <Section title="Privacy & history">
          <Toggle checked={settings.history_enabled} onChange={(v) => set("history_enabled", v)} label="Keep a local history" hint="Statistics only (token counts, mode, timestamps). Stored in the app data folder on this computer." />
          <Toggle checked={settings.history_store_content} onChange={(v) => set("history_store_content", v)} label="Also store the text of optimizations" hint="Off by default. When on, source and optimized text are saved unencrypted in the local history file." />
          <p className="text-xs text-muted">TokenSieve makes no network requests, has no telemetry, and needs no account or API key. {info && <>Data folder: <span className="mono">{info.data_dir}</span></>}</p>
        </Section>
        <Section title="Files & documents">
          <Field label="Maximum file size (MB)"><input aria-label="Maximum file size" type="number" min={1} max={500} value={settings.max_file_mb} onChange={(e) => set("max_file_mb", Math.max(1, Math.min(500, Number(e.target.value) || 1)))} className="h-8 px-2 w-28 mono" /></Field>
          <Toggle checked={settings.pdf_strip_boilerplate} onChange={(v) => set("pdf_strip_boilerplate", v)} label="Remove repeated PDF headers, footers and page numbers" hint="Removed lines can be inspected in the Documents view." />
          <div className="grid grid-cols-2 gap-3">
            <Field label="Context passages before each match"><input aria-label="Context before" type="number" min={0} max={5} value={settings.context_before} onChange={(e) => set("context_before", Math.max(0, Math.min(5, Number(e.target.value) || 0)))} className="h-8 px-2 mono" /></Field>
            <Field label="Context passages after each match"><input aria-label="Context after" type="number" min={0} max={5} value={settings.context_after} onChange={(e) => set("context_after", Math.max(0, Math.min(5, Number(e.target.value) || 0)))} className="h-8 px-2 mono" /></Field>
          </div>
        </Section>
        <Section title="Images">
          <Field label="Default output format"><Select<OutFormat> label="Default image format" value={settings.image_format} onChange={(v) => set("image_format", v)} options={[{ value: "same_as_input", label: "Keep format" }, { value: "png", label: "PNG" }, { value: "jpeg", label: "JPEG" }, { value: "webp", label: "WebP (lossy)" }, { value: "webp_lossless", label: "WebP (lossless)" }]} /></Field>
          <Field label={`Default JPEG / WebP quality: ${settings.image_quality}`}><input type="range" min={1} max={100} value={settings.image_quality} onChange={(e) => set("image_quality", Number(e.target.value))} aria-label="Default image quality" /></Field>
        </Section>
        <Section title="Token estimation">
          <ul className="text-[12.5px] flex flex-col gap-1.5">
            {models.map((m) => <li key={m.id}><span className="mono">{m.id}</span> — {m.accuracy === "exact" ? <b className="text-ok">exact</b> : <b className="text-warn">approximate</b>}<div className="text-xs text-muted">{m.method}</div></li>)}
            {models.length === 0 && <li className="text-muted">Tokenizer details are available in the desktop app.</li>}
          </ul>
        </Section>
        <Section title="About">
          <div className="text-[13px] mono">TokenSieve {info?.version ?? "(web preview)"}</div>
          {info && <div className="text-xs text-muted">{info.engine} · {info.os}</div>}
          <div><Button onClick={() => setLicenses(true)}>Open source licenses</Button></div>
        </Section>
      </div></div>
      {licenses && (
        <Modal title="Open source licenses" onClose={() => setLicenses(false)}>
          <p className="text-xs text-muted mb-2">Principal dependencies. Run <span className="mono">cargo tree</span> and <span className="mono">npm ls</span> for the complete list before redistributing.</p>
          <ul className="text-[13px] divide-y divide-line">{LICENSES.map(([n, l]) => <li key={n} className="py-1.5 flex justify-between gap-4"><span>{n}</span><span className="mono text-muted shrink-0">{l}</span></li>)}</ul>
        </Modal>
      )}
    </>
  );
}
