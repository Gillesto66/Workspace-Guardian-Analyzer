import { expect, test } from "@playwright/test";

/**
 * V3 mode System Plus (docs/adr/0015, docs/11-roadmap-v3.md Phase 6) : jamais de scan implicite au
 * chargement de l'écran, un résidu se sélectionne et se supprime via le même pipeline que le mode
 * Developer (`CleanupConfirmationDialog`).
 */

const RESIDUE_CANDIDATE = {
    id: "residue-1",
    path: "/mock/AppData/Local/GhostApp",
    kind: "directory",
    size: 52_428_800,
    origin: {
        SystemResidue: {
            associated_app_name: "GhostApp",
            evidence:
                "Aucune des 40 applications installées recensées ne correspond à « GhostApp »",
        },
    },
    risk: "review-recommended",
    confidence: 0.6,
    category: "app-residue",
    last_modified: { secs_since_epoch: 1_690_000_000, nanos_since_epoch: 0 },
    description:
        "Résidu potentiel : dossier « GhostApp » sans application installée correspondante",
    is_excluded_permanently: false,
    is_favorite: false,
};

test.beforeEach(async ({ page }) => {
    await page.addInitScript(
        ({ residue }) => {
            window.__E2E_MOCKS__ = {
                invoke: async (command, args) => {
                    const request = (args as { request?: Record<string, unknown> } | undefined)
                        ?.request;
                    switch (command) {
                        case "scan_system_residues":
                            return [residue];
                        case "list_favorites":
                        case "list_exclusions":
                        case "list_history":
                            return [];
                        case "get_deletion_behavior":
                            return "move-to-trash";
                        case "execute_cleanup": {
                            const items =
                                (request?.items as Array<{
                                    path: string;
                                    size: number;
                                    origin: unknown;
                                }>) ?? [];
                            return {
                                id: "history-1",
                                session_id: request?.sessionId,
                                executed_at: new Date().toISOString(),
                                dry_run: request?.dryRun,
                                items: items.map((item) => ({
                                    path: item.path,
                                    size: item.size,
                                    origin: item.origin,
                                    outcome: "MovedToTrash",
                                })),
                                total_reclaimed: items.reduce((sum, item) => sum + item.size, 0),
                                disk_usage_before: items.reduce((sum, item) => sum + item.size, 0),
                                disk_usage_after: null,
                            };
                        }
                        default:
                            return null;
                    }
                },
                listen: () => () => {},
            };
        },
        { residue: RESIDUE_CANDIDATE },
    );
});

test("System Plus never scans on load, then lists and deletes a residue on demand", async ({
    page,
}) => {
    await page.goto("/#/system-plus");

    await expect(
        page.getByText('Press "Scan for Residues" to look for leftover application data'),
    ).toBeVisible();
    await expect(page.getByText("/mock/AppData/Local/GhostApp")).toHaveCount(0);

    await page.getByRole("button", { name: "Scan for Residues" }).click();
    await expect(page.getByText("/mock/AppData/Local/GhostApp")).toBeVisible();
    // Scopé à la classe du span de libellé du badge (`RiskBadge`) : le filtre de risque (FiltersBar) a
    // lui aussi une `<option>` "Review Recommended" dans son arbre d'accessibilité — texte strictement
    // identique, `exact: true` seul ne suffirait pas. Un simple `locator("span", ...)` ne suffirait pas
    // non plus : le span englobant du badge contient aussi ce texte (via son span enfant).
    await expect(
        page.locator("span.font-label-caps", { hasText: "Review Recommended" }),
    ).toBeVisible();

    await page.getByRole("checkbox").first().click();
    await page.getByRole("button", { name: /Delete Selected/ }).click();

    // Risque "review-recommended" : revue individuelle obligatoire avant l'écran de confirmation.
    await expect(page.getByText("Individual review required")).toBeVisible();
    await page.getByRole("checkbox").first().click();
    await page.getByRole("button", { name: "Continue" }).click();

    await expect(page.getByText("Ready to clean up")).toBeVisible();
    await page.getByRole("button", { name: "Delete Artifacts" }).click();
    await expect(page.getByText("Cleanup complete")).toBeVisible();
});
