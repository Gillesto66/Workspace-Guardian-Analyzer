import { useEffect, useMemo, useState } from "react";
import { useNavigate } from "react-router-dom";
import { useTranslation } from "react-i18next";

import { Button } from "@/components/ui/button";
import { CleanupConfirmationDialog } from "@/features/cleanup/CleanupConfirmationDialog";
import { FiltersBar } from "@/features/results/components/FiltersBar";
import { ResultsTree } from "@/features/results/components/ResultsTree";
import { useFilteredCandidates } from "@/features/results/hooks/useFilteredCandidates";
import { formatBytes } from "@/lib/formatters";
import { useExclusionsStore } from "@/stores/exclusionsStore";
import { useFavoritesStore } from "@/stores/favoritesStore";
import { useScanStore } from "@/stores/scanStore";
import { useSelectionStore } from "@/stores/selectionStore";

export function ResultsPage() {
    const { t } = useTranslation();
    const navigate = useNavigate();
    const [isCleanupOpen, setCleanupOpen] = useState(false);
    const outcome = useScanStore((state) => state.outcome);
    const loadFavorites = useFavoritesStore((state) => state.load);
    const loadExclusions = useExclusionsStore((state) => state.load);
    const selectedIds = useSelectionStore((state) => state.selectedIds);
    const setSelected = useSelectionStore((state) => state.setSelected);

    useEffect(() => {
        void loadFavorites();
        void loadExclusions();
    }, [loadFavorites, loadExclusions]);

    const candidates = useMemo(() => outcome?.top_candidates ?? [], [outcome]);
    const filtered = useFilteredCandidates(candidates);

    // Portée sur `filtered` plutôt que `candidates` : la sélection globale respecte les filtres actifs
    // (mission V3 axe 1.1 — "avec les résultats filtrés lorsque cela est pertinent"), jamais les candidats
    // masqués par la recherche/le filtre courant.
    const filteredIds = useMemo(() => filtered.map((candidate) => candidate.id), [filtered]);
    const filteredSafeIds = useMemo(
        () =>
            filtered
                .filter((candidate) => candidate.risk === "safe")
                .map((candidate) => candidate.id),
        [filtered],
    );

    const selectedSize = useMemo(
        () =>
            candidates
                .filter((candidate) => selectedIds.has(candidate.id))
                .reduce((total, candidate) => total + candidate.size, 0),
        [candidates, selectedIds],
    );

    if (!outcome) {
        return (
            <div className="flex flex-col items-center justify-center rounded-xl border border-dashed border-outline-variant p-16 text-center">
                <h2 className="font-headline-md text-headline-md text-on-surface">
                    {t("results.noResultsTitle")}
                </h2>
                <p className="font-body-md text-body-md mt-2 text-on-surface-variant">
                    {t("results.noResultsSubtitle")}
                </p>
                <Button className="mt-6" onClick={() => navigate("/")}>
                    {t("results.startAScan")}
                </Button>
            </div>
        );
    }

    return (
        <div className="flex h-full flex-col gap-gutter">
            <div className="flex items-center justify-between">
                <div>
                    <h2 className="font-headline-lg text-headline-lg text-on-surface">
                        {t("results.scanResults")}
                    </h2>
                    <p className="font-body-md text-body-md mt-1 text-on-surface-variant">
                        {t("results.reviewIn", { roots: outcome.session.roots.join(", ") })}
                    </p>
                </div>
            </div>

            <div className="grid grid-cols-1 gap-4 md:grid-cols-4">
                <SummaryCard
                    label={t("results.recoverableSpace")}
                    value={formatBytes(outcome.session.stats.reclaimable_bytes)}
                    icon="hard_drive"
                />
                <SummaryCard
                    label={t("results.selectedForCleanup")}
                    value={formatBytes(selectedSize)}
                    icon="check_circle"
                    accent
                />
                <SummaryCard
                    label={t("results.candidatesFound")}
                    value={String(outcome.session.stats.candidates_found)}
                    icon="folder_open"
                />
                <SummaryCard
                    label={t("results.filesScanned")}
                    value={String(outcome.session.stats.files_scanned)}
                    icon="description"
                />
            </div>

            {(outcome.omitted_candidates ?? 0) > 0 && (
                <p
                    role="status"
                    className="font-body-md rounded-lg border border-tertiary/50 p-3 text-sm text-tertiary"
                >
                    {t("results.omittedCandidates", { count: outcome.omitted_candidates })}
                </p>
            )}

            <FiltersBar />

            <div className="flex flex-wrap items-center gap-2">
                <Button
                    variant="secondary"
                    size="compact"
                    onClick={() => setSelected(filteredIds, true)}
                >
                    {t("results.selectAll")}
                </Button>
                <Button
                    variant="secondary"
                    size="compact"
                    onClick={() => setSelected(filteredIds, false)}
                >
                    {t("results.deselectAll")}
                </Button>
                <Button
                    variant="secondary"
                    size="compact"
                    disabled={filteredSafeIds.length === 0}
                    onClick={() => setSelected(filteredSafeIds, true)}
                >
                    {t("results.selectSafe")}
                </Button>
                <Button
                    variant="secondary"
                    size="compact"
                    disabled={filteredSafeIds.length === 0}
                    onClick={() => setSelected(filteredSafeIds, false)}
                >
                    {t("results.deselectSafe")}
                </Button>
            </div>

            <ResultsTree candidates={filtered} />

            <div className="flex items-center justify-between rounded-lg border border-outline-variant bg-surface-container-high p-4">
                <div className="flex gap-3">
                    <Button variant="secondary" onClick={() => navigate("/")}>
                        <span className="material-symbols-outlined text-sm">refresh</span>
                        {t("results.rescan")}
                    </Button>
                    <Button variant="secondary" onClick={() => navigate("/reports")}>
                        <span className="material-symbols-outlined text-sm">download</span>
                        {t("results.exportReport")}
                    </Button>
                </div>
                <Button
                    variant="destructive"
                    disabled={selectedIds.size === 0}
                    onClick={() => setCleanupOpen(true)}
                >
                    <span className="material-symbols-outlined text-sm">delete</span>
                    {t("results.deleteSelected", { size: formatBytes(selectedSize) })}
                </Button>
            </div>

            {isCleanupOpen && (
                <CleanupConfirmationDialog
                    candidates={candidates.filter((candidate) => selectedIds.has(candidate.id))}
                    onClose={() => setCleanupOpen(false)}
                />
            )}
        </div>
    );
}

function SummaryCard({
    label,
    value,
    icon,
    accent = false,
}: {
    label: string;
    value: string;
    icon: string;
    accent?: boolean;
}) {
    return (
        <div className="flex flex-col justify-between rounded-lg border border-outline-variant bg-surface-container-low p-5 transition-colors duration-150 hover:border-primary/40">
            <div className="mb-2 flex items-center justify-between">
                <span
                    className={`font-label-caps text-label-caps uppercase ${accent ? "text-primary" : "text-on-surface-variant"}`}
                >
                    {label}
                </span>
                <span
                    className={`material-symbols-outlined text-lg ${accent ? "text-primary" : "text-on-surface-variant"}`}
                >
                    {icon}
                </span>
            </div>
            <span
                className={`font-display-lg text-display-lg ${accent ? "text-primary" : "text-on-surface"}`}
            >
                {value}
            </span>
        </div>
    );
}
