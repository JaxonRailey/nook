import { lang } from "./i18n";

export const GB = 2 ** 30;

export function bytes(n: number): string {
  if (n >= GB) return `${(n / GB).toFixed(n >= 10 * GB ? 0 : 1)} GB`;
  if (n >= 2 ** 20) return `${Math.round(n / 2 ** 20)} MB`;
  return `${Math.max(1, Math.round(n / 1024))} KB`;
}

const compactFmt = new Intl.NumberFormat(lang, { notation: "compact", maximumFractionDigits: 1 });
export const compact = (n: number) => compactFmt.format(n);

const intFmt = new Intl.NumberFormat(lang);
export const int = (n: number) => intFmt.format(n);

/** Parameter count: 596049920 -> "0.6B", 135000000 -> "135M" */
export function paramCount(n: number): string {
  if (n >= 1e9) return `${+(n / 1e9).toFixed(n >= 1e10 ? 0 : 1)}B`;
  return `${Math.round(n / 1e6)}M`;
}

/** Context length: 40960 -> "40k" */
export function ctxLen(n: number): string {
  return n >= 1024 ? `${Math.round(n / 1024)}k` : String(n);
}

const rel = new Intl.RelativeTimeFormat(lang, { numeric: "auto" });
export function ago(iso: string | number): string {
  const days = Math.round((new Date(iso).getTime() - Date.now()) / 86_400_000);
  if (days > -1) return rel.format(0, "day");
  if (days > -31) return rel.format(days, "day");
  if (days > -365) return rel.format(Math.round(days / 30), "month");
  return rel.format(Math.round(days / 365), "year");
}

const timeFmt = new Intl.DateTimeFormat(lang, { hour: "2-digit", minute: "2-digit" });
const dateTimeFmt = new Intl.DateTimeFormat(lang, {
  day: "numeric",
  month: "short",
  year: "numeric",
  hour: "2-digit",
  minute: "2-digit",
});
/** "15 nov 2026, 14:32" */
export const dateTime = (ms: number) => dateTimeFmt.format(ms);
/** "14:32" */
export const clock = (ms: number) => timeFmt.format(ms);

export function duration(ms: number): string {
  if (ms < 1000) return `${Math.round(ms)} ms`;
  const s = ms / 1000;
  if (s < 60) return `${s.toFixed(1)} s`;
  return `${Math.floor(s / 60)} min ${Math.round(s % 60)} s`;
}

export function eta(seconds: number): string {
  if (!isFinite(seconds) || seconds <= 0) return "";
  if (seconds < 60) return `${Math.round(seconds)} s`;
  if (seconds < 3600) return `${Math.round(seconds / 60)} min`;
  return `${Math.floor(seconds / 3600)} h ${Math.round((seconds % 3600) / 60)} min`;
}
