// DESKTOP-40 (slice 1): barrel del módulo i18n de desktop.
// Extensión .ts explícita: `node --test` (strip-types ESM) no resuelve
// imports sin extensión ni directory imports (mismo motivo que
// components/indices/indices-core.ts).
export { dictionaries, tp, tt } from "./dictionaries.ts";
export type { DesktopLang } from "./dictionaries.ts";
