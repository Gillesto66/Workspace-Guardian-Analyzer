import { useMemo, useState } from "react";
import { useQuery } from "@tanstack/react-query";
import { useTranslation } from "react-i18next";

import { Button } from "@/components/ui/button";
import { CleanupConfirmationDialog } from "@/features/cleanup/CleanupConfirmationDialog";
import { FiltersBar } from "@/features/results/components/FiltersBar";
import { ResultsTree } from "@/features/results/components/ResultsTree";
import { useFilteredCandidates } from "@/features/results/hooks/useFilteredCandidates";
import { formatBytes } from "@/lib/formatters";
import { scanSystemResidues } from "@/lib/tauriClient";
import { useSelectionStore } from "@/stores/selectionStore";

/**
 * Mode System Plus (V3, docs/adr/0015, docs/11-roadmap-v3.md Phase 6) : résidus d'applications avec preuve
 * croisée, jamais une supposition basée sur le seul nom (mission V3 §9). Périmètre volontairement limité
 * au démarrage — Windows uniquement pour cette première catégorie de preuve, Linux/macOS renvoient une
 * liste vide plutôt qu'une détection non vérifiée. Réutilise `ResultsTree`/`CleanupConfirmationDialog` :
 * un résidu est un `CleanupCandidate` comme un autre, jamais un modèle parallèle.
 */
export function SystemPlusPage() {
    const { t } = useTranslation();
    // `null` = fermé ; une chaîne = ouvert avec cet identifiant de session dédié (généré une seule fois à
    // l'ouverture, jamais régénéré à chaque rendu — les résidus System Plus n'appartiennent à aucune
    // session de scan Developer, voir `useScanStore`).
    const [cleanupSessionId, setCleanupSessionId] = useState<string | null>(null);
    const selectedIds = useSelectionStore((state) => state.selectedIds);

    const { data, isLoading, error, refetch, isFetching } = useQuery({
        queryKey: ["system-plus-residues"],
        queryFn: () => scanSystemResidues(),
        enabled: false,
    });

    const candidates = useMemo(() => data ?? [], [data]);
    const filtered = useFilteredCandidates(candidates);

    const selectedSize = useMemo(
        () =>
            candidates
                .filter((candidate) => selectedIds.has(candidate.id))
                .reduce((total, candidate) => total + candidate.size, 0),
        [candidates, selectedIds],
    );

    return (
        <div className="flex h-full flex-col gap-gutter">
            <div className="flex items-center justify-between">
                <div>
                    <h2 className="font-headline-lg text-headline-lg text-on-surface">
                        {t("systemPlus.title")}
                    </h2>
                    <p className="font-body-md text-body-md mt-1 text-on-surface-variant">
                        {t("systemPlus.subtitle")}
                    </p>
                </div>
                <Button onClick={() => void refetch()} disabled={isFetching}>
                    <span className="material-symbols-outlined text-sm">manage_search</span>
                    {isFetching ? t("systemPlus.scanning") : t("systemPlus.scanForResidues")}
                </Button>
            </div>

            {error && <p className="text-error">{String(error)}</p>}

            {!data && !isLoading && !isFetching && (
                <div className="rounded-xl border border-dashed border-outline-variant p-16 text-center">
                    <p className="font-body-md text-body-md text-on-surface-variant">
                        {t("systemPlus.emptyBeforeScan")}
                    </p>
                </div>
            )}

            {data && data.length === 0 && (
                <div className="rounded-xl border border-dashed border-outline-variant p-16 text-center">
                    <p className="font-body-md text-body-md text-on-surface-variant">
                        {t("systemPlus.noResiduesFound")}
                    </p>
                </div>
            )}

            {data && data.length > 0 && (
                <>
                    <FiltersBar />
                    <ResultsTree candidates={filtered} />
                    <div className="flex items-center justify-between rounded-lg border border-outline-variant bg-surface-container-high p-4">
                        <span className="font-body-md text-body-md text-on-surface-variant">
                            {t("systemPlus.candidatesFound", { count: candidates.length })}
                        </span>
                        <Button
                            variant="destructive"
                            disabled={selectedIds.size === 0}
                            onClick={() => setCleanupSessionId(crypto.randomUUID())}
                        >
                            <span className="material-symbols-outlined text-sm">delete</span>
                            {t("results.deleteSelected", { size: formatBytes(selectedSize) })}
                        </Button>
                    </div>
                </>
            )}

            {cleanupSessionId && (
                <CleanupConfirmationDialog
                    candidates={candidates.filter((candidate) => selectedIds.has(candidate.id))}
                    onClose={() => setCleanupSessionId(null)}
                    sessionId={cleanupSessionId}
                />
            )}
        </div>
    );
}
