import { expect, test } from "@playwright/test";

/**
 * Parcours critique (docs/07-tests-acceptation.md §5, docs/adr/0007) : lancer un scan → voir la
 * progression → voir des candidats classés → filtrer → ajouter un favori → ajouter une exclusion →
 * simuler une suppression en dry-run. Le backend Tauri est mocké via `window.__E2E_MOCKS__` (voir
 * `src/lib/tauriClient.ts`/`src/lib/dialogClient.ts`) : ce test tourne contre le frontend seul.
 */

const FAKE_CANDIDATE = {
    id: "cand-1",
    path: "/mock/workspace/node_modules",
    kind: "directory",
    size: 204_800_000,
    origin: {
        EcosystemRule: {
            ecosystem_id: "nodejs",
            trigger_file: "/mock/workspace/package.json",
            rule_target_id: "node_modules",
        },
    },
    risk: "safe",
    confidence: 1.0,
    category: "dependencies",
    last_modified: { secs_since_epoch: 1_700_000_000, nanos_since_epoch: 0 },
    description: "Dépendances installées, régénérables via npm/yarn/pnpm install",
    is_excluded_permanently: false,
    is_favorite: false,
};

const FAKE_SESSION = {
    id: "session-1",
    roots: ["/mock/workspace"],
    started_at: "2024-01-01T08:00:00Z",
    finished_at: "2024-01-01T08:00:05Z",
    status: "Completed",
    stats: {
        files_scanned: 1200,
        directories_scanned: 340,
        bytes_scanned: 512_000_000,
        candidates_found: 1,
        reclaimable_bytes: 204_800_000,
        errors: 0,
        permission_denied: 0,
        symlinks_skipped: 0,
        network_paths_detected: 0,
        duration: { secs: 5, nanos: 0 },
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

test.beforeEach(async ({ page }) => {
    await page.addInitScript(
        ({ candidate, session }) => {
            let favorites: string[] = [];
            let exclusions: string[] = [];
            const listeners = new Map<string, Set<(payload: unknown) => void>>();

            function emit(event: string, payload: unknown) {
                listeners.get(event)?.forEach((handler) => handler(payload));
            }

            window.__E2E_MOCKS__ = {
                invoke: async (command, args) => {
                    const request = (args as { request?: Record<string, unknown> } | undefined)
                        ?.request;
                    switch (command) {
                        case "__dialog_open_directory__":
                            return "/mock/workspace";
                        case "start_scan": {
                            const scanHandle = "mock-scan-1";
                            setTimeout(() => {
                                emit(`scan://progress/${scanHandle}`, [
                                    { Started: { session_id: session.id, roots: session.roots } },
                                    { CandidateFound: candidate },
                                    { Completed: session.stats },
                                ]);
                                emit(`scan://result/${scanHandle}`, {
                                    session,
                                    top_candidates: [candidate],
                                });
                            }, 50);
                            return { scanHandle };
                        }
                        case "cancel_scan":
                            return null;
                        case "list_favorites":
                            return favorites;
                        case "add_favorite":
                            favorites = [
                                ...new Set([...favorites, (args as { path: string }).path]),
                            ];
                            return favorites;
                        case "remove_favorite":
                            favorites = favorites.filter(
                                (p) => p !== (args as { path: string }).path,
                            );
                            return favorites;
                        case "list_exclusions":
                            return exclusions;
                        case "add_exclusion":
                            exclusions = [
                                ...new Set([...exclusions, (args as { path: string }).path]),
                            ];
                            return exclusions;
                        case "remove_exclusion":
                            exclusions = exclusions.filter(
                                (p) => p !== (args as { path: string }).path,
                            );
                            return exclusions;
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
        { candidate: FAKE_CANDIDATE, session: FAKE_SESSION },
    );
});

test("scan a workspace, review results, favorite/exclude, and simulate a dry-run cleanup", async ({
    page,
}) => {
    await page.goto("/");

    await page.getByText("Drop a folder here or Browse").click();
    await expect(page.getByText("/mock/workspace")).toBeVisible();

    await page.getByRole("button", { name: "Start Scan" }).click();
    await expect(page).toHaveURL(/#\/scanner/);

    await expect(page.getByRole("button", { name: "View Results" })).toBeVisible({
        timeout: 10_000,
    });
    await page.getByRole("button", { name: "View Results" }).click();
    await expect(page).toHaveURL(/#\/results/);

    await expect(page.getByText("/mock/workspace/node_modules")).toBeVisible();

    const search = page.getByPlaceholder("Search files…");
    await search.fill("node_modules");
    await expect(page.getByText("/mock/workspace/node_modules")).toBeVisible();
    await search.fill("nothing-matches-this");
    await expect(page.getByText("/mock/workspace/node_modules")).toHaveCount(0);
    await search.fill("");

    await page.getByRole("button", { name: "Toggle favorite" }).click();
    await page.getByRole("button", { name: "Toggle permanent exclusion" }).click();

    await page.getByRole("checkbox").first().click();
    await page.getByRole("button", { name: /Delete Selected/ }).click();

    await expect(page.getByText("Ready to clean up")).toBeVisible();
    await page.getByText("Dry run (simulate only, no real deletion)").click();
    await page.getByRole("button", { name: "Delete Artifacts" }).click();

    await expect(page.getByText("Simulation complete")).toBeVisible();
    await page.getByRole("button", { name: "Done" }).click();
});
