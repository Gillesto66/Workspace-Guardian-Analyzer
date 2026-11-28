import { useEffect, useMemo, useState } from "react";
import { useNavigate } from "react-router-dom";
import { useTranslation } from "react-i18next";

import { useKeyboardShortcut } from "@/app/useKeyboardShortcut";
import { Button } from "@/components/ui/button";
import { useScanProgress } from "@/features/scan/hooks/useScanProgress";
import { PcStatusStrip } from "@/features/toolkit/components/PcStatusStrip";
import { openDirectoryDialog } from "@/lib/dialogClient";
import { formatBytes } from "@/lib/formatters";

export function ScanPage() {
    const { t } = useTranslation();
    const navigate = useNavigate();
    const { start, outcome, rootPath: lastRootPath, status } = useScanProgress();
    const [selectedPath, setSelectedPath] = useState<string | null>(lastRootPath);
    const [isDragActive, setIsDragActive] = useState(false);
    const [followSymlinks, setFollowSymlinks] = useState(false);
    const [dryRun, setDryRun] = useState(false);

    // `outcome`/`status` viennent d'un store global (docs/03-arborescence.md `useScanProgress`), pas d'un
    // état dérivé de `selectedPath` — sans cette vérification, sélectionner un nouveau dossier après un
    // premier scan terminé continuerait d'afficher les statistiques de l'ancien dossier sous le chemin du
    // nouveau (résultats incohérents, mission V3 axe 1.2).
    const outcomeMatchesSelectedPath = useMemo(
        () =>
            status === "completed" &&
            outcome !== null &&
            selectedPath !== null &&
            outcome.session.roots.includes(selectedPath),
        [status, outcome, selectedPath],
    );

    useEffect(() => {
        // Le mode Playwright (docs/adr/0007) tourne dans un navigateur ordinaire, sans webview Tauri :
        // `window.__TAURI_INTERNALS__` n'y existe pas. Import dynamique pour que le module ne soit même
        // pas évalué dans ce mode (certains de ses effets de bord au chargement lisent ce global) — la
        // navigation se fait alors uniquement via le bouton Browse.
        if (window.__E2E_MOCKS__) return;

        let unlisten: (() => void) | undefined;
        void import("@tauri-apps/api/webview").then(({ getCurrentWebview }) =>
            getCurrentWebview()
                .onDragDropEvent((event) => {
                    if (event.payload.type === "over") {
                        setIsDragActive(true);
                    } else if (event.payload.type === "drop") {
                        setIsDragActive(false);
                        const [firstPath] = event.payload.paths;
                        if (firstPath) {
                            setSelectedPath(firstPath);
                        }
                    } else {
                        setIsDragActive(false);
                    }
                })
                .then((fn) => {
                    unlisten = fn;
                }),
        );
        return () => unlisten?.();
    }, []);

    async function handleBrowse() {
        const selection = await openDirectoryDialog();
        if (selection) {
            setSelectedPath(selection);
        }
    }

    async function handleStartScan() {
        if (!selectedPath) return;
        await start(selectedPath, { followSymlinks, dryRun });
        navigate("/scanner");
    }

    useKeyboardShortcut("startScan", () => void handleStartScan(), Boolean(selectedPath));

    return (
        <div className="space-y-8">
            <PcStatusStrip />
            <button
                type="button"
                className={`glass-panel glass-panel-hover flex w-full cursor-pointer flex-col items-center justify-center rounded-xl border-2 border-dashed p-12 text-center transition-all duration-200 ${
                    isDragActive ? "drop-zone-active" : ""
                }`}
                onClick={() => void handleBrowse()}
            >
                <div className="mb-4 flex h-16 w-16 items-center justify-center rounded-full bg-surface-variant/50">
                    <span className="material-symbols-outlined text-on-surface-variant text-[32px]">
                        folder_open
                    </span>
                </div>
                <h3 className="font-headline-md text-headline-md mb-2 text-on-surface">
                    {t("scan.dropZoneTitle")}
                </h3>
                <p className="font-body-md text-body-md text-on-surface-variant">
                    {t("scan.dropZoneSubtitle")}
                </p>
            </button>

            {selectedPath && (
                <div className="grid grid-cols-12 gap-gutter">
                    <div className="card-level-1 col-span-12 rounded-xl p-6 lg:col-span-4">
                        <div className="mb-6 flex items-center gap-3">
                            <span className="material-symbols-outlined text-[24px] text-primary">
                                terminal
                            </span>
                            <h3 className="font-headline-md text-headline-md truncate text-on-surface">
                                {selectedPath}
                            </h3>
                        </div>
                        <div className="space-y-4">
                            <label className="flex items-center justify-between border-b border-outline-variant/20 py-2">
                                <span className="font-body-md text-body-md text-on-surface-variant">
                                    {t("scan.followSymlinks")}
                                </span>
                                <input
                                    type="checkbox"
                                    checked={followSymlinks}
                                    onChange={(event) => setFollowSymlinks(event.target.checked)}
                                />
                            </label>
                            <label className="flex items-center justify-between py-2">
                                <span className="font-body-md text-body-md text-on-surface-variant">
                                    {t("scan.dryRun")}
                                </span>
                                <input
                                    type="checkbox"
                                    checked={dryRun}
                                    onChange={(event) => setDryRun(event.target.checked)}
                                />
                            </label>
                        </div>
                    </div>

                    <div className="col-span-12 flex flex-col gap-gutter lg:col-span-8">
                        <div className="card-level-1 card-level-1-hover flex items-center justify-between rounded-xl p-8">
                            <div>
                                <h4 className="font-label-caps text-label-caps mb-2 uppercase tracking-wider text-on-surface-variant">
                                    {outcomeMatchesSelectedPath && outcome
                                        ? t("scan.lastScanReclaimable")
                                        : t("scan.readyToAnalyze")}
                                </h4>
                                {outcomeMatchesSelectedPath && outcome ? (
                                    <div className="flex items-baseline gap-2">
                                        <span className="font-display-lg text-display-lg text-primary tracking-tight">
                                            {formatBytes(outcome.session.stats.reclaimable_bytes)}
                                        </span>
                                    </div>
                                ) : (
                                    <p className="font-body-md text-body-md text-on-surface-variant">
                                        {t("scan.clickToAnalyze")}
                                    </p>
                                )}
                            </div>
                            <Button size="lg" onClick={() => void handleStartScan()}>
                                <span className="material-symbols-outlined">play_arrow</span>
                                {t("scan.startScan")}
                            </Button>
                        </div>

                        {outcomeMatchesSelectedPath && outcome && (
                            <div className="grid grid-cols-1 gap-gutter md:grid-cols-3">
                                <div className="card-level-1 rounded-xl border-l-2 border-l-surface-variant p-4">
                                    <p className="font-label-caps text-label-caps mb-1 uppercase text-on-surface-variant">
                                        {t("scan.candidatesFound")}
                                    </p>
                                    <p className="font-headline-lg text-headline-lg text-on-surface">
                                        {outcome.session.stats.candidates_found}
                                    </p>
                                </div>
                                <div className="card-level-1 rounded-xl border-l-2 border-l-secondary p-4">
                                    <p className="font-label-caps text-label-caps mb-1 uppercase text-on-surface-variant">
                                        {t("scan.filesScanned")}
                                    </p>
                                    <p className="font-headline-lg text-headline-lg text-on-surface">
                                        {outcome.session.stats.files_scanned}
                                    </p>
                                </div>
                                <div className="card-level-1 rounded-xl border-l-2 border-l-primary p-4">
                                    <p className="font-label-caps text-label-caps mb-1 uppercase text-on-surface-variant">
                                        {t("scan.bytesScanned")}
                                    </p>
                                    <p className="font-headline-lg text-headline-lg text-on-surface">
                                        {formatBytes(outcome.session.stats.bytes_scanned)}
                                    </p>
                                </div>
                            </div>
                        )}
                    </div>
                </div>
            )}
        </div>
    );
}
