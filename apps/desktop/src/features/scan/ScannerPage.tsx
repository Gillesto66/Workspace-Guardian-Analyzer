import { useEffect, useState } from "react";
import { useNavigate } from "react-router-dom";
import { useTranslation } from "react-i18next";

import { useKeyboardShortcut } from "@/app/useKeyboardShortcut";
import { Button } from "@/components/ui/button";
import { ScanEventLog } from "@/features/scan/components/ScanEventLog";
import { useScanProgress } from "@/features/scan/hooks/useScanProgress";
import { formatBytes, formatDuration } from "@/lib/formatters";

function useElapsedSeconds(startedAt: number | null, running: boolean): number {
    const [now, setNow] = useState(() => Date.now());

    useEffect(() => {
        if (!running) return;
        const interval = window.setInterval(() => setNow(Date.now()), 1000);
        return () => window.clearInterval(interval);
    }, [running]);

    if (!startedAt) return 0;
    return Math.max(0, Math.floor((now - startedAt) / 1000));
}

export function ScannerPage() {
    const { t } = useTranslation();
    const navigate = useNavigate();
    const { status, stats, recentEvents, rootPath, errorMessage, cancel, startedAt } =
        useScanProgress();
    const elapsedSeconds = useElapsedSeconds(startedAt, status === "running");

    useKeyboardShortcut("cancelScan", () => void cancel(), status === "running");

    const throughputPerSecond =
        stats && elapsedSeconds > 0 ? Math.round(stats.files_scanned / elapsedSeconds) : 0;
    const readSpeed = stats && elapsedSeconds > 0 ? stats.bytes_scanned / elapsedSeconds : 0;

    return (
        <div className="space-y-gutter">
            <div className="flex items-center justify-between">
                <div>
                    <div className="mb-2 flex items-center gap-3">
                        <span className="relative flex h-3 w-3">
                            {status === "running" && (
                                <span className="absolute inline-flex h-full w-full animate-ping rounded-full bg-secondary opacity-75" />
                            )}
                            <span
                                className={`relative inline-flex h-3 w-3 rounded-full ${
                                    status === "running" ? "bg-secondary" : "bg-outline"
                                }`}
                            />
                        </span>
                        <span className="font-label-caps text-label-caps uppercase tracking-widest text-secondary">
                            {status === "running" ? t("scanner.activeScanInProgress") : status}
                        </span>
                    </div>
                    <h2 className="font-headline-lg text-headline-lg flex items-center gap-2 text-on-surface">
                        {t("scanner.scanningWorkspace")}
                        <span className="font-code-sm text-code-sm rounded border border-primary/20 bg-primary/10 px-2 py-1 text-primary">
                            {rootPath}
                        </span>
                    </h2>
                </div>
                {status === "running" && (
                    <Button variant="secondary" onClick={() => void cancel()}>
                        <span className="material-symbols-outlined text-[16px]">stop_circle</span>
                        {t("scanner.abortScan")}
                    </Button>
                )}
                {(status === "completed" || status === "cancelled") && (
                    <Button onClick={() => navigate("/results")}>{t("scanner.viewResults")}</Button>
                )}
            </div>

            {status === "failed" && errorMessage && (
                <div className="rounded-lg border border-error/30 bg-error-container/20 p-4 text-error">
                    {errorMessage}
                </div>
            )}

            <div className="grid grid-cols-12 gap-gutter">
                <div className="col-span-12 flex min-h-80 flex-col items-center justify-center rounded-xl border border-outline-variant bg-surface-container-low p-6 md:col-span-4">
                    <h3 className="font-label-caps text-label-caps self-start uppercase tracking-wider text-on-surface-variant">
                        {t("scanner.overallProgress")}
                    </h3>
                    <div className="relative mt-4 flex h-48 w-48 items-center justify-center">
                        <svg className="h-full w-full -rotate-90 transform" viewBox="0 0 100 100">
                            <circle
                                cx="50"
                                cy="50"
                                r="45"
                                fill="transparent"
                                stroke="var(--outline-variant)"
                                strokeWidth="4"
                            />
                            <circle
                                cx="50"
                                cy="50"
                                r="45"
                                fill="transparent"
                                stroke="var(--primary)"
                                strokeWidth="4"
                                strokeDasharray="70 212"
                                className={status === "running" ? "animate-spin" : ""}
                                style={{ animationDuration: "1.4s", transformOrigin: "50% 50%" }}
                            />
                        </svg>
                        <div className="absolute inset-0 flex flex-col items-center justify-center">
                            <span className="font-display-lg text-display-lg font-black text-on-surface">
                                {stats?.files_scanned ?? 0}
                            </span>
                            <span className="font-label-caps text-label-caps mt-1 text-primary">
                                {status === "running" ? t("scanner.analyzing") : status}
                            </span>
                        </div>
                    </div>
                </div>

                <div className="relative col-span-12 flex min-h-80 flex-col overflow-hidden rounded-xl border border-outline-variant bg-surface-container-low md:col-span-5">
                    <div className="flex items-center justify-between border-b border-outline-variant bg-surface-container-highest px-4 py-3">
                        <h3 className="font-label-caps text-label-caps flex items-center gap-2 uppercase tracking-wider text-on-surface-variant">
                            <span className="material-symbols-outlined text-[14px]">terminal</span>
                            {t("scanner.liveTraversalLog")}
                        </h3>
                        {status === "running" && (
                            <span className="font-code-sm text-code-sm rounded border border-secondary/20 bg-secondary/10 px-2 py-0.5 text-secondary">
                                {t("scanner.active")}
                            </span>
                        )}
                    </div>
                    <div className="flex-1 overflow-hidden">
                        <ScanEventLog events={recentEvents} />
                    </div>
                </div>

                <div className="col-span-12 flex flex-col gap-2 md:col-span-3">
                    <StatCard
                        label={t("scanner.filesProcessed")}
                        value={String(stats?.files_scanned ?? 0)}
                        icon="description"
                    />
                    <StatCard
                        label={t("scanner.directories")}
                        value={String(stats?.directories_scanned ?? 0)}
                        icon="folder_open"
                    />
                    <StatCard
                        label={t("scanner.elapsedTime")}
                        value={formatDuration(elapsedSeconds)}
                        icon="timer"
                    />
                    <StatCard
                        label={t("scanner.throughput")}
                        value={t("scanner.throughputValue", { count: throughputPerSecond })}
                        icon="speed"
                        accent
                    />
                    <StatCard
                        label={t("scanner.readSpeed")}
                        value={t("scanner.readSpeedValue", { value: formatBytes(readSpeed) })}
                        icon="speed"
                        accent
                    />
                </div>
            </div>
        </div>
    );
}

function StatCard({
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
        <div className="flex flex-1 flex-col justify-center rounded-lg border border-outline-variant bg-surface-container-low p-4">
            <span className="font-label-caps text-label-caps mb-1 uppercase tracking-wider text-on-surface-variant">
                {label}
            </span>
            <div className="flex items-end justify-between">
                <span
                    className={`font-headline-md text-headline-md ${accent ? "text-secondary" : "text-on-surface"}`}
                >
                    {value}
                </span>
                <span
                    className={`material-symbols-outlined ${accent ? "text-secondary" : "text-outline"}`}
                >
                    {icon}
                </span>
            </div>
        </div>
    );
}
