import { describe, expect, it } from "vitest";

import { categoryLabel, originLabel } from "@/lib/labels";

describe("categoryLabel", () => {
    it("renders a human label for every category", () => {
        expect(categoryLabel("build-cache")).toBe("Build Cache");
        expect(categoryLabel("iso-image")).toBe("ISO Image");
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

    it("renders an orphan heuristic origin", () => {
        expect(originLabel({ OrphanHeuristic: { expected_ecosystem_id: "python" } })).toBe(
            "Orphan · python",
        );
    });
});
