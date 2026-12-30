// dev-tools/check-staged-frontmatter.mjs
//
// Valida el frontmatter de los documentos QUE VAN EN ESTE COMMIT, no del árbol.
//
// Por qué existe (medido 2026-11-30/12-01): `check-docs` juzga los 1 025
// documentos del árbol y sólo corre en el pre-push, así que un `description`
// de 406 caracteres contra un máximo de 400 costó **dos ciclos de push**
// (FIND-921 y FIND-923). Validarlo al commitear cuesta milisegundos y no
// depende del trabajo ajeno: sólo mira lo que este commit stagea.
//
// Uso: node dev-tools/check-staged-frontmatter.mjs <path> [path...]
//      node dev-tools/check-staged-frontmatter.mjs --self-test

import fs from "node:fs";

const MAX_TITLE = 120;
const MAX_DESCRIPTION = 400;
const ESTADOS = ["COMPLETED", "PENDING", "IN PROGRESS", "FAILED"];

function frontmatter(text) {
  if (!text.startsWith("---")) return null;
  const end = text.indexOf("\n---", 3);
  if (end < 0) return null;
  const body = text.slice(3, end);
  const out = {};
  for (const line of body.split(/\r?\n/)) {
    const m = line.match(/^([A-Za-z_][A-Za-z0-9_-]*):\s*(.*)$/);
    if (m) out[m[1]] = m[2].replace(/\r$/, "").replace(/^["']|["']$/g, "");
  }
  return out;
}

function estadoOf(text) {
  for (const line of text.split("\n")) {
    if (line.includes("**Estado:**")) return line.replace(/^.*\*\*Estado:\*\*\s*/, "").trim();
  }
  return null;
}

function checkFile(path) {
  const problems = [];
  // Normalise so the same checks work for `docs/...` (what the helper passes)
  // and for absolute paths (what the self-test builds in a temp dir).
  const norm = path.split("\\").join("/");
  const m = norm.match(/(?:^|\/)docs\/(.+)$/);
  if (!m || !norm.endsWith(".md")) return problems;
  const rel = "docs/" + m[1];

  let text;
  try {
    text = fs.readFileSync(path, "utf8");
  } catch {
    return problems; // borrado en este commit: no hay nada que validar
  }

  const fm = frontmatter(text);
  if (!fm) {
    problems.push(`${rel}: no frontmatter (docs/** obliga a title+kind)`);
  } else {
    if (!fm.title) problems.push(`${rel}: falta 'title'`);
    else if (fm.title.length > MAX_TITLE)
      problems.push(`${rel}: title ${fm.title.length} chars exceeds maxLength ${MAX_TITLE}`);
    if (fm.description && fm.description.length > MAX_DESCRIPTION)
      problems.push(
        `${rel}: description ${fm.description.length} chars exceeds maxLength ${MAX_DESCRIPTION}`,
      );
  }

  // Los task files son los únicos donde el estado es contrato de cierre (H-04).
  // FIND-274: solo los VIVOS (raíz). El archivo ya codifica el estado (complete/
  // = completed, closed/ = failed), y un movimiento masivo de históricos
  // re-stagea decenas de legacy sin `**Estado:**` canónico: falso positivo por
  // construcción. Misma regla que check-closure.ps1:125 ("complete/ y closed/
  // son archivo: su estado es histórico, no vivo").
  if (/^docs\/dev\/tasks\/[^/]+\.md$/.test(rel)) {
    const estado = estadoOf(text);
    if (!estado) problems.push(`${rel}: task file has no '**Estado:**' field`);
    else if (!ESTADOS.some((e) => estado.includes(e)))
      problems.push(
        `${rel}: '**Estado:** ${estado}' is outside the canonical set (PENDING|IN PROGRESS|COMPLETED|FAILED)`,
      );
  }

  // El Backlog es una tabla de 11 celdas, y escribir una fila a mano falló
  // CUATRO veces el 2026-12-01 (dos `description` fuera de límite y dos `|`
  // dentro de una celda). `check-harness-contract` lo detecta, pero corre en el
  // push: aquí cuesta cero y dice qué fila está rota.
  if (rel === "docs/dev/Backlog.md") problems.push(...checkBacklogRows(text, rel));
  return problems;
}

/**
 * Toda fila de ID del Backlog tiene que tener 11 pipes sin escapar (= 10 celdas).
 * Un `|` dentro de una descripción desalinea la tabla en silencio: los lectores
 * ven celdas corridas y los parsers cuentan mal.
 */
function checkBacklogRows(text, rel) {
  const problems = [];
  for (const line of text.split("\n")) {
    if (!/^\| `[A-Z][A-Z0-9]*-[A-Z0-9]+` \|/.test(line)) continue;
    const pipes = (line.match(/(?<!\\)\|/g) || []).length;
    if (pipes !== 11) {
      const id = (line.match(/`([A-Z][A-Z0-9]*-[A-Z0-9]+)`/) || [])[1];
      problems.push(`${rel}: row ${id} has ${pipes} cells (11 expected) — a raw '|' inside a cell`);
    }
  }
  return problems;
}

function selfTest() {
  const tmp = fs.mkdtempSync("staged-fm-");
  const cases = [
    ["ok", '---\ntitle: "x"\ndescription: "y"\n---\n\n- **Estado:** ✅ COMPLETED\n', 0],
    ["description larga", '---\ntitle: "x"\ndescription: "' + "a".repeat(401) + '"\n---\n', 1],
    ["title largo", '---\ntitle: "' + "a".repeat(121) + '"\n---\n', 1],
    ["task sin Estado", '---\ntitle: "x"\n---\n', 1],
    ["Estado no canonico", '---\ntitle: "x"\n---\n\n- **Estado:** medio hecho\n', 1],
    ["sin frontmatter", "hola\n", 1],
  ];
  let failed = 0;
  for (const [name, body, expected] of cases) {
    const dir = `${tmp}/docs/dev/tasks`;
    fs.mkdirSync(dir, { recursive: true });
    const file = `${dir}/probe.md`;
    fs.writeFileSync(file, body);
    const got = checkFile(file).length > 0 ? 1 : 0;
    const ok = got === expected;
    if (!ok) failed++;
    console.log(`${ok ? "ok  " : "FAIL"}  ${name} (esperado ${expected}, obtenido ${got})`);
  }

  // FIND-274: un task file ARCHIVADO no re-juzga su estado (el archivo lo codifica).
  {
    const dir = `${tmp}/docs/dev/tasks/complete`;
    fs.mkdirSync(dir, { recursive: true });
    const file = `${dir}/probe.md`;
    fs.writeFileSync(file, '---\ntitle: "x"\n---\n');
    const got = checkFile(file).length > 0 ? 1 : 0;
    const ok = got === 0;
    if (!ok) failed++;
    cases.push(["archivado sin Estado", 0]);
    console.log(`${ok ? "ok  " : "FAIL"}  archivado sin Estado (esperado 0, obtenido ${got})`);
  }

  // Filas del Backlog: 11 celdas, ni 10 ni 12.
  const filaOK =
    "| `FIND-900` | 🟡 Media | hallazgo | a.rs | 🟡 1h | 🟡 Media | Pendiente | desc | rel | dep |";
  const filaMala =
    "| `FIND-901` | 🟡 Media | hallazgo | a.rs | 🟡 1h | 🟡 Media | Pendiente | desc con | pipe | rel | dep |";
  const backlogCases = [
    ["Backlog: 11 celdas OK", filaOK, 0],
    ["Backlog: un '|' dentro de una celda", filaMala, 1],
  ];
  const bdir = `${tmp}/docs/dev`;
  fs.mkdirSync(bdir, { recursive: true });
  const bfile = `${bdir}/Backlog.md`;
  for (const [name, body, expected] of backlogCases) {
    fs.writeFileSync(
      bfile,
      '---\ntitle: "Backlog"\ndescription: "x"\n---\n\n# Backlog\n\n| ID | Sev | H | A | E | P | Est | D | R | D |\n|---|---|---|---|---|---|---|---|---|---|\n' +
        body +
        "\n",
    );
    const got = checkFile(bfile).length > 0 ? 1 : 0;
    const ok = got === expected;
    if (!ok) failed++;
    console.log(`${ok ? "ok  " : "FAIL"}  ${name} (esperado ${expected}, obtenido ${got})`);
  }
  cases.push(...backlogCases);
  fs.rmSync(tmp, { recursive: true, force: true });
  console.log(`\n${cases.length - failed}/${cases.length} fixtures`);
  process.exit(failed ? 1 : 0);
}

const args = process.argv.slice(2);
if (args.includes("--self-test")) selfTest();

const problems = [];
for (const p of args) problems.push(...checkFile(p));
if (problems.length) {
  for (const p of problems) console.error("FRONTMATTER: " + p);
  console.error(
    `\n${problems.length} problem(s) in the staged documents. Fix them here, not at push time.`,
  );
  process.exit(1);
}
