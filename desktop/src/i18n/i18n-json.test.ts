// Catálogos JSON + format helpers: paridad es<->en, fallback tt/tp, Intl.
// La paridad antes la garantizaba `Record<keyof typeof es>`; ahora es este test.
import { describe, expect, it } from "vitest";
import { dictionaries, tp, tt } from "./index";
import { formatBytes, formatDateTime, formatNumber, formatRelative } from "./format";

describe("i18n JSON catalogs", () => {
  it("paridad de claves es<->en (falla listando el diff)", () => {
    const esKeys = new Set(Object.keys(dictionaries.es));
    const enKeys = new Set(Object.keys(dictionaries.en));
    const missingInEn = [...esKeys].filter((k) => !enKeys.has(k));
    const missingInEs = [...enKeys].filter((k) => !esKeys.has(k));
    expect({ missingInEn, missingInEs }).toEqual({ missingInEn: [], missingInEs: [] });
  });

  it("tt() fallback cuando la clave falta", () => {
    expect(tt("es", "missing.key", "Texto directo")).toBe("Texto directo");
    expect(tt("en", "missing.key", "Texto directo")).toBe("Texto directo");
  });

  it("tp() interpola {param}", () => {
    expect(tp("es", "settings.profileSaved", "FALLBACK", { name: "x" })).toBe(
      'Perfil "x" guardado.',
    );
    expect(tp("en", "settings.profileSaved", "FALLBACK", { name: "x" })).toBe('Profile "x" saved.');
    // Sin params coincidentes el valor queda intacto; clave ausente usa el fallback interpolado.
    expect(tp("es", "settings.connections", "FALLBACK", { name: "x" })).toBe(
      "Conexiones guardadas",
    );
    expect(tp("es", "missing.key", "Hola {name}", { name: "Ana" })).toBe("Hola Ana");
  });

  it("nuevas claves jobchip/settings existen en ambos locales", () => {
    expect(tt("es", "jobchip.title", "FALLBACK")).toBe("Trabajos en curso");
    expect(tt("en", "jobchip.title", "FALLBACK")).toBe("Running jobs");
    expect(tt("es", "jobchip.cancelling", "FALLBACK")).toBe("Cancelando…");
    expect(tt("en", "jobchip.empty", "FALLBACK")).toBe("No active jobs");
    expect(tt("es", "settings.secAppearance", "FALLBACK")).toBe("Apariencia");
    expect(tt("en", "settings.secKeyboard", "FALLBACK")).toBe("Keyboard");
    expect(tt("es", "settings.comingSoon", "FALLBACK")).toBe("Disponible próximamente");
    expect(tt("en", "settings.comingSoon", "FALLBACK")).toBe("Coming soon");
  });
});

describe("i18n format helpers", () => {
  it("separador de miles difiere por locale", () => {
    expect(formatNumber("es", 1234)).toBe("1.234");
    expect(formatNumber("en", 1234)).toBe("1,234");
  });

  it("formatBytes usa la unidad correcta y el número del locale", () => {
    expect(formatBytes("en", 500)).toBe("500 B");
    expect(formatBytes("en", 2048)).toBe("2 KB");
    expect(formatBytes("es", 2048)).toBe("2 KB");
    expect(formatBytes("en", 5 * 1024 * 1024)).toBe("5 MB");
  });

  it("formatDateTime no vacío y difiere por locale", () => {
    const ms = Date.UTC(2026, 4, 15, 12, 30);
    const es = formatDateTime("es", ms);
    const en = formatDateTime("en", ms);
    expect(es.length).toBeGreaterThan(0);
    expect(en.length).toBeGreaterThan(0);
    expect(es).not.toBe(en);
  });

  it("formatRelative pasado/futuro no vacío y locale-correcto", () => {
    const now = Date.UTC(2026, 4, 15, 12, 0, 0);
    const day = 86400 * 1000;
    const esPast = formatRelative("es", now - 3 * day, now);
    const esFut = formatRelative("es", now + 3 * day, now);
    const enPast = formatRelative("en", now - 3 * day, now);
    const enFut = formatRelative("en", now + 3 * day, now);
    for (const s of [esPast, esFut, enPast, enFut]) expect(s.length).toBeGreaterThan(0);
    expect(esPast).toContain("hace");
    expect(esFut).toContain("dentro");
    expect(enPast).toContain("ago");
    expect(enFut).toContain("in");
  });
});
