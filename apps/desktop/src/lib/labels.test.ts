import { describe, expect, it } from "vitest";

import { categoryLabel, originLabel } from "@/lib/labels";

describe("categoryLabel", () => {
    it("renders a human label for every category", () => {
        expect(categoryLabel("build-cache")).toBe("Build Cache");
        expect(categoryLabel("iso-image")).toBe("ISO Image");
        expect(categoryLabel("duplicate-file")).toBe("Duplicate File");
    });
});

describe("originLabel", () => {
    it("renders the raw size aggregate variant", () => {
        expect(originLabel("RawSizeAggregate")).toBe("Raw size aggregate");
    });

    it("renders an ecosystem rule origin with its target", () => {
        expect(
            originLabel({
                EcosystemRule: {
                    ecosystem_id: "nodejs",
                    trigger_file: "/workspace/package.json",
                    rule_target_id: "node_modules",
                },
            }),
        ).toBe("nodejs · node_modules");
    });

    it("renders a heuristic origin with its detector id", () => {
        expect(
            originLabel({
                Heuristic: { detector_id: "archive", matched_signal: "extension:.zip" },
            }),
        ).toBe("Heuristic · archive");
    });

    it("renders a duplicate content origin with the kept copy's path", () => {
        expect(
            originLabel({
                DuplicateContent: {
                    content_hash: "abc123",
                    duplicate_of: "/workspace/report_final.csv",
                },
            }),
        ).toBe("Duplicate of /workspace/report_final.csv");
    });

    it("renders an orphan heuristic origin", () => {
        expect(originLabel({ OrphanHeuristic: { expected_ecosystem_id: "python" } })).toBe(
            "Orphan · python",
        );
    });

    it("renders a plugin rule origin with its plugin, ecosystem and target", () => {
        expect(
            originLabel({
                PluginRule: {
                    plugin_id: "monorepo-lockfile-demo",
                    ecosystem_id: "monorepo",
                    trigger_file: "/workspace/lockfile.json",
                    rule_target_id: "stale_cache",
                },
            }),
        ).toBe("Plugin monorepo-lockfile-demo · monorepo · stale_cache");
    });
});
