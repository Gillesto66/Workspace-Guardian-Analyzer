import { useQuery } from "@tanstack/react-query";
import { useTranslation } from "react-i18next";

import { formatBytes, formatDate } from "@/lib/formatters";
import { loadToolkitJournal } from "@/lib/toolkitClient";
import { TOOLKIT_KEYS } from "@/features/toolkit/useToolkitQueries";

/** Dernières actions de la boîte à outils (journal partagé avec la CLI `wg journal`). */
export function JournalList({ limit = 8 }: { limit?: number }) {
    const { t } = useTranslation();
    const { data } = useQuery({ queryKey: TOOLKIT_KEYS.journal, queryFn: loadToolkitJournal });
    const entries = (data ?? []).slice(0, limit);

    return (
        <section className="card-level-1 rounded-xl p-5">
            <h3 className="font-label-caps text-label-caps mb-3 uppercase tracking-wider text-on-surface-variant">
                {t("toolkit.journal.title")}
            </h3>
            {entries.length === 0 ? (
                <p className="font-body-md text-body-md text-on-surface-variant">
                    {t("toolkit.journal.empty")}
                </p>
            ) : (
                <ul className="divide-y divide-outline-variant/40">
                    {entries.map((entry) => (
                        <li key={entry.id} className="flex items-center gap-3 py-2 text-sm">
                            <span
                                className={`material-symbols-outlined text-[18px] ${entry.success ? "text-secondary" : "text-error"}`}
                            >
                                {entry.success ? "check_circle" : "error"}
                            </span>
                            <span className="w-28 shrink-0 text-on-surface-variant">
                                {t(`toolkit.journal.kinds.${entry.kind}`)}
                            </span>
                            <span className="min-w-0 flex-1 truncate font-code-sm text-on-surface">
                                {entry.target_id}
                            </span>
                            {entry.freed_bytes !== null && (
                                <span className="text-secondary">
                                    {formatBytes(entry.freed_bytes)}
                                </span>
                            )}
                            <span className="shrink-0 text-on-surface-variant">
                                {formatDate(entry.executed_at)}
                            </span>
                        </li>
                    ))}
                </ul>
            )}
        </section>
    );
}
