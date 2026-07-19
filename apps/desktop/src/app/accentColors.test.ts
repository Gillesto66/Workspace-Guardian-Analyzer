import { describe, expect, it } from "vitest";

import { ACCENT_COLOR_VALUES, getAccessibleAccentColors } from "@/app/accentColors";

describe("getAccessibleAccentColors", () => {
    it("every declared accent color passes its own WCAG AA contrast check", () => {
        // Jalon mesurable Phase 10 (docs/09-roadmap-v2.md) : la validation doit être automatique, pas
        // seulement documentée — ce test échouerait si un des jetons dupliqués depuis globals.css ne
        // respectait plus le ratio AA.
        expect(getAccessibleAccentColors()).toEqual(ACCENT_COLOR_VALUES);
    });

    it("never returns an empty list", () => {
        expect(getAccessibleAccentColors().length).toBeGreaterThan(0);
    });
});
