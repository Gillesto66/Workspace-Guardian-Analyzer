import { expect, test } from "@playwright/test";
import type { Page } from "@playwright/test";

/**
 * V3 Axe 1.1 (docs/11-roadmap-v3.md Phase 2) : sélection globale "Safe" — jamais Review Recommended /
 * Advanced / High Risk. Le backend Tauri est mocké via `window.__E2E_MOCKS__`, même pattern que
 * `critical-path.spec.ts`.
 */

const SAFE_CANDIDATE = {
    id: "cand-safe",
    path: "/mock/workspace/node_modules",
    kind: "directory",
    size: 200_000_000,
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

const REVIEW_RECOMMENDED_CANDIDATE = {
    id: "cand-review",
    path: "/mock/workspace/dist",
    kind: "directory",
    size: 10_000_000,
    origin: {
        EcosystemRule: {
            ecosystem_id: "nodejs",
            trigger_file: "/mock/workspace/package.json",
            rule_target_id: "dist",
        },
    },
    risk: "review-recommended",
    confidence: 0.6,
    category: "build-cache",
    last_modified: { secs_since_epoch: 1_690_000_000, nanos_since_epoch: 0 },
    description: "Répertoire de build — vérifier avant suppression",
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
        candidates_found: 2,
        reclaimable_bytes: 210_000_000,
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
        ({ safe, review, session }) => {
            const listeners = new Map<string, Set<(payload: unknown) => void>>();
            function emit(event: string, payload: unknown) {
                listeners.get(event)?.forEach((handler) => handler(payload));
            }
            window.__E2E_MOCKS__ = {
                invoke: async (command) => {
                    switch (command) {
                        case "__dialog_open_directory__":
                            return "/mock/workspace";
                        case "start_scan": {
                            const scanHandle = "mock-scan-1";
                            setTimeout(() => {
                                emit(`scan://progress/${scanHandle}`, [
                                    { Started: { session_id: session.id, roots: session.roots } },
                                    { CandidateFound: safe },
                                    { CandidateFound: review },
                                    { Completed: session.stats },
                                ]);
                                emit(`scan://result/${scanHandle}`, {
                                    session,
                                    top_candidates: [safe, review],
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
        { safe: SAFE_CANDIDATE, review: REVIEW_RECOMMENDED_CANDIDATE, session: FAKE_SESSION },
    );
});

async function scanAndOpenResults(page: Page) {
    await page.goto("/");
    await page.getByText("Drop a folder here or Browse").click();
    await page.getByRole("button", { name: "Start Scan" }).click();
    await expect(page).toHaveURL(/#\/scanner/);
    await expect(page.getByRole("button", { name: "View Results" })).toBeVisible({
        timeout: 10_000,
    });
    await page.getByRole("button", { name: "View Results" }).click();
    await expect(page).toHaveURL(/#\/results/);
}

test("Select Safe checks only the Safe candidate, never Review Recommended", async ({ page }) => {
    await scanAndOpenResults(page);

    const safeCheckbox = page.getByRole("checkbox", {
        name: "Select /mock/workspace/node_modules",
    });
    const reviewCheckbox = page.getByRole("checkbox", { name: "Select /mock/workspace/dist" });

    // `exact: true` : sans lui, "Select Safe" matche aussi (sous-chaîne, insensible à la casse) le bouton
    // "Deselect Safe".
    await page.getByRole("button", { name: "Select Safe", exact: true }).click();

    await expect(safeCheckbox).toBeChecked();
    await expect(reviewCheckbox).not.toBeChecked();
    // 200_000_000 bytes via `formatBytes` (base 1024, unités FR, voir lib/formatters.ts) — prouve que
    // seule la taille du candidat Safe entre dans le total sélectionné, pas celle du Review Recommended.
    await expect(
        page.getByRole("button", { name: /Delete Selected \(190\.73 Mo\)/ }),
    ).toBeVisible();
});

test("Select All checks every visible candidate, Deselect All clears them", async ({ page }) => {
    await scanAndOpenResults(page);

    const safeCheckbox = page.getByRole("checkbox", {
        name: "Select /mock/workspace/node_modules",
    });
    const reviewCheckbox = page.getByRole("checkbox", { name: "Select /mock/workspace/dist" });

    // `exact: true` : même raison que "Select Safe" ci-dessus, avec "Deselect All".
    await page.getByRole("button", { name: "Select All", exact: true }).click();
    await expect(safeCheckbox).toBeChecked();
    await expect(reviewCheckbox).toBeChecked();

    await page.getByRole("button", { name: "Deselect All" }).click();
    await expect(safeCheckbox).not.toBeChecked();
    await expect(reviewCheckbox).not.toBeChecked();
});
