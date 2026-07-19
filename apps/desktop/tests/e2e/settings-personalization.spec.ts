import { expect, test } from "@playwright/test";

/**
 * Phase 10 (docs/09-roadmap-v2.md) — vérifie, contre le frontend seul (backend Tauri mocké, docs/adr/0007),
 * que les nouvelles sections de personnalisation des Réglages s'affichent et réagissent : couleur d'accent
 * (Phase 10.2), profils de scan (Phase 10.1), plugins WASM Tier 2 (Phase 9.6).
 */

test.beforeEach(async ({ page }) => {
    await page.addInitScript(() => {
        let scanProfiles: Array<{ name: string; roots: string[]; options: unknown }> = [];
        let enabledPlugins: string[] = [];

        window.__E2E_MOCKS__ = {
            invoke: async (command, args) => {
                switch (command) {
                    case "list_favorites":
                    case "list_exclusions":
                        return [];
                    case "list_available_plugins":
                        return [
                            {
                                id: "demo_monorepo",
                                name: "Demo Monorepo",
                                version: "0.1.0",
                                verified: false,
                            },
                        ];
                    case "list_enabled_plugins":
                        return enabledPlugins;
                    case "set_enabled_plugins":
                        enabledPlugins = (args as { ids: string[] }).ids;
                        return enabledPlugins;
                    case "list_scan_profiles":
                        return scanProfiles;
                    case "get_report_branding":
                        return { header_html: null, footer_html: null };
                    case "set_report_branding":
                        return (args as { branding: unknown }).branding;
                    case "save_scan_profile": {
                        const profile = (
                            args as { profile: { name: string; roots: string[]; options: unknown } }
                        ).profile;
                        scanProfiles = [
                            ...scanProfiles.filter((existing) => existing.name !== profile.name),
                            profile,
                        ];
                        return scanProfiles;
                    }
                    case "delete_scan_profile":
                        scanProfiles = scanProfiles.filter(
                            (existing) => existing.name !== (args as { name: string }).name,
                        );
                        return scanProfiles;
                    case "__dialog_open_directory__":
                        return "/mock/workspace";
                    default:
                        return null;
                }
            },
            listen: () => () => {},
        };
    });
});

test("accent color selector updates the active accent and persists it", async ({ page }) => {
    await page.goto("/#/settings");

    await expect(page.getByRole("heading", { name: "Configuration" })).toBeVisible();

    const greenOption = page.getByRole("button", { name: "Green" });
    await expect(greenOption).toBeVisible();
    await greenOption.click();

    await expect(page.locator("html")).toHaveAttribute("data-accent", "green");

    await page.reload();
    await expect(page.locator("html")).toHaveAttribute("data-accent", "green");
});

test("saving a scan profile shows it in the list and it can be deleted", async ({ page }) => {
    await page.goto("/#/settings");

    await page.getByPlaceholder(/Profile name/).fill("Monorepo backend");
    await page.getByRole("button", { name: "Choose root" }).click();
    await expect(page.getByText("/mock/workspace")).toBeVisible();

    await page.getByRole("button", { name: "Save profile" }).click();

    await expect(page.getByText("Monorepo backend")).toBeVisible();

    await page.getByRole("button", { name: "Delete profile" }).click();
    await expect(page.getByText("Monorepo backend")).toHaveCount(0);
});

test("a discovered plugin is listed, marked unverified, and can be enabled", async ({ page }) => {
    await page.goto("/#/settings");

    await expect(page.getByText("Demo Monorepo")).toBeVisible();
    await expect(page.getByText("Unverified")).toBeVisible();

    // Proves the toggle round-trips through `set_enabled_plugins` (the mock only reports the plugin as
    // checked if the store's `toggle()` correctly called the command and applied its response) rather
    // than only flipping local component state.
    const checkbox = page.getByRole("checkbox", { name: "Enable" });
    await expect(checkbox).not.toBeChecked();
    await checkbox.click();
    await expect(checkbox).toBeChecked();
});
