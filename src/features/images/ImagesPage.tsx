import { useCallback, useEffect, useRef, useState } from "react";
import { Crop, Download, ImageIcon, ImageUp, RotateCcw, Wand2 } from "lucide-react";
import type { ImageTokenEstimate, LoadedImage, OutFormat, TransformedImage } from "../../types";
import { Badge, Button, EmptyState, ErrorBanner, Field, PageHeader, Select, Toast } from "../../components/ui";
import { api } from "../../lib/api";
import { fmtBytes, fmtInt } from "../../lib/format";
import { useSettings } from "../../hooks/useSettings";
import { useToast } from "../../hooks/useToast";
import { pickFile, pickSavePath } from "../../hooks/useFilePicker";
import type { Incoming } from "../../app/App";

const PROVIDER_NAME = { open_ai: "OpenAI", claude: "Claude", gemini: "Gemini" } as const;
const FIT: Record<string, number | null> = { none: null, openai: 2048, claude: 1568, gemini: 3072 };
const FORMATS: { value: OutFormat; label: string }[] = [
  { value: "same_as_input", label: "Keep format" }, { value: "png", label: "PNG (lossless)" }, { value: "jpeg", label: "JPEG" },
  { value: "webp", label: "WebP (lossy)" }, { value: "webp_lossless", label: "WebP (lossless)" },
];
type Rect = { x: number; y: number; width: number; height: number };

const num = (s: string): number | null => { const n = parseInt(s, 10); return Number.isFinite(n) && n > 0 ? n : null; };

function EstimateTable({ before, after }: { before: ImageTokenEstimate[]; after?: ImageTokenEstimate[] }) {
  return (
    <table className="w-full text-[12.5px]" aria-label="Image token estimates">
      <thead><tr className="text-left text-muted text-[11px] uppercase"><th className="py-1 font-normal">Provider</th><th className="font-normal text-right">Original</th>{after && <th className="font-normal text-right">After</th>}<th className="font-normal pl-3">Basis</th></tr></thead>
      <tbody>
        {before.map((b, i) => (
          <tr key={b.provider} className="border-t border-line/60 align-top">
            <td className="py-1.5">{PROVIDER_NAME[b.provider]}</td>
            <td className="mono text-right">{fmtInt(b.tokens)}</td>
            {after && <td className="mono text-right">{fmtInt(after[i].tokens)}</td>}
            <td className="pl-3 text-[11px] text-muted max-w-[320px]">{b.method}</td>
          </tr>
        ))}
      </tbody>
    </table>
  );
}

