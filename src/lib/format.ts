export const fmtInt = (n: number): string => new Intl.NumberFormat("en-US").format(n);
export const fmtPct = (n: number): string => `${n.toFixed(1)}%`;
export function fmtBytes(n: number): string {
  if (n < 1024) return `${n} B`;
  if (n < 1024 * 1024) return `${(n / 1024).toFixed(1)} KB`;
  return `${(n / 1024 / 1024).toFixed(2)} MB`;
}
export const extOf = (name: string): string => name.split(".").pop()?.toLowerCase() ?? "";
export const IMAGE_EXTS = ["png", "jpg", "jpeg", "webp", "gif", "bmp"];
export const DOC_EXTS = ["pdf"];
export const TEXT_EXTS = ["txt", "md", "markdown", "json", "csv", "tsv", "log", "text", "rs", "c", "h", "py", "js", "ts"];
export const baseName = (p: string): string => p.split(/[\\/]/).pop() ?? p;

export async function copyToClipboard(text: string): Promise<void> {
  if (navigator.clipboard?.writeText) {
    await navigator.clipboard.writeText(text);
    return;
  }
  const ta = document.createElement("textarea");
  ta.value = text;
  ta.style.position = "fixed";
  ta.style.opacity = "0";
  document.body.appendChild(ta);
  ta.select();
  const ok = document.execCommand("copy");
  document.body.removeChild(ta);
  if (!ok) throw new Error("Clipboard access was denied.");
}
