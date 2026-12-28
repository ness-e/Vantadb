// P3-3: la URL es el estado — superficies navegables, records linkeables,
// back/forward. Corre contra el web build embedded (mismo harness que el resto).
import { test, expect } from "@playwright/test";
import { APP_BASE, seedRecords } from "./helpers";

test.beforeAll(async () => {
  await seedRecords([
    { namespace: "rutas-ns", key: "rutas-k1", payload: "registro linkeable", metadata: {} },
  ]);
});

test("sidebar navega con URLs restorable (?s=) y back/forward", async ({ page }) => {
  await page.goto(APP_BASE, { waitUntil: "domcontentloaded" });
  await page.getByText("Vanta Studio").first().waitFor({ state: "visible" });

  await page.getByRole("button", { name: /Ir a BÚSQUEDA/ }).click();
  await expect(page).toHaveURL(/[?&]s=retrieval/);

  await page.getByRole("button", { name: /Ir a RESUMEN/ }).click();
  await expect(page).toHaveURL(/[?&]s=resumen/);

  // Back vuelve a la surface anterior (el router es dueño del estado).
  await page.goBack();
  await expect(page).toHaveURL(/[?&]s=retrieval/);
  await expect(page.getByRole("button", { name: /Ir a BÚSQUEDA/ })).toHaveAttribute(
    "aria-current",
    "page",
  );
});

test("?s= inicial abre la surface sin clicks", async ({ page }) => {
  await page.goto(`${APP_BASE}?s=indices`, { waitUntil: "domcontentloaded" });
  await page.getByText("Vanta Studio").first().waitFor({ state: "visible" });
  await expect(page.getByRole("button", { name: /Ir a ÍNDICES/ })).toHaveAttribute(
    "aria-current",
    "page",
  );
});

test("?inspect= abre el registro en frío y sobrevive al reload", async ({ page }) => {
  await page.goto(`${APP_BASE}?s=memorias&inspect=rutas-ns${encodeURIComponent("/")}rutas-k1`, {
    waitUntil: "domcontentloaded",
  });
  await page.getByText("Vanta Studio").first().waitFor({ state: "visible" });
  const inspector = page.getByRole("complementary", { name: "Inspector de registro" });
  await expect(inspector).toBeVisible({ timeout: 15000 });
  await expect(inspector.locator("code").first()).toContainText("rutas-k1");

  await page.reload({ waitUntil: "domcontentloaded" });
  await page.getByText("Vanta Studio").first().waitFor({ state: "visible" });
  await expect(page.getByRole("complementary", { name: "Inspector de registro" })).toBeVisible({
    timeout: 15000,
  });
});

test("cerrar el Inspector limpia ?inspect= y ?s= inválido cae a resumen", async ({ page }) => {
  await page.goto(`${APP_BASE}?s=memorias&inspect=rutas-ns${encodeURIComponent("/")}rutas-k1`, {
    waitUntil: "domcontentloaded",
  });
  await page.getByText("Vanta Studio").first().waitFor({ state: "visible" });
  const inspector = page.getByRole("complementary", { name: "Inspector de registro" });
  await expect(inspector).toBeVisible({ timeout: 15000 });

  // Cerrar (primer botón ✕ dentro del inspector) → sin ?inspect=.
  await inspector.getByRole("button", { name: "Cerrar inspector" }).first().click();
  await expect(inspector).toHaveCount(0);
  await expect(page).not.toHaveURL(/inspect=/);

  // Superficie desconocida + prefs limpias → fallback resumen y URL
  // autocorregida (strict mode reescribe ?s= inválido), sin crash.
  await page.addInitScript(() => localStorage.removeItem("vanta.workspace.v1"));
  await page.goto(`${APP_BASE}?s=noexiste`, { waitUntil: "domcontentloaded" });
  await page.getByText("Vanta Studio").first().waitFor({ state: "visible" });
  await expect(page).not.toHaveURL(/s=noexiste/);
  await expect(
    page
      .getByRole("navigation", { name: "Navegación principal" })
      .getByRole("button", { name: /Ir a RESUMEN/ }),
  ).toHaveAttribute("aria-current", "page");
});
