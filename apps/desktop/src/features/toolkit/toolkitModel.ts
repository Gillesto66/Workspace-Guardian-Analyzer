/**
 * Métadonnées d'affichage des packs, libellés traduits des éléments de catalogue, formatage des mesures
 * de santé — partagés par toutes les vues de la boîte à outils.
 */

import { useCallback } from "react";
import { useTranslation } from "react-i18next";

import { formatBytes } from "@/lib/formatters";
import type { ActionPack, HealthMeasure, HealthStatus, MemoryUsage } from "@/lib/toolkitTypes";

export interface PackMeta {
    pack: ActionPack;
    icon: string;
    to: string;
}

export const PACKS: PackMeta[] = [
    { pack: "check-health", icon: "monitor_heart", to: "/toolkit/health" },
    { pack: "free-space", icon: "auto_delete", to: "/toolkit/free-space" },
    { pack: "free-memory", icon: "memory", to: "/toolkit/ram" },
    { pack: "speed-up", icon: "speed", to: "/toolkit/pack/speed-up" },
    { pack: "privacy", icon: "shield_lock", to: "/toolkit/pack/privacy" },
    { pack: "repair", icon: "build", to: "/toolkit/pack/repair" },
    { pack: "personalize", icon: "palette", to: "/toolkit/pack/personalize" },
    { pack: "apps", icon: "apps", to: "/toolkit/apps" },
];

export function packMeta(pack: ActionPack): PackMeta {
    return PACKS.find((meta) => meta.pack === pack) ?? PACKS[0];
}

/** Packs ouverts par la vue générique `PackPage` (réglages + opérations). */
export const GENERIC_PACKS: ActionPack[] = ["speed-up", "privacy", "repair", "personalize"];

export function isGenericPack(value: string | undefined): value is ActionPack {
    return GENERIC_PACKS.some((pack) => pack === value);
}

/**
 * Libellé et description d'un élément de catalogue (réglage, opération, cible d'espace). Le moteur fournit
 * le texte source en français ; l'anglais et l'espagnol viennent de `toolkitItems`, avec repli sur la
 * source si une traduction manque.
 */
export function useItemText() {
    const { t, i18n } = useTranslation();
    return useCallback(
        (id: string, label: string, description: string) => {
            if (i18n.language === "fr") {
                return { label, description };
            }
            return {
                label: t(`toolkitItems.${id}.label`, { defaultValue: label }),
                description: t(`toolkitItems.${id}.description`, { defaultValue: description }),
            };
        },
        [t, i18n.language],
    );
}

/** Durée en heures et minutes ("50 h 07", "12 min") : unités lisibles dans les trois langues. */
export function formatUptime(seconds: number): string {
    const hours = Math.floor(seconds / 3600);
    const minutes = Math.floor((seconds % 3600) / 60);
    if (hours > 0) return `${hours} h ${minutes.toString().padStart(2, "0")}`;
    return `${minutes} min`;
}

export function useMeasureText() {
    const { t } = useTranslation();
    return useCallback(
        (measure: HealthMeasure): string => {
            switch (measure.kind) {
                case "percent":
                    return `${measure.value} %`;
                case "bytes":
                    return formatBytes(measure.value);
                case "seconds":
                    return formatUptime(measure.value);
                case "count":
                    return String(measure.value);
                case "enabled":
                    return t(
                        measure.value
                            ? "toolkit.health.measure.enabled"
                            : "toolkit.health.measure.disabled",
                    );
                case "unavailable":
                    return t("toolkit.health.measure.unavailable");
            }
        },
        [t],
    );
}

export function usedPercent(usage: MemoryUsage): number {
    if (usage.total_bytes === 0) return 0;
    return Math.floor(((usage.total_bytes - usage.available_bytes) / usage.total_bytes) * 100);
}

/** Classe de couleur sémantique par statut (tokens du Design System). */
export const STATUS_TONE: Record<HealthStatus, string> = {
    good: "text-secondary",
    unknown: "text-on-surface-variant",
    warning: "text-tertiary",
    critical: "text-error",
};
