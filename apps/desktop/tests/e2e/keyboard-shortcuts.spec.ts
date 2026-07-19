import { expect, test } from "@playwright/test";

/**
 * Phase 10.3 (docs/09-roadmap-v2.md) — raccourcis clavier configurables, contre le frontend seul (backend
 * Tauri mocké, docs/adr/0007) : le raccourci par défaut déclenche bien l'action, et le rebinder depuis les
 * Réglages change effectivement quelle combinaison la déclenche.
 */

test.beforeEach(async ({ page }) => {
    await page.addInitScript(() => {
        window.__E2E_MOCKS__ = {
            invoke: async (command) => {
                switch (command) {
                    case "__dialog_open_directory__":
                        return "/mock/workspace";
                    case "start_scan":
                        return { scanHandle: "mock-scan-1" };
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

test("the default Ctrl+Enter shortcut starts a scan once a folder is selected", async ({
    page,
}) => {
    await page.goto("/");
    await page.getByText("Drop a folder here or Browse").click();
    await expect(page.getByText("/mock/workspace")).toBeVisible();

    await page.keyboard.press("Control+Enter");

    await expect(page).toHaveURL(/#\/scanner/);
});

test("rebinding the start-scan shortcut makes the old combo inert and the new one work", async ({
    page,
}) => {
    await page.goto("/#/settings");

    const startScanRow = page.getByText("Start scan").locator("..");
    await startScanRow.getByRole("button", { name: "Change" }).click();
    await page.keyboard.press("Control+Alt+S");
    await expect(startScanRow.getByText("Ctrl+Alt+S")).toBeVisible();

    await page.goto("/");
    await page.getByText("Drop a folder here or Browse").click();
    await expect(page.getByText("/mock/workspace")).toBeVisible();

    // The old default no longer does anything.
    await page.keyboard.press("Control+Enter");
    await expect(page).not.toHaveURL(/#\/scanner/);

    // The newly bound combo does.
    await page.keyboard.press("Control+Alt+S");
    await expect(page).toHaveURL(/#\/scanner/);
});
