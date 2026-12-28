---
title: Evolucion Linocut Profesional
kind: plan
status: active
description: Evolucion A del rediseño desktop — tokens shadow-overlay y paneles planos sin romper e2e
tags: [desktop, plan]
---

# Evolución Linocut Profesional Implementation Plan

> **For Claude:** REQUIRED SUB-SKILL: Use superpowers:executing-plans to implement this plan task-by-task.

**Goal:** Aplicar la evolución A (identidad linocut, aplicación profesional) sin romper selectores e2e ni gates.

**Architecture:** Tokens ya existen en `desktop/src/index.css`; migrar componentes por ranking visual (fill antes que stroke), tipografía con floor 11-12px, Anton solo display. Cambios solo visuales, cero lógica.

**Tech Stack:** Tailwind v4, Ark UI, tokens CSS existentes, vitest + e2e Playwright.

---

### Task 1: Fundación CSS — shadow-overlay + panel plano

**Files:**
- Modify: `desktop/src/index.css:319-327`
- Test: `desktop/src/shared/ui/evolution.test.ts`

**Step 1: Write the failing test**

```ts
// evolution.test.ts
import { describe, expect, it } from "vitest";
import fs from "node:fs";
describe("evolution tokens", () => {
  it("defines shadow-overlay + panel utilities", () => {
    const css = fs.readFileSync("src/index.css","utf8");
    expect(css).toContain("--shadow-overlay");
    expect(css).toContain("panel-flat");
  });
});
```

**Step 2: Run test to verify it fails**

Run: `cd desktop && npx vitest run src/shared/ui/evolution.test.ts`
Expected: FAIL missing tokens

**Step 3: Write minimal implementation**

En `index.css` junto a `shadow-ink`:
```css
@utility shadow-overlay { box-shadow: 4px 4px 0 0 var(--ink-shadow); }
@utility panel-flat { background: var(--surface-1); border: 1px solid var(--border-separator); }
@utility panel-nested { background: var(--surface-2); border: 1px solid var(--border-separator); }
:root { --shadow-overlay: 4px 4px 0 0 #000; }
.dark { --shadow-overlay: 4px 4px 0 0 rgba(0,0,0,.55); }
```

**Step 4: Run test to verify it passes**

Run: `cd desktop && npx vitest run src/shared/ui/evolution.test.ts`
Expected: PASS

**Step 5: Commit**

```bash
git add desktop/src/index.css desktop/src/shared/ui/evolution.test.ts
git commit -m "feat(desktop): evolution foundation tokens"
```

### Task 2: Overlays — border-4 a 2px ink + shadow-overlay

**Files:**
- Modify: `desktop/src/shared/ui/Modal.tsx:34`, `desktop/src/components/layout/NamespaceDialog.tsx:114`, `desktop/src/components/layout/HelpPanel.tsx:66`, `desktop/src/components/ingest/ImportDrop.tsx:201`, `desktop/src/components/ingest/ImportPaste.tsx:133`
- Test: existente `primitives2.test.tsx` + e2e rutas

**Step 1:** snapshot clases actuales (grep border-4 en overlays).
**Step 2:** reemplazar `border-4 border-foreground` → `border-2 border-foreground shadow-overlay`, `press-lg` → sin press en dialogs (solo overlays flotan).
**Step 3:** `npm run typecheck`, `npx vitest run src/shared/ui/`, `npm run build`.
**Step 4:** Commit.

### Task 3: Paneles planos — quitar grito

**Files:**
- Modify: `desktop/src/pages/Settings.tsx:52`, `desktop/src/components/home/HomeOverview.tsx:192`, `desktop/src/components/proxy/ProxyDashboard.tsx:161`, `desktop/src/components/lens/retrieval/RetrievalLens.tsx:235`, `desktop/src/components/activity/ActivityPanel.tsx:117`, `desktop/src/components/trash/TrashLens.tsx:59`, `desktop/src/components/DataExplorer.tsx:955`, `desktop/src/components/memory/MemoryLens.tsx:131,345`
- Test: e2e 18/18 sin drift selectores

**Step 1:** `border-4/border-[3px] ... shadow-ink` → `panel-flat` (o `panel-nested` en headers), sin `press-lg`, sin shadow.
**Step 2:** verificar visual: paneles separados por fill, no stroke.
**Step 3:** gates + commit.

### Task 4: Tipografía — floor + Anton solo display

**Files:**
- Modify: `desktop/src/components/home/HomeOverview.tsx:335,413,454,492` (números text-5xl display → tabular sans), `desktop/src/components/indices/IndicesLens.tsx:227`, `desktop/src/components/layout/ConnectionSidebar.tsx:115`, resto `text-[10px]` → `label-tech` (11px Space Mono ya cumple) o `text-xs`
- Test: `npx vitest run`, inspección `font-display` solo en títulos

**Step 1:** grep `font-display text-(5xl|base|lg)` en datos → cambiar a `font-sans tnum font-bold`.
**Step 2:** `text-[10px]` en data → `text-xs` (12px); labels overline → `label-tech`.
**Step 3:** gates + commit.

### Task 5: Controles + densidad — remate

**Files:**
- Modify: `desktop/src/shared/ui/Button.tsx`, `TextInput.tsx`, `Picker.tsx`, iconos `strokeWidth 2.5→1.75` en RailNav/lentes
- Test: full `npm test`, `npm run test:e2e`, docs gates

**Step 1:** botones/inputs a `border-control` 1px, focus ring intacto.
**Step 2:** iconos funcionales a 1.75.
**Step 3:** full suite + commit + actualizar DESIGN-SYSTEM estado.
