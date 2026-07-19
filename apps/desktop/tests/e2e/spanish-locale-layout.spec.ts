import { expect, test } from "@playwright/test";

/**
 * Phase 16 (docs/09-roadmap-v2.md) : "Revue visuelle sans texte espagnol tronqué ou débordant sur les
 * écrans critiques (Scan, Résultats, Réglages)" — vérifie que la barre de navigation (déjà touchée par un
 * débordement en français, cf. `0854083 fix(frontend): header overlap, French nav overflow, untruncated
 * paths`) et l'écran Réglages ne débordent jamais horizontalement une fois la langue changée vers
 * l'espagnol, et capture des captures d'écran pour revue visuelle complémentaire.
 */

test.beforeEach(async ({ page }) => {
    await page.addInitScript(() => {
        window.localStorage.setItem("workspace-guardian.locale", "es");
        window.__E2E_MOCKS__ = {
            invoke: async (command) => {
                switch (command) {
                    case "list_favorites":
                    case "list_exclusions":
                    case "list_scan_profiles":
                    case "list_available_plugins":
                    case "list_enabled_plugins":
                        return [];
                    case "get_report_branding":
                        return { header_html: null, footer_html: null };
                    default:
                        return null;
                }
            },
            listen: () => () => {},
        };
    });
});

test("the side nav never overflows horizontally in Spanish", async ({ page }) => {
    await page.goto("/");
    await expect(page.getByText("Espacios de trabajo")).toBeVisible();

    const nav = page.locator("nav").first();
    const overflow = await nav.evaluate((el) => el.scrollWidth > el.clientWidth);
    expect(overflow).toBe(false);

    await page.screenshot({ path: "test-results/spanish-nav-scan.png" });
});

test("the settings screen never overflows horizontally in Spanish", async ({ page }) => {
    await page.goto("/#/settings");
    await expect(page.getByText("Ajustes", { exact: true })).toBeVisible();

    const body = page.locator("body");
    const overflow = await body.evaluate((el) => el.scrollWidth > el.clientWidth);
    expect(overflow).toBe(false);

    await page.screenshot({ path: "test-results/spanish-settings.png", fullPage: true });
});
