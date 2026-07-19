import { expect, test } from "@playwright/test";

/**
 * Phase 10.4 (docs/09-roadmap-v2.md) — modèles de rapport personnalisables, contre le frontend seul
 * (backend Tauri mocké, docs/adr/0007) : sauvegarder un en-tête/pied de page les persiste et les
 * recharge correctement.
 */

test.beforeEach(async ({ page }) => {
    await page.addInitScript(() => {
        let branding: { header_html: string | null; footer_html: string | null } = {
            header_html: null,
            footer_html: null,
        };

        window.__E2E_MOCKS__ = {
            invoke: async (command, args) => {
                switch (command) {
                    case "list_favorites":
                    case "list_exclusions":
                    case "list_scan_profiles":
                    case "list_available_plugins":
                    case "list_enabled_plugins":
                        return [];
                    case "get_report_branding":
                        return branding;
                    case "set_report_branding":
                        branding = (
                            args as {
                                branding: {
                                    header_html: string | null;
                                    footer_html: string | null;
                                };
                            }
                        ).branding;
                        return branding;
                    default:
                        return null;
                }
            },
            listen: () => () => {},
        };
    });
});

test("saving a report header/footer persists it and reloads correctly on remount", async ({
    page,
}) => {
    await page.goto("/#/settings");

    await page.getByPlaceholder(/Rapport interne/).fill("<p>Équipe Plateforme</p>");
    await page.getByPlaceholder(/Confidentiel/).fill("<p>Ne pas diffuser</p>");
    await page.getByRole("button", { name: "Save template" }).click();

    await expect(page.getByText("Saved", { exact: true })).toBeVisible();

    // Navigate away and back within the SPA (no full page reload — a real reload would also reset this
    // test's in-page mock closure, not just the app) to prove the section re-fetches from
    // `get_report_branding` on mount rather than only reflecting unsaved local state.
    await page.getByRole("link", { name: /Scanner/ }).click();
    await page.getByRole("link", { name: /Settings/ }).click();

    await expect(page.getByPlaceholder(/Rapport interne/)).toHaveValue("<p>Équipe Plateforme</p>");
    await expect(page.getByPlaceholder(/Confidentiel/)).toHaveValue("<p>Ne pas diffuser</p>");
});
