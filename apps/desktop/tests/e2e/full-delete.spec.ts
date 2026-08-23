import { expect, test } from "@playwright/test";

/**
 * V3 Axe 4 (docs/11-roadmap-v3.md Phase 5) : quand la préférence globale est "Ask Every Time", l'écran de
 * confirmation propose explicitement Trash vs Permanent, et choisir Permanent exige la case de
 * confirmation dédiée avant que le bouton ne s'active — jamais un simple bouton ambigu (mission V3 §6).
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
            let deletionBehavior = "ask-every-time";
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
                        case "list_exclusions":
                        case "list_history":
                            return [];
                        case "get_deletion_behavior":
                            return deletionBehavior;
                        case "set_deletion_behavior":
                            deletionBehavior = (args as { behavior: string }).behavior;
                            return deletionBehavior;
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
                                    outcome:
                                        request?.deletionStrategy === "permanent-delete"
                                            ? "DeletedPermanently"
                                            : "MovedToTrash",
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

async function scanAndOpenResults(page: import("@playwright/test").Page) {
    await page.goto("/");
    await page.getByText("Drop a folder here or Browse").click();
    await page.getByRole("button", { name: "Start Scan" }).click();
    await expect(page.getByRole("button", { name: "View Results" })).toBeVisible({
        timeout: 10_000,
    });
    await page.getByRole("button", { name: "View Results" }).click();
    await expect(page).toHaveURL(/#\/results/);
}

test("Ask Every Time shows an explicit Trash/Permanent choice, Permanent requires acknowledgement", async ({
    page,
}) => {
    await scanAndOpenResults(page);

    await page.getByRole("checkbox").first().click();
    await page.getByRole("button", { name: /Delete Selected/ }).click();

    await expect(page.getByText("Ready to clean up")).toBeVisible();
    await expect(page.getByText("Move to Trash (recoverable)")).toBeVisible();

    const methodButton = page.getByRole("button", { name: "Delete Permanently" });
    const confirmButton = page.getByRole("button", { name: "Confirm Permanent Deletion" });

    await expect(methodButton).toBeVisible();
    await methodButton.click();
    // `exact: true` : sans lui, la correspondance par défaut (insensible à la casse, sous-chaîne) matche
    // aussi le bouton "Confirm Permanent Deletion" juste en dessous.
    await expect(page.getByText("Confirm permanent deletion", { exact: true })).toBeVisible();
    await expect(confirmButton).toBeDisabled();

    await page.getByText("I understand this is irreversible").click();
    await expect(confirmButton).toBeEnabled();

    await confirmButton.click();
    await expect(page.getByText("Cleanup complete")).toBeVisible();
    await expect(page.getByText("DeletedPermanently")).toBeVisible();
});
