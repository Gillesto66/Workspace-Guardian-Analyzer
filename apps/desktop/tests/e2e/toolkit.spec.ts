import { expect, test, type Page } from "@playwright/test";

import fixtures from "./fixtures/toolkit.json" with { type: "json" };

/**
 * Boîte à outils PC (docs/adr/0017). Les fixtures sont des sorties JSON réelles de la CLI (`wg health
 * --json`, `wg free --dev --json`…) relevées sur un poste Windows 11 puis anonymisées : le frontend est
 * testé contre la forme exacte produite par le moteur. `WG_SHOTS=<dossier>` enregistre en plus des
 * captures d'écran de chaque vue (vérification visuelle).
 */

type Invocation = { command: string; args: Record<string, unknown> | undefined };

async function mockBackend(page: Page) {
    await page.addInitScript((data) => {
        window.localStorage.setItem("workspace-guardian.locale", "fr");
        const calls: Invocation[] = [];
        (window as unknown as { __calls: Invocation[] }).__calls = calls;
        window.__E2E_MOCKS__ = {
            invoke: async (command, args) => {
                calls.push({ command, args });
                const pack = (args as { pack?: string } | undefined)?.pack ?? null;
                switch (command) {
                    case "toolkit_check_health":
                        return data.health;
                    case "toolkit_preview_space":
                        return (args as { includeDeveloperCaches: boolean }).includeDeveloperCaches
                            ? data.space
                            : data.space.filter((target) => target.category !== "developer-cache");
                    case "toolkit_free_space":
                        return (args as { targetIds: string[] }).targetIds.map((id) => ({
                            target_id: id,
                            freed_bytes:
                                data.space.find((target) => target.id === id)?.size_bytes ?? 0,
                            deleted_files: 10,
                            skipped_files: 2,
                            success: true,
                            message: null,
                        }));
                    case "toolkit_list_tweaks":
                        return data.tweaks.filter((tweak) => pack === null || tweak.pack === pack);
                    case "toolkit_list_maintenance":
                        return data.maintenance.filter(
                            (action) => pack === null || action.pack === pack,
                        );
                    case "toolkit_list_startup":
                        return data.startup;
                    case "toolkit_list_services":
                        return data.services;
                    case "toolkit_list_apps":
                        return data.apps;
                    case "toolkit_journal":
                        return data.journal;
                    case "toolkit_apply_tweaks":
                    case "toolkit_apply_recommended":
                        return [];
                    case "list_favorites":
                    case "list_exclusions":
                    case "list_history":
                        return [];
                    default:
                        return null;
                }
            },
            listen: () => () => {},
        };
    }, fixtures);
}

async function calls(page: Page): Promise<Invocation[]> {
    return page.evaluate(() => (window as unknown as { __calls: Invocation[] }).__calls);
}

async function shot(page: Page, name: string) {
    const directory = process.env.WG_SHOTS;
    if (directory) {
        await page.waitForTimeout(1300);
        await page.screenshot({ path: `${directory}/${name}.png`, fullPage: true });
    }
}

test.beforeEach(async ({ page }) => {
    await mockBackend(page);
});

test("le tableau de bord vérifie l'état du PC sur demande seulement", async ({ page }) => {
    await page.goto("/");
    const strip = page.getByTestId("pc-status-strip");
    await expect(strip).toBeVisible();
    expect((await calls(page)).some((call) => call.command === "toolkit_check_health")).toBe(false);

    await strip.getByRole("button", { name: "Vérifier maintenant" }).click();
    await expect(strip.getByRole("img", { name: "Score de santé" })).toContainText(
        String(fixtures.health.score),
    );
    await shot(page, "01-dashboard");
});

test("le hub « Mon PC » expose les sept packs", async ({ page }) => {
    await page.goto("/#/toolkit");
    await expect(page.locator('[data-testid^="pack-"]')).toHaveCount(7);
    await shot(page, "02-mon-pc");
});

test("la présentation santé défile et propose les corrections", async ({ page }) => {
    await page.goto("/#/toolkit/health");
    await page.getByRole("button", { name: "Vérifier l'état de mon PC" }).first().click();
    await expect(page.getByText(fixtures.health.snapshot.os_name).first()).toBeVisible();
    await shot(page, "03-sante");

    await page.getByRole("button", { name: "Lancer la présentation" }).click();
    const deck = page.getByRole("dialog");
    await expect(deck.getByText("1 / 5")).toBeVisible();
    await shot(page, "04-presentation-1");
    await page.keyboard.press("ArrowRight");
    await expect(deck.getByText("2 / 5")).toBeVisible();
    await shot(page, "05-presentation-2");
    await deck.getByRole("button", { name: "Recommandations" }).click();
    await expect(deck.getByText("5 / 5")).toBeVisible();
    await shot(page, "06-presentation-5");
    await page.keyboard.press("Escape");
    await expect(deck).toBeHidden();
});

test("libérer de l'espace ne vide que les cibles sûres pré-cochées, après une confirmation", async ({
    page,
}) => {
    await page.goto("/#/toolkit/free-space");
    await expect(page.getByText("Fichiers temporaires").first()).toBeVisible();
    await shot(page, "07-liberer");

    await page
        .getByRole("button", { name: /Libérer [0-9]/ })
        .first()
        .click();
    await page.getByRole("button", { name: "Libérer maintenant" }).click();
    await expect(page.getByRole("status")).toContainText("libérés");

    const freeCall = (await calls(page)).find((call) => call.command === "toolkit_free_space");
    const requested = (freeCall?.args as { targetIds: string[] }).targetIds;
    const safe = fixtures.space
        .filter(
            (target) =>
                target.risk === "safe" &&
                target.size_bytes > 0 &&
                target.category !== "developer-cache",
        )
        .map((target) => target.id);
    expect(requested.sort()).toEqual(safe.sort());
    await shot(page, "08-liberer-resultat");
});

test("un pack applique ses réglages recommandés en un clic", async ({ page }) => {
    await page.goto("/#/toolkit/pack/privacy");
    await page.getByRole("button", { name: /Appliquer les réglages recommandés/ }).click();
    expect((await calls(page)).some((call) => call.command === "toolkit_apply_recommended")).toBe(
        true,
    );
    await page.getByRole("button", { name: "Voir les détails" }).first().click();
    await shot(page, "09-vie-privee");

    await page.goto("/#/toolkit/pack/repair");
    await expect(page.getByText("Réparer les fichiers système")).toBeVisible();
    await shot(page, "10-reparer");
});

test("gérer mes applications : applications, démarrage, services", async ({ page }) => {
    await page.goto("/#/toolkit/apps");
    await expect(page.getByText(fixtures.apps[0].name)).toBeVisible();
    await shot(page, "11-applications");
    await page.getByRole("tab", { name: "Démarrage" }).click();
    await expect(page.getByText(fixtures.startup[0].name)).toBeVisible();
    await shot(page, "12-demarrage");
    await page.getByRole("tab", { name: "Services" }).click();
    await expect(page.getByText(fixtures.services[0].display_name)).toBeVisible();
    await shot(page, "13-services");
});

test.describe("mobile", () => {
    test.use({ viewport: { width: 360, height: 780 } });

    test("le hub reste lisible en 360 px", async ({ page }) => {
        await page.goto("/#/toolkit");
        await expect(page.locator('[data-testid^="pack-"]')).toHaveCount(7);
        await shot(page, "14-mon-pc-360");
    });
});
