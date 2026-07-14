import { describe, expect, it } from "vitest";

import { formatBytes, formatDuration } from "@/lib/formatters";

describe("formatBytes", () => {
    it("renders bytes below the unit threshold verbatim", () => {
        expect(formatBytes(512)).toBe("512 o");
    });

    it("renders exactly one kilobyte with two decimals", () => {
        expect(formatBytes(1024)).toBe("1.00 Ko");
    });

    it("renders gigabytes", () => {
        expect(formatBytes(2 * 1024 * 1024 * 1024)).toBe("2.00 Go");
    });

    it("matches the Rust FileSize::human_readable formatting exactly", () => {
        // Golden values captured from crates/wg-domain/src/value_objects/file_size.rs tests.
        expect(formatBytes(512)).toBe("512 o");
        expect(formatBytes(1024)).toBe("1.00 Ko");
    });
});

describe("formatDuration", () => {
    it("renders sub-minute durations as seconds only", () => {
        expect(formatDuration(42)).toBe("42s");
    });

    it("renders minutes and zero-padded seconds once past a minute", () => {
        expect(formatDuration(90)).toBe("1m30s");
    });
});
