/**
 * Étiquettes textuelles stables pour les enums du domaine — miroir côté frontend de
 * `crates/wg-infra-report/src/labels.rs`, même principe : un seul point de vérité par correspondance
 * enum -> texte affiché.
 */

import type { CandidateOrigin, CleanupCategory, CleanupMode, RiskLevel } from "@/lib/types";

const RISK_LABEL: Record<RiskLevel, string> = {
    safe: "Safe",
    "review-recommended": "Review Recommended",
    advanced: "Advanced",
    "high-risk": "High Risk",
};

export function riskLabel(risk: RiskLevel): string {
    return RISK_LABEL[risk];
}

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
    "app-residue": "App Residue",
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
    if ("SystemResidue" in origin) {
        return `System Plus · ${origin.SystemResidue.associated_app_name ?? "unknown"}`;
    }
    if ("CustomRule" in origin) {
        return `Custom · ${origin.CustomRule.rule_name}`;
    }
    return `Orphan · ${origin.OrphanHeuristic.expected_ecosystem_id}`;
}

/** Mode de nettoyage dérivé de l'origine (V3) — miroir de `CandidateOrigin::mode` côté Rust. */
export function candidateMode(origin: CandidateOrigin): CleanupMode {
    // `origin` peut être le littéral `"RawSizeAggregate"` (pas un objet) : ce cas doit être écarté avant
    // tout `in`, sans quoi TypeScript refuse l'opérateur sur une union incluant un membre `string` — même
    // ordre que `originLabel` ci-dessus.
    if (origin === "RawSizeAggregate") {
        return "developer";
    }
    if ("SystemResidue" in origin) {
        return "system-plus";
    }
    if ("CustomRule" in origin) {
        return "custom";
    }
    return "developer";
}
