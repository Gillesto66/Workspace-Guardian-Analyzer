import { expect, test } from "@playwright/test";

/**
 * V3 Axe 3 (docs/11-roadmap-v3.md Phase 4) : le tutoriel s'affiche au tout premier lancement, jamais
 * bloquant (Passer/Échap ferme sans casser le reste de l'app), et reste rejouable depuis le bouton Help.
 * Chaque contexte de navigateur Playwright démarre avec un `localStorage` vide — c'est donc, par
 * construction, un "premier lancement" pour chaque test de ce fichier, sans setup supplémentaire.
 */

test.beforeEach(async ({ page }) => {
    await page.addInitScript(() => {
        window.__E2E_MOCKS__ = {
            invoke: async () => null,
            listen: () => () => {},
            // Seul ce spec teste le vrai comportement de premier lancement — tous les autres restent
            // supprimés par défaut (voir stores/onboardingStore.ts) pour ne jamais bloquer leurs clics.
            showOnboarding: true,
        };
    });
});

test("the tutorial opens automatically on first launch and can be skipped", async ({ page }) => {
    await page.goto("/");

    await expect(page.getByText("Step 1 of 11")).toBeVisible();
    await expect(page.getByText("The Dashboard")).toBeVisible();

    await page.getByRole("button", { name: "Skip" }).click();
    await expect(page.getByText("Step 1 of 11")).toHaveCount(0);

    // Le reste de l'application reste pleinement utilisable après un tutoriel passé (jamais bloquant).
    await expect(page.getByText("Drop a folder here or Browse")).toBeVisible();
});

test("the tutorial never reopens automatically once dismissed, but replays from Help", async ({
    page,
}) => {
    await page.goto("/");
    await page.getByRole("button", { name: "Skip" }).click();

    await page.reload();
    await expect(page.getByText("Step 1 of 11")).toHaveCount(0);

    await page.getByRole("button", { name: "Help" }).click();
    await expect(page.getByText("Step 1 of 11")).toBeVisible();
});

test("Next/Back move through steps and Finish closes on the last one", async ({ page }) => {
    await page.goto("/");

    await page.getByRole("button", { name: "Next" }).click();
    await expect(page.getByText("Step 2 of 11")).toBeVisible();

    await page.getByRole("button", { name: "Back" }).click();
    await expect(page.getByText("Step 1 of 11")).toBeVisible();

    for (let step = 1; step < 11; step += 1) {
        await page.getByRole("button", { name: "Next" }).click();
    }
    await expect(page.getByText("Step 11 of 11")).toBeVisible();
    await page.getByRole("button", { name: "Finish" }).click();
    await expect(page.getByText("Step 11 of 11")).toHaveCount(0);
});
