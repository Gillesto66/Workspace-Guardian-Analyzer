import { useState } from "react";
import { useTranslation } from "react-i18next";

import { Button } from "@/components/ui/button";
import { formatBytes } from "@/lib/formatters";
import { locateInTrash } from "@/lib/tauriClient";
import type { CleanupHistoryItem } from "@/lib/types";

/**
 * Une ligne par élément d'une entrée d'historique (docs/09-roadmap-v2.md Phase 14, docs/adr/0012).
 * "Locate in trash" n'est proposé que pour `MovedToTrash` — un simple test de rendu conditionnel, jamais
 * une règle de domaine (le jalon le précise explicitement).
 */
export function HistoryItemRow({ item }: { item: CleanupHistoryItem }) {
    const { t } = useTranslation();
    const [message, setMessage] = useState<string | null>(null);
    const [busy, setBusy] = useState(false);

    const outcome = item.outcome;
    const outcomeText =
        outcome === "MovedToTrash"
            ? t("history.outcomeMovedToTrash")
            : outcome === "DeletedPermanently"
              ? t("history.outcomeDeletedPermanently")
              : outcome === "SkippedStateChanged"
                ? t("history.outcomeSkipped")
                : t("history.outcomeFailed", { reason: outcome.Failed.reason });

    async function handleLocate() {
        setBusy(true);
        setMessage(null);
        try {
            const result = await locateInTrash(item.path);
            if (result.kind === "trash_root_only") {
                setMessage(t("history.locateTrashRootOnly"));
            } else if (result.kind === "not_found") {
                setMessage(t("history.locateNotFound"));
            }
        } finally {
            setBusy(false);
        }
    }

    return (
        <div className="flex flex-col gap-1 border-t border-outline-variant/20 py-2 pl-8 pr-4">
            <div className="flex items-center justify-between gap-4">
                <span
                    className="font-code-sm text-code-sm truncate text-on-surface-variant"
                    title={item.path}
                >
                    {item.path}
                </span>
                <div className="flex shrink-0 items-center gap-3">
                    <span className="font-body-md text-body-md text-on-surface-variant">
                        {formatBytes(item.size)}
                    </span>
                    <span className="font-label-caps text-label-caps text-on-surface-variant">
                        {outcomeText}
                    </span>
                    {item.outcome === "MovedToTrash" && (
                        <Button
                            size="compact"
                            variant="secondary"
                            disabled={busy}
                            onClick={() => void handleLocate()}
                        >
                            <span className="material-symbols-outlined text-[16px]">
                                folder_open
                            </span>
                            {t("history.locateInTrash")}
                        </Button>
                    )}
                </div>
            </div>
            {message && <p className="font-body-md text-body-md text-tertiary">{message}</p>}
        </div>
    );
}
