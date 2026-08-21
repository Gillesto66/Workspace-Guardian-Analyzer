import { useTranslation } from "react-i18next";

import { formatBytes, formatDate } from "@/lib/formatters";
import type { WorkspaceSummary } from "@/lib/types";

import { WorkspaceTrendChart } from "./WorkspaceTrendChart";

/**
 * Carte d'une racine favorite (docs/09-roadmap-v2.md Phase 15) : date du dernier nettoyage exécuté sur
 * cette racine, espace détecté/réclamé, tendance — jamais un scan déclenché depuis cette carte, purement
 * un affichage de `HistoryRepositoryPort::list` déjà chargé par la page.
 */
export function WorkspaceCard({ summary }: { summary: WorkspaceSummary }) {
    const { t } = useTranslation();
    return (
        <div className="rounded-lg border border-outline-variant bg-surface-container-low p-6">
            <div className="mb-4 flex items-start justify-between gap-4">
                <div className="min-w-0">
                    <h3
                        className="font-code-sm text-code-sm truncate text-on-surface"
                        title={summary.root}
                    >
                        {summary.root}
                    </h3>
                    <p className="font-body-md text-body-md mt-1 text-on-surface-variant">
                        {summary.last_activity_at
                            ? t("workspaces.lastCleanup", {
                                  date: formatDate(summary.last_activity_at),
                              })
                            : t("workspaces.noCleanupYet")}
                    </p>
                </div>
            </div>

            <div className="mb-4 grid grid-cols-2 gap-4">
                <div>
                    <p className="font-label-caps text-label-caps uppercase text-on-surface-variant">
                        {t("workspaces.detected")}
                    </p>
                    <p className="font-display-lg text-display-lg text-on-surface">
                        {formatBytes(summary.detected_bytes)}
                    </p>
                </div>
                <div>
                    <p className="font-label-caps text-label-caps uppercase text-on-surface-variant">
                        {t("workspaces.reclaimed")}
                    </p>
                    <p className="font-display-lg text-display-lg text-secondary">
                        {formatBytes(summary.reclaimed_bytes)}
                    </p>
                </div>
            </div>

            <WorkspaceTrendChart trend={summary.trend} />
        </div>
    );
}
