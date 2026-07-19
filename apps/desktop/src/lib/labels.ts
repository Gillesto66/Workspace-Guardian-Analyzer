/**
 * Étiquettes textuelles stables pour les enums du domaine — miroir côté frontend de
 * `crates/wg-infra-report/src/labels.rs`, même principe : un seul point de vérité par correspondance
 * enum -> texte affiché.
 */

import type { CandidateOrigin, CleanupCategory } from "@/lib/types";

const CATEGORY_LABEL: Record<CleanupCategory, string> = {
    dependencies: "Dependencies",
    "build-cache": "Build Cache",
    "virtual-env": "Virtual Env",
    logs: "Logs",
    archive: "Archive",
    "video-media": "Video Media",
    "database-file": "Database File",
    "sql-dump": "SQL Dump",
    "iso-image": "ISO Image",
    "large-binary": "Large Binary",
    "duplicate-file": "Duplicate File",
    other: "Other",
};

export function categoryLabel(category: CleanupCategory): string {
    return CATEGORY_LABEL[category];
}

export function originLabel(origin: CandidateOrigin): string {
    if (origin === "RawSizeAggregate") {
        return "Raw size aggregate";
    }
    if ("EcosystemRule" in origin) {
        return `${origin.EcosystemRule.ecosystem_id} · ${origin.EcosystemRule.rule_target_id}`;
    }
    if ("Heuristic" in origin) {
        return `Heuristic · ${origin.Heuristic.detector_id}`;
    }
    if ("PluginRule" in origin) {
        return `Plugin ${origin.PluginRule.plugin_id} · ${origin.PluginRule.ecosystem_id} · ${origin.PluginRule.rule_target_id}`;
    }
    if ("DuplicateContent" in origin) {
        return `Duplicate of ${origin.DuplicateContent.duplicate_of}`;
    }
    return `Orphan · ${origin.OrphanHeuristic.expected_ecosystem_id}`;
}
