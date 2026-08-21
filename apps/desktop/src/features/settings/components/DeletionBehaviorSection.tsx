import { useEffect } from "react";
import { useTranslation } from "react-i18next";

import { useDeletionBehaviorStore } from "@/stores/deletionBehaviorStore";
import type { DeletionBehavior } from "@/lib/types";

const OPTIONS: Array<{ value: DeletionBehavior; labelKey: string; hintKey: string }> = [
    {
        value: "move-to-trash",
        labelKey: "settings.deletionBehaviorMoveToTrash",
        hintKey: "settings.deletionBehaviorMoveToTrashHint",
    },
    {
        value: "ask-every-time",
        labelKey: "settings.deletionBehaviorAskEveryTime",
        hintKey: "settings.deletionBehaviorAskEveryTimeHint",
    },
    {
        value: "permanent-delete",
        labelKey: "settings.deletionBehaviorPermanentDelete",
        hintKey: "settings.deletionBehaviorPermanentDeleteHint",
    },
];

/**
 * Préférence globale de suppression (V3 Axe 4, docs/11-roadmap-v3.md Phase 5) — jamais présentée comme un
 * simple bouton ambigu (mission V3 §6) : chaque option porte un libellé et une description explicite.
 */
export function DeletionBehaviorSection() {
    const { t } = useTranslation();
    const { behavior, load, setBehavior } = useDeletionBehaviorStore();

    useEffect(() => {
        void load();
    }, [load]);

    return (
        <section className="rounded-lg border border-outline-variant bg-surface-container-low p-6">
            <h3 className="font-label-caps text-label-caps mb-1 uppercase tracking-wider text-on-surface-variant">
                {t("settings.deletionBehavior")}
            </h3>
            <p className="font-body-md text-body-md mb-4 text-on-surface-variant">
                {t("settings.deletionBehaviorSubtitle")}
            </p>
            <div className="flex flex-col gap-2">
                {OPTIONS.map((option) => (
                    <button
                        key={option.value}
                        type="button"
                        onClick={() => void setBehavior(option.value)}
                        className={`rounded border px-4 py-3 text-left transition-colors ${
                            behavior === option.value
                                ? "border-primary bg-primary/10"
                                : "border-outline-variant hover:border-primary/40"
                        }`}
                    >
                        <p
                            className={`font-body-md text-body-md font-semibold ${
                                behavior === option.value ? "text-primary" : "text-on-surface"
                            }`}
                        >
                            {t(option.labelKey)}
                        </p>
                        <p className="font-body-md text-body-md text-on-surface-variant">
                            {t(option.hintKey)}
                        </p>
                    </button>
                ))}
            </div>
        </section>
    );
}
