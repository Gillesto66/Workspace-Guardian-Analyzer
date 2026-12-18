import { describe, expect, it } from "vitest";

import en from "@/app/locales/en.json";
import es from "@/app/locales/es.json";
import fr from "@/app/locales/fr.json";
import toolkitEn from "@/app/locales/toolkit/en.json";
import toolkitEs from "@/app/locales/toolkit/es.json";
import toolkitFr from "@/app/locales/toolkit/fr.json";
import toolkitItemsEn from "@/app/locales/toolkit/items.en.json";
import toolkitItemsEs from "@/app/locales/toolkit/items.es.json";

/**
 * Garde-fou de parité des dictionnaires (docs/09-roadmap-v2.md Phase 16) : `en.json` est la référence —
 * `fr.json`/`es.json` doivent exposer exactement les mêmes clés, jamais une clé manquante (texte non
 * traduit qui retomberait silencieusement sur l'anglais via `fallbackLng`) ni une clé orpheline (traduction
 * morte, jamais affichée).
 */

type Dictionary = { [key: string]: string | Dictionary };

function collectKeyPaths(dictionary: Dictionary, prefix = ""): string[] {
    return Object.entries(dictionary).flatMap(([key, value]) => {
        const path = prefix ? `${prefix}.${key}` : key;
        return typeof value === "string" ? [path] : collectKeyPaths(value, path);
    });
}

function assertSameKeys(reference: Dictionary, target: Dictionary, targetName: string) {
    const referenceKeys = new Set(collectKeyPaths(reference));
    const targetKeys = new Set(collectKeyPaths(target));

    const missing = [...referenceKeys].filter((key) => !targetKeys.has(key));
    const extra = [...targetKeys].filter((key) => !referenceKeys.has(key));

    expect(missing, `${targetName} is missing keys present in en.json`).toEqual([]);
    expect(extra, `${targetName} has orphaned keys not present in en.json`).toEqual([]);
}

describe("locale dictionary parity", () => {
    it("fr.json has exactly the same keys as en.json", () => {
        assertSameKeys(en, fr, "fr.json");
    });

    it("es.json has exactly the same keys as en.json", () => {
        assertSameKeys(en, es, "es.json");
    });
});

describe("toolkit dictionary parity", () => {
    it("toolkit/fr.json has exactly the same keys as toolkit/en.json", () => {
        assertSameKeys(toolkitEn, toolkitFr, "toolkit/fr.json");
    });

    it("toolkit/es.json has exactly the same keys as toolkit/en.json", () => {
        assertSameKeys(toolkitEn, toolkitEs, "toolkit/es.json");
    });

    it("items.es.json translates exactly the catalog items of items.en.json", () => {
        assertSameKeys(toolkitItemsEn, toolkitItemsEs, "toolkit/items.es.json");
    });
});
