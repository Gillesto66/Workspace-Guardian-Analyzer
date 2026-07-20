import { expect, test } from "@playwright/test";

/**
 * Phase 14 (docs/09-roadmap-v2.md, docs/adr/0012), contre le frontend seul (backend Tauri mocké,
 * docs/adr/0007) : "Localiser dans la corbeille" n'apparaît que pour un élément dont l'issue est
 * `MovedToTrash`, jamais pour `DeletedPermanently`/`Failed`/`SkippedStateChanged` — un test de rendu
 * conditionnel du composant, exactement le jalon mesurable de cette phase.
 */

const HISTORY_ENTRY = {
    id: "entry-1",
    session_id: "session-1",
    executed_at: "2026-01-01T08:00:00Z",
    dry_run: false,
    items: [
        {
            path: "/mock/workspace/moved.bin",
            size: 1024,
            origin: "RawSizeAggregate",
            outcome: "MovedToTrash",
        },
        {
            path: "/mock/workspace/deleted.bin",
            size: 2048,
            origin: "RawSizeAggregate",
            outcome: "DeletedPermanently",
        },
        {
            path: "/mock/workspace/failed.bin",
            size: 512,
            origin: "RawSizeAggregate",
            outcome: { Failed: { reason: "permission denied" } },
        },
        {
            path: "/mock/workspace/skipped.bin",
            size: 256,
            origin: "RawSizeAggregate",
            outcome: "SkippedStateChanged",
        },
    ],
    total_reclaimed: 1024,
    disk_usage_before: 3840,
    disk_usage_after: null,
};

test.beforeEach(async ({ page }) => {
    await page.addInitScript((entry) => {
        window.__E2E_MOCKS__ = {
            invoke: async (command) => {
                switch (command) {
                    case "list_history":
                        return [entry];
                    case "locate_in_trash":
                        return { kind: "located" };
                    default:
                        return null;
                }
            },
            listen: () => () => {},
        };
    }, HISTORY_ENTRY);
});

test("Locate in trash is shown only for the item actually moved to trash", async ({ page }) => {
    await page.goto("/#/history");

    // Expand the entry to reveal its individual items (4 items in this fixture).
    await page.getByText("4 item(s)").click();

    await expect(page.getByText("/mock/workspace/moved.bin")).toBeVisible();
    await expect(page.getByText("/mock/workspace/deleted.bin")).toBeVisible();
    await expect(page.getByText("/mock/workspace/failed.bin")).toBeVisible();
    await expect(page.getByText("/mock/workspace/skipped.bin")).toBeVisible();

    // Exactly one "Locate in trash" button must exist, scoped to the MovedToTrash row only.
    await expect(page.getByRole("button", { name: "Locate in trash" })).toHaveCount(1);

    const movedRow = page.getByText("/mock/workspace/moved.bin").locator("..");
    await expect(movedRow.getByRole("button", { name: "Locate in trash" })).toBeVisible();
});

test("clicking Locate in trash calls the backend with the item's original path", async ({
    page,
}) => {
    await page.addInitScript((entry) => {
        window.__E2E_MOCKS__ = {
            invoke: async (command, args) => {
                switch (command) {
                    case "list_history":
                        return [entry];
                    case "locate_in_trash":
                        (window as unknown as { __locateCalls: string[] }).__locateCalls ??= [];
                        (window as unknown as { __locateCalls: string[] }).__locateCalls.push(
                            (args as { path: string }).path,
                        );
                        return { kind: "located" };
                    default:
                        return null;
                }
            },
            listen: () => () => {},
        };
    }, HISTORY_ENTRY);

    await page.goto("/#/history");
    await page.getByText("4 item(s)").click();
    await page.getByRole("button", { name: "Locate in trash" }).click();

    const calledWithPath = await page.evaluate(
        () => (window as unknown as { __locateCalls: string[] }).__locateCalls?.[0],
    );
    expect(calledWithPath).toBe("/mock/workspace/moved.bin");
});