export function ImagesPage({ incoming }: { incoming: Incoming | null }) {
  const { settings } = useSettings();
  const [img, setImg] = useState<LoadedImage | null>(null);
  const [out, setOut] = useState<TransformedImage | null>(null);
  const [fit, setFit] = useState("none");
  const [maxW, setMaxW] = useState("");
  const [maxH, setMaxH] = useState("");
  const [scale, setScale] = useState("");
  const [format, setFormat] = useState<OutFormat>(settings.image_format);
  const [quality, setQuality] = useState(settings.image_quality);
  const [crop, setCrop] = useState<Rect | null>(null);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const toast = useToast();

  const load = useCallback(async (path: string) => {
    setError(null); setOut(null); setCrop(null);
    try { setImg(await api.loadImage(path)); } catch (e) { setImg(null); setError((e as Error).message); }
  }, []);
  useEffect(() => { if (incoming?.kind === "image" && incoming.path) void load(incoming.path); }, [incoming?.nonce]); // eslint-disable-line react-hooks/exhaustive-deps

  const pick = async () => {
    try { const p = await pickFile([{ name: "Images", extensions: ["png", "jpg", "jpeg", "webp", "gif", "bmp"] }]); if (p) await load(p); } catch (e) { setError((e as Error).message); }
  };

  const apply = async () => {
    if (!img) return;
    setBusy(true); setError(null);
    try {
      const lim = FIT[fit];
      setOut(await api.transformImage(img.id, {
        crop, max_width: num(maxW) ?? lim, max_height: num(maxH) ?? lim, scale_percent: num(scale),
        format, quality,
      }));
    } catch (e) { setError((e as Error).message); } finally { setBusy(false); }
  };

  const save = async () => {
    if (!img || !out) return;
    try {
      const ext = out.format === "jpeg" ? "jpg" : out.format;
      const p = await pickSavePath(`${img.name.replace(/\.[^.]+$/, "")}.sieved.${ext}`, [{ name: "Image", extensions: [ext] }]);
      if (p) { await api.saveImage(img.id, p); toast.show("Saved"); }
    } catch (e) { setError((e as Error).message); }
  };

  const reset = () => { setOut(null); setCrop(null); setFit("none"); setMaxW(""); setMaxH(""); setScale(""); };

  return (
    <>
      <PageHeader title="Images" subtitle="Crop, resize and convert locally. Token estimates follow each provider's documented formula." actions={<Button onClick={pick} icon={<ImageUp size={14} />}>Open image…</Button>} />
      <div className="flex-1 min-h-0 overflow-auto p-4 flex flex-col gap-3">
        <ErrorBanner message={error} onDismiss={() => setError(null)} />
        {!img ? (
          <EmptyState icon={<ImageIcon size={30} />} title="No image open">
            Drop a PNG, JPEG, WebP, GIF or BMP anywhere in this window, or use “Open image…”. Pixel size does not map linearly to AI image tokens, so TokenSieve shows each provider's own formula rather than a single “savings” number.
          </EmptyState>
        ) : (
          <div className="grid grid-cols-1 xl:grid-cols-[minmax(0,1fr)_340px] gap-4">
            <div className="flex flex-col gap-3 min-w-0">
              <div className="flex flex-wrap gap-2 items-center text-xs">
                <Badge tone="accent">{img.info.kind.replace("_", " ")}</Badge>
                <span className="mono">{img.info.width}×{img.info.height}</span>
                <Badge>{img.info.format}</Badge><span className="mono">{fmtBytes(img.info.bytes)}</span>
                {img.info.has_alpha && <Badge>alpha</Badge>}
              </div>
              <p className="text-xs text-muted">{img.info.suggestion} <span className="text-warn">OCR is not included in this build.</span></p>
              <div className="grid grid-cols-1 lg:grid-cols-2 gap-3">
                <div>
                  <div className="text-[11px] uppercase text-muted mb-1">Original — drag to select a region to keep</div>
                  <CropCanvas src={img.preview} width={img.info.width} height={img.info.height} crop={crop} onCrop={setCrop} />
                </div>
                <div>
                  <div className="text-[11px] uppercase text-muted mb-1">Result</div>
                  {out ? <img src={out.preview} alt="Optimized result" className="max-w-full max-h-[50vh] border border-line rounded bg-[repeating-conic-gradient(rgb(var(--panel2))_0_25%,transparent_0_50%)_50%/16px_16px]" /> : <div className="h-40 border border-dashed border-line rounded flex items-center justify-center text-xs text-muted">Press “Apply” to preview</div>}
                </div>
              </div>
              {out && (
                <div className="border border-line rounded-md bg-panel p-3 flex flex-col gap-2">
                  <div className="flex flex-wrap gap-3 items-center text-[13px]">
                    <span className="mono">{img.info.width}×{img.info.height} → {out.width}×{out.height}</span>
                    <span className="mono">{fmtBytes(out.original_bytes)} → {fmtBytes(out.new_bytes)} ({out.format})</span>
                    <span className="flex-1" />
                    <Button onClick={save} icon={<Download size={14} />}>Save as…</Button>
                  </div>
                  {out.warnings.map((w, i) => <div key={i} className="text-xs text-warn">⚠ {w}</div>)}
                  <EstimateTable before={out.estimates_before} after={out.estimates_after} />
                  <p className="text-[11px] text-muted">File size and AI token cost are different things: a smaller file does not necessarily cost fewer tokens. These are published rules of thumb, not measurements of your specific model.</p>
                </div>
              )}
              {!out && <div className="border border-line rounded-md bg-panel p-3"><EstimateTable before={img.estimates} /></div>}
            </div>

            <div className="flex flex-col gap-3 border border-line rounded-md bg-panel p-3 h-fit">
              <div className="text-[13px] font-medium">Transform</div>
              <Field label="Fit to provider limit (long edge)">
                <Select label="Fit to provider" value={fit} onChange={setFit} options={[{ value: "none", label: "No limit" }, { value: "openai", label: "OpenAI — 2048 px" }, { value: "claude", label: "Claude — 1568 px" }, { value: "gemini", label: "Gemini — 3072 px" }]} />
              </Field>
              <div className="grid grid-cols-2 gap-2">
                <Field label="Max width (px)"><input aria-label="Max width" inputMode="numeric" value={maxW} onChange={(e) => setMaxW(e.target.value.replace(/\D/g, ""))} className="h-8 px-2 mono" /></Field>
                <Field label="Max height (px)"><input aria-label="Max height" inputMode="numeric" value={maxH} onChange={(e) => setMaxH(e.target.value.replace(/\D/g, ""))} className="h-8 px-2 mono" /></Field>
              </div>
              <Field label="Scale (%)" hint="Aspect ratio is always preserved; images are never upscaled."><input aria-label="Scale percent" inputMode="numeric" value={scale} onChange={(e) => setScale(e.target.value.replace(/\D/g, ""))} placeholder="100" className="h-8 px-2 mono" /></Field>
              <Field label="Format"><Select label="Output format" value={format} onChange={setFormat} options={FORMATS} /></Field>
              <Field label={`Quality (JPEG / lossy WebP): ${quality}`}><input type="range" min={1} max={100} value={quality} onChange={(e) => setQuality(Number(e.target.value))} aria-label="Quality" /></Field>
              <Field label="Crop region (original pixels)">
                {crop ? (
                  <div className="flex items-center justify-between text-[13px]"><span className="mono">{crop.width}×{crop.height} @ {crop.x},{crop.y}</span><Button variant="ghost" onClick={() => setCrop(null)} icon={<Crop size={14} />}>Clear</Button></div>
                ) : <span className="text-[12px]">Drag on the original image.</span>}
              </Field>
              <div className="flex gap-2">
                <Button variant="primary" className="flex-1" onClick={apply} busy={busy} icon={<Wand2 size={14} />}>Apply</Button>
                <Button onClick={reset} icon={<RotateCcw size={14} />}>Reset</Button>
              </div>
            </div>
          </div>
        )}
      </div>
      <Toast message={toast.message} />
    </>
  );
}

