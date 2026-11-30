import { useState } from "react";
import { Link } from "react-router-dom";
import { useTranslation } from "react-i18next";

import { Button } from "@/components/ui/button";
import { HealthPresentation } from "@/features/toolkit/components/HealthPresentation";
import { ScoreRing } from "@/features/toolkit/components/ScoreRing";
import {
    Card,
    DetailsToggle,
    ErrorNote,
    ToolkitHeader,
} from "@/features/toolkit/components/ToolkitParts";
import { packMeta, STATUS_TONE, useMeasureText } from "@/features/toolkit/toolkitModel";
import { useHealthReport } from "@/features/toolkit/useToolkitQueries";
import { saveFileDialog } from "@/lib/dialogClient";
import { formatBytes, formatDate } from "@/lib/formatters";
import { writeTextFile } from "@/lib/tauriClient";
import { healthPresentation } from "@/lib/toolkitClient";
import type { HealthReport } from "@/lib/toolkitTypes";

/** "Vérifier l'état de mon PC" : score, contrôles, corrections en un clic, présentation animée. */
export function HealthPage() {
    const { t } = useTranslation();
    const measureText = useMeasureText();
    const { data: report, refetch, isFetching, error } = useHealthReport();
    const [presenting, setPresenting] = useState(false);
    const [exported, setExported] = useState(false);

    async function handleExport(current: HealthReport) {
        const path = await saveFileDialog(`etat-pc-${current.snapshot.hostname}.html`);
        if (!path) return;
        await writeTextFile(path, await healthPresentation(current));
        setExported(true);
    }

    return (
        <div className="space-y-6">
            <ToolkitHeader
                icon="monitor_heart"
                title={t("toolkit.packs.check-health.title")}
                subtitle={t("toolkit.health.intro")}
                action={
                    <Button onClick={() => void refetch()} disabled={isFetching} size="lg">
                        <span className="material-symbols-outlined">monitor_heart</span>
                        {isFetching
                            ? t("toolkit.health.running")
                            : report
                              ? t("toolkit.health.rerun")
                              : t("toolkit.health.run")}
                    </Button>
                }
            />
            <ErrorNote error={error} />

            {report && (
                <>
                    <Card className="flex flex-wrap items-center gap-8">
                        <ScoreRing
                            score={report.score}
                            size={140}
                            label={t("toolkit.health.score")}
                        />
                        <div className="min-w-[240px] flex-1 space-y-1">
                            <p className="font-headline-lg text-headline-lg text-on-surface">
                                {t(`toolkit.health.grades.${report.grade}`)}
                            </p>
                            <p className="font-body-md text-body-md text-on-surface-variant">
                                {report.snapshot.hostname} · {report.snapshot.os_name}
                            </p>
                            <p className="font-body-md text-sm text-on-surface-variant">
                                {t("toolkit.health.lastCheck", {
                                    date: formatDate(report.generated_at),
                                })}
                            </p>
                        </div>
                        <div className="flex flex-wrap gap-2">
                            <Button onClick={() => setPresenting(true)}>
                                <span className="material-symbols-outlined text-[18px]">
                                    slideshow
                                </span>
                                {t("toolkit.health.present")}
                            </Button>
                            <Button variant="secondary" onClick={() => void handleExport(report)}>
                                <span className="material-symbols-outlined text-[18px]">
                                    download
                                </span>
                                {t("toolkit.health.export")}
                            </Button>
                        </div>
                    </Card>
                    {exported && (
                        <p className="font-body-md text-sm text-secondary">
                            {t("toolkit.health.exported")}
                        </p>
                    )}

                    <Card>
                        <ul className="divide-y divide-outline-variant/40">
                            {report.checks.map((check) => (
                                <li
                                    key={check.id}
                                    className="flex flex-wrap items-center gap-4 py-3"
                                >
                                    <span
                                        className={`material-symbols-outlined ${STATUS_TONE[check.status]}`}
                                    >
                                        {check.status === "good"
                                            ? "check_circle"
                                            : check.status === "unknown"
                                              ? "help"
                                              : check.status === "warning"
                                                ? "warning"
                                                : "error"}
                                    </span>
                                    <span className="font-body-md text-body-md min-w-[200px] flex-1 text-on-surface">
                                        {t(`toolkit.health.checks.${check.id}`)}
                                    </span>
                                    <span className="font-code-sm text-on-surface-variant">
                                        {measureText(check.measure)}
                                    </span>
                                    <span
                                        className={`w-28 text-right text-sm font-semibold ${STATUS_TONE[check.status]}`}
                                    >
                                        {t(`toolkit.health.status.${check.status}`)}
                                    </span>
                                    {check.fix_pack &&
                                    (check.status === "warning" || check.status === "critical") ? (
                                        <Button variant="secondary" size="compact" asChild>
                                            <Link to={packMeta(check.fix_pack).to}>
                                                {t("toolkit.health.fix")}
                                            </Link>
                                        </Button>
                                    ) : (
                                        <span className="w-[88px]" aria-hidden />
                                    )}
                                </li>
                            ))}
                        </ul>
                        <div className="mt-4">
                            <DetailsToggle>
                                <p>
                                    {t("toolkit.health.slides.cpu")} : {report.snapshot.cpu_brand} ·{" "}
                                    {t("toolkit.health.slides.cores", {
                                        count: report.snapshot.cpu_cores,
                                    })}
                                </p>
                                <p>
                                    {t("toolkit.health.slides.memory")} :{" "}
                                    {formatBytes(report.snapshot.memory_used_bytes)} /{" "}
                                    {formatBytes(report.snapshot.memory_total_bytes)}
                                </p>
                                {report.snapshot.disks.map((disk) => (
                                    <p key={disk.mount_point}>
                                        {disk.mount_point} {disk.label} :{" "}
                                        {t("toolkit.health.slides.usedOf", {
                                            used: formatBytes(
                                                disk.total_bytes - disk.available_bytes,
                                            ),
                                            total: formatBytes(disk.total_bytes),
                                        })}
                                    </p>
                                ))}
                                <p>Windows {report.snapshot.os_version}</p>
                            </DetailsToggle>
                        </div>
                    </Card>
                </>
            )}

            {report && presenting && (
                <HealthPresentation report={report} onClose={() => setPresenting(false)} />
            )}
        </div>
    );
}
