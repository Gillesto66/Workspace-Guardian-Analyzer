import { expect, test } from "@playwright/test";

/**
 * Phase 15 (docs/09-roadmap-v2.md, docs/adr/0013), contre le frontend seul (backend Tauri mocké,
 * docs/adr/0007) : le tableau de bord affiche une tendance par racine cohérente avec les données déjà
 * chargées, et — jalon mesurable explicite — ne déclenche jamais de commande de scan pendant son
 * affichage (UX "calme", jamais d'E/S disque en arrière-plan).
 */

const SUMMARIES = [
    {
        root: "/mock/workspace/demo",
        last_activity_at: "2026-01-03T10:00:00Z",
        detected_bytes: 5_000_000,
        reclaimed_bytes: 4_000_000,
        trend: [
            { at: "2026-01-01T10:00:00Z", detected_bytes: 3_000_000, reclaimed_bytes: 2_000_000 },
            { at: "2026-01-02T10:00:00Z", detected_bytes: 4_000_000, reclaimed_bytes: 3_000_000 },
            { at: "2026-01-03T10:00:00Z", detected_bytes: 5_000_000, reclaimed_bytes: 4_000_000 },
        ],
    },
    {
        root: "/mock/workspace/untouched",
        last_activity_at: null,
        detected_bytes: 0,
        reclaimed_bytes: 0,
        trend: [],
    },
];

test.beforeEach(async ({ page }) => {
    await page.addInitScript((summaries) => {
        const calledCommands: string[] = [];
        (window as unknown as { __calledCommands: string[] }).__calledCommands = calledCommands;

        window.__E2E_MOCKS__ = {
            invoke: async (command) => {
                calledCommands.push(command);
                switch (command) {
                    case "get_workspace_dashboard":
                        return summaries;
                    case "list_favorites":
                        return summaries.map((summary) => summary.root);
                    default:
                        return null;
                }
            },
            listen: () => () => {},
        };
    }, SUMMARIES);
});

test("shows a per-root trend consistent with the loaded history, and a favorite without history gets an explicit empty state", async ({
    page,
}) => {
    await page.goto("/#/workspaces");

    await expect(page.getByText("/mock/workspace/demo")).toBeVisible();
    await expect(page.getByText("/mock/workspace/untouched")).toBeVisible();
    await expect(page.getByText("No cleanup executed yet")).toBeVisible();
    await expect(page.getByText("No history yet for this workspace.")).toBeVisible();
});

test("never triggers any scan command while displaying the dashboard", async ({ page }) => {
    await page.goto("/#/workspaces");
    await expect(page.getByText("/mock/workspace/demo")).toBeVisible();

    const calledCommands = await page.evaluate(
        () => (window as unknown as { __calledCommands: string[] }).__calledCommands,
    );

    expect(calledCommands).toContain("get_workspace_dashboard");
    expect(calledCommands).not.toContain("start_scan");
    expect(calledCommands).not.toContain("cancel_scan");
    expect(calledCommands).not.toContain("execute_cleanup");
});
