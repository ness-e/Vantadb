// i18n de desktop: catálogos ES/EN en JSON (single source: ./locales/*.json).
// API estable: `dictionaries`, `tt`, `tp`, `DesktopLang` con las mismas
// firmas y el mismo fallback que el objeto inline anterior. La paridad de
// claves es<->en (antes `Record<keyof typeof es>`) se verifica por test
// (i18n-json.test.ts) en lugar de por tipos.
import esData from "./locales/es.json" with { type: "json" };
import enData from "./locales/en.json" with { type: "json" };

export type DesktopLang = "es" | "en";

const es: Record<string, string> = esData;
const en: Record<string, string> = enData;

export const dictionaries: Record<DesktopLang, Record<string, string>> = { es, en };

/** t() con fallback hardcodeado cuando la clave falta (patrón web createTt). */
export function tt(lang: DesktopLang, key: string, fallback: string): string {
  return dictionaries[lang]?.[key] ?? fallback;
}

/** tt() con interpolación {param} (avisos con nombre de perfil). */
export function tp(
  lang: DesktopLang,
  key: string,
  fallback: string,
  params: Record<string, string>,
): string {
  let value = tt(lang, key, fallback);
  for (const [k, v] of Object.entries(params)) value = value.replace(`{${k}}`, v);
  return value;
}
