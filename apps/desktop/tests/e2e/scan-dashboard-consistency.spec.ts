import { expect, test } from "@playwright/test";

/**
 * Régression V3 Axe 1.2 (docs/11-roadmap-v3.md Phase 2) : le Dashboard (route `/`, `ScanPage`) ne doit
 * jamais afficher les statistiques d'un scan précédent sous le chemin d'un dossier nouvellement
 * sélectionné. Avant correction, `outcome`/`status` (état global, `useScanStore`) restaient affichés dès
 * qu'un scan avait complété une fois, même après avoir choisi un tout autre dossier sans relancer de scan.
 */

function fakeSession(root: string, reclaimableBytes: number) {
    return {
        id: `session-${root}`,
        roots: [root],
        started_at: "2024-01-01T08:00:00Z",
        finished_at: "2024-01-01T08:00:05Z",
        status: "Completed",
        stats: {
            files_scanned: 100,
            directories_scanned: 10,
            bytes_scanned: reclaimableBytes * 2,
            candidates_found: 1,
            reclaimable_bytes: reclaimableBytes,
            errors: 0,
            permission_denied: 0,
            symlinks_skipped: 0,
            network_paths_detected: 0,
            duration: { secs: 1, nanos: 0 },
        },
        checkpoints: [],
        options: {
            follow_symlinks: false,
            respect_gitignore: false,
            include_network_paths: false,
            max_parallelism: null,
            permanent_exclusions: [],
            dry_run: false,
        },
    };
}

const WORKSPACE_A = "/mock/workspace-a";
const WORKSPACE_B = "/mock/workspace-b";
const SESSION_A = fakeSession(WORKSPACE_A, 111_111_111);

test.beforeEach(async ({ page }) => {
    await page.addInitScript(
        ({ workspaceA, workspaceB, sessionA }) => {
            let browseCallCount = 0;
            const listeners = new Map<string, Set<(payload: unknown) => void>>();

            function emit(event: string, payload: unknown) {
                listeners.get(event)?.forEach((handler) => handler(payload));
            }

            window.__E2E_MOCKS__ = {
                invoke: async (command) => {
                    switch (command) {
                        case "__dialog_open_directory__":
                            browseCallCount += 1;
                            // Premier clic Browse -> workspace A, tout clic suivant -> workspace B — simule
                            // l'utilisateur qui change de dossier après un premier scan terminé.
                            return browseCallCount === 1 ? workspaceA : workspaceB;
                        case "start_scan": {
                            const scanHandle = "mock-scan-a";
                            setTimeout(() => {
                                emit(`scan://progress/${scanHandle}`, [
                                    {
                                        Started: {
                                            session_id: sessionA.id,
                                            roots: sessionA.roots,
                                        },
                                    },
                                    { Completed: sessionA.stats },
                                ]);
                                emit(`scan://result/${scanHandle}`, {
                                    session: sessionA,
                                    top_candidates: [],
                                });
                            }, 50);
                            return { scanHandle };
                        }
                        case "cancel_scan":
                            return null;
                        case "list_favorites":
                            return [];
                        case "list_exclusions":
                            return [];
                        case "list_history":
                            return [];
                        default:
                            return null;
                    }
                },
                listen: (event, handler) => {
                    if (!listeners.has(event)) listeners.set(event, new Set());
                    listeners.get(event)!.add(handler);
                    return () => listeners.get(event)?.delete(handler);
                },
            };
        },
        { workspaceA: WORKSPACE_A, workspaceB: WORKSPACE_B, sessionA: SESSION_A },
    );
});

test("selecting a new folder after a completed scan never shows the previous folder's stats", async ({
    page,
}) => {
    await page.goto("/");

    await page.getByText("Drop a folder here or Browse").click();
    await expect(page.getByText(WORKSPACE_A)).toBeVisible();

    // `handleStartScan` navigue vers /scanner (docs/03-arborescence.md) — le Dashboard n'affiche donc les
    // statistiques qu'une fois qu'on y revient, jamais pendant que le scan est en cours sur cet autre écran.
    await page.getByRole("button", { name: "Start Scan" }).click();
    await expect(page).toHaveURL(/#\/scanner/);
    await expect(page.getByRole("button", { name: "View Results" })).toBeVisible({
        timeout: 10_000,
    });

    await page.getByRole("link", { name: /Dashboard/ }).click();
    await expect(page).toHaveURL(/#\/$/);
    await expect(page.getByText("Last Scan — Reclaimable Space")).toBeVisible();

    // Change de dossier sans relancer de scan : les stats de A ne doivent jamais rester affichées sous B.
    await page.getByText("Drop a folder here or Browse").click();
    await expect(page.getByText(WORKSPACE_B)).toBeVisible();

    await expect(page.getByText("Ready to analyze")).toBeVisible();
    await expect(page.getByText("Last Scan — Reclaimable Space")).toHaveCount(0);
});