/** Shows the image and lets the user drag a crop rectangle; reports it in ORIGINAL pixel coordinates. */
function CropCanvas({ src, width, height, crop, onCrop }: { src: string; width: number; height: number; crop: Rect | null; onCrop: (r: Rect | null) => void }) {
  const ref = useRef<HTMLImageElement>(null);
  const start = useRef<{ x: number; y: number } | null>(null);
  const [live, setLive] = useState<Rect | null>(null);

  const toImg = (e: React.PointerEvent) => {
    const b = ref.current!.getBoundingClientRect();
    const x = Math.min(Math.max(((e.clientX - b.left) / b.width) * width, 0), width);
    const y = Math.min(Math.max(((e.clientY - b.top) / b.height) * height, 0), height);
    return { x, y };
  };
  const rectFrom = (a: { x: number; y: number }, b: { x: number; y: number }): Rect => ({
    x: Math.round(Math.min(a.x, b.x)), y: Math.round(Math.min(a.y, b.y)), width: Math.round(Math.abs(a.x - b.x)), height: Math.round(Math.abs(a.y - b.y)),
  });
  const shown = live ?? crop;
  return (
    <div className="relative inline-block max-w-full select-none touch-none cursor-crosshair border border-line rounded overflow-hidden"
      onPointerDown={(e) => { (e.currentTarget as HTMLElement).setPointerCapture(e.pointerId); start.current = toImg(e); setLive(null); }}
      onPointerMove={(e) => { if (start.current) setLive(rectFrom(start.current, toImg(e))); }}
      onPointerUp={(e) => { if (!start.current) return; const r = rectFrom(start.current, toImg(e)); start.current = null; setLive(null); onCrop(r.width >= 4 && r.height >= 4 ? r : null); }}>
      <img ref={ref} src={src} alt="Original" draggable={false} className="block max-w-full max-h-[50vh]" />
      {shown && (
        <div className="absolute border-2 border-accent bg-accent/15 pointer-events-none" style={{ left: `${(shown.x / width) * 100}%`, top: `${(shown.y / height) * 100}%`, width: `${(shown.width / width) * 100}%`, height: `${(shown.height / height) * 100}%` }} />
      )}
    </div>
  );
}
