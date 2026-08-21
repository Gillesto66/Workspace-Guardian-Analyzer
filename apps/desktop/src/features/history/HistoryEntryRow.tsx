import { useState } from "react";
import { useTranslation } from "react-i18next";

import { formatBytes, formatDate } from "@/lib/formatters";
import type { CleanupHistoryEntry } from "@/lib/types";

import { HistoryItemRow } from "./HistoryItemRow";

/**
 * Résumé d'une entrée d'historique, repliable pour révéler ses éléments individuels
 * (docs/09-roadmap-v2.md Phase 14) — chaque élément porte sa propre action "Locate in trash".
 */
export function HistoryEntryRow({ entry }: { entry: CleanupHistoryEntry }) {
    const { t } = useTranslation();
    const [expanded, setExpanded] = useState(false);

    return (
        <div>
            <button
                type="button"
                onClick={() => setExpanded((value) => !value)}
                aria-expanded={expanded}
                className="grid w-full grid-cols-12 gap-4 px-4 py-3 text-left hover:bg-surface-variant/30"
            >
                <div className="font-code-sm text-code-sm col-span-3 flex items-center gap-2 text-on-surface-variant">
                    <span className="material-symbols-outlined text-[18px]">
                        {expanded ? "expand_more" : "chevron_right"}
                    </span>
                    {formatDate(entry.executed_at)}
                </div>
                <div className="col-span-3">
                    <span
                        className={`font-label-caps text-label-caps rounded-full px-2 py-0.5 ${
                            entry.dry_run
                                ? "bg-tertiary-container/20 text-tertiary"
                                : "bg-secondary-container/20 text-secondary"
                        }`}
                    >
                        {entry.dry_run ? t("history.dryRun") : t("history.real")}
                    </span>
                </div>
                <div className="font-body-md text-body-md col-span-3 text-on-surface-variant">
                    {t("history.itemCount", { count: entry.items.length })}
                </div>
                <div className="font-code-sm text-code-sm col-span-3 text-right font-medium text-secondary">
                    {formatBytes(entry.total_reclaimed)}
                </div>
            </button>
            {expanded && (
                <div className="bg-surface-container/40">
                    {entry.items.map((item) => (
                        <HistoryItemRow key={item.path} item={item} />
                    ))}
                </div>
            )}
        </div>
    );
}
