import { describe, expect, it } from "vitest";

import { contrastRatio, meetsWcagAaForNormalText } from "@/lib/contrast";

describe("contrastRatio", () => {
    it("gives the maximum ratio (21) for pure black on pure white", () => {
        expect(contrastRatio("#000000", "#ffffff")).toBeCloseTo(21, 0);
    });

    it("gives a ratio of 1 for identical colors", () => {
        expect(contrastRatio("#005ac2", "#005ac2")).toBeCloseTo(1, 5);
    });

    it("is symmetric regardless of argument order", () => {
        expect(contrastRatio("#005ac2", "#ffffff")).toBeCloseTo(
            contrastRatio("#ffffff", "#005ac2"),
            10,
        );
    });
});

describe("meetsWcagAaForNormalText", () => {
    it("accepts a pair known to pass AA comfortably", () => {
        expect(meetsWcagAaForNormalText("#000000", "#ffffff")).toBe(true);
    });

    it("rejects a low-contrast pair", () => {
        expect(meetsWcagAaForNormalText("#adc6ff", "#d8e2ff")).toBe(false);
    });
});
