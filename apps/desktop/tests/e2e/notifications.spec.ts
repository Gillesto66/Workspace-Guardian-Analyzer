import { expect, test } from "@playwright/test";

/**
 * Phase 10.5 (docs/09-roadmap-v2.md) — notifications de fin de scan configurables, contre le frontend
 * seul (backend Tauri mocké, docs/adr/0007). Le déclenchement réel (`@tauri-apps/plugin-notification`)
 * n'est pas testable ici (aucun runtime Tauri dans ce mode, `notifyScanCompleted` s'arrête volontairement
 * tôt quand `window.__E2E_MOCKS__` est présent) — ce test couvre la préférence elle-même : désactivée par
 * défaut, et persistée (`localStorage`, survit à un rechargement complet).
 */

test.beforeEach(async ({ page }) => {
    await page.addInitScript(() => {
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

test("notification preferences are off by default and persist once toggled", async ({ page }) => {
    await page.goto("/#/settings");

    const desktopToggle = page.getByRole("checkbox", {
        name: "Desktop notification when a scan completes",
    });
    const soundToggle = page.getByRole("checkbox", { name: "Play a sound when a scan completes" });

    await expect(desktopToggle).not.toBeChecked();
    await expect(soundToggle).not.toBeChecked();

    await desktopToggle.click();
    await expect(desktopToggle).toBeChecked();

    // A full reload re-reads from localStorage (a real, persistent browser API — unlike the in-page
    // mock's own closures, which intentionally reset on navigation).
    await page.reload();
    await expect(
        page.getByRole("checkbox", { name: "Desktop notification when a scan completes" }),
    ).toBeChecked();
    await expect(
        page.getByRole("checkbox", { name: "Play a sound when a scan completes" }),
    ).not.toBeChecked();
});
