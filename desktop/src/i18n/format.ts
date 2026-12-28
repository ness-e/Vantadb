// Helpers Intl puros para la app desktop (sin dependencias).
// `locale` es DesktopLang; se mapea a tags BCP 47 (es-ES / en-US).
import type { DesktopLang } from "./dictionaries.ts";

const LOCALE_TAGS: Record<DesktopLang, string> = {
  es: "es-ES",
  en: "en-US",
};

export function tagOf(locale: DesktopLang): string {
  return LOCALE_TAGS[locale];
}

/** Número con separador de miles del locale (1.234 vs 1,234). */
export function formatNumber(locale: DesktopLang, n: number): string {
  return new Intl.NumberFormat(tagOf(locale), { useGrouping: true }).format(n);
}

const BYTE_UNITS = ["B", "KB", "MB", "GB", "TB", "PB"] as const;

/** Bytes en unidad legible (B/KB/MB/…), número via Intl del locale. */
export function formatBytes(locale: DesktopLang, bytes: number): string {
  const sign = bytes < 0 ? -1 : 1;
  let v = Math.abs(bytes);
  let unit = 0;
  while (v >= 1024 && unit < BYTE_UNITS.length - 1) {
    v /= 1024;
    unit += 1;
  }
  const num = new Intl.NumberFormat(tagOf(locale), {
    maximumFractionDigits: unit === 0 ? 0 : 1,
  }).format(sign * v);
  return `${num} ${BYTE_UNITS[unit]}`;
}

/** Fecha+hora del locale a partir de epoch ms. */
export function formatDateTime(locale: DesktopLang, ms: number): string {
  return new Intl.DateTimeFormat(tagOf(locale), {
    dateStyle: "medium",
    timeStyle: "short",
  }).format(new Date(ms));
}

type RelUnit = Intl.RelativeTimeFormatUnit;

/** Tiempo relativo ("hace 3 días" / "3 days ago") entre ms y nowMs. */
export function formatRelative(locale: DesktopLang, ms: number, nowMs: number): string {
  const diffSec = Math.round((ms - nowMs) / 1000);
  const abs = Math.abs(diffSec);
  let value: number;
  let unit: RelUnit;
  if (abs < 60) {
    value = diffSec;
    unit = "second";
  } else if (abs < 3600) {
    value = Math.round(diffSec / 60);
    unit = "minute";
  } else if (abs < 86400) {
    value = Math.round(diffSec / 3600);
    unit = "hour";
  } else if (abs < 86400 * 30) {
    value = Math.round(diffSec / 86400);
    unit = "day";
  } else if (abs < 86400 * 365) {
    value = Math.round(diffSec / (86400 * 30));
    unit = "month";
  } else {
    value = Math.round(diffSec / (86400 * 365));
    unit = "year";
  }
  return new Intl.RelativeTimeFormat(tagOf(locale), { numeric: "auto" }).format(value, unit);
}
