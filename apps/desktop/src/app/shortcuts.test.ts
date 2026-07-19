import { describe, expect, it } from "vitest";

import { keyComboFromEvent } from "@/app/shortcuts";

function fakeEvent(overrides: Partial<KeyboardEvent>) {
    return {
        key: "a",
        ctrlKey: false,
        shiftKey: false,
        altKey: false,
        metaKey: false,
        ...overrides,
    };
}

describe("keyComboFromEvent", () => {
    it("returns null for a bare modifier keypress", () => {
        expect(keyComboFromEvent(fakeEvent({ key: "Control", ctrlKey: true }))).toBeNull();
    });

    it("builds a canonical combo string with modifiers in a stable order", () => {
        expect(keyComboFromEvent(fakeEvent({ key: "k", ctrlKey: true, shiftKey: true }))).toBe(
            "Ctrl+Shift+K",
        );
    });

    it("uppercases single-character keys but leaves named keys (Enter, Escape) untouched", () => {
        expect(keyComboFromEvent(fakeEvent({ key: "Enter", ctrlKey: true }))).toBe("Ctrl+Enter");
        expect(keyComboFromEvent(fakeEvent({ key: "Escape" }))).toBe("Escape");
    });

    it("produces the same combo regardless of letter case", () => {
        expect(keyComboFromEvent(fakeEvent({ key: "k", ctrlKey: true }))).toBe(
            keyComboFromEvent(fakeEvent({ key: "K", ctrlKey: true })),
        );
    });
});
