import { Link } from "react-router-dom";
import { useTranslation } from "react-i18next";

import { Button } from "@/components/ui/button";
import { ScoreRing } from "@/features/toolkit/components/ScoreRing";
import { ErrorNote } from "@/features/toolkit/components/ToolkitParts";
import { PACKS } from "@/features/toolkit/toolkitModel";
import { useHealthReport } from "@/features/toolkit/useToolkitQueries";
import { formatBytes } from "@/lib/formatters";

const QUICK_PACKS = [
    "check-health",
    "free-space",
    "free-memory",
    "speed-up",
    "privacy",
    "repair",
] as const;

/**
 * Bandeau "Mon PC" du tableau de bord et du hub : score, trois chiffres clés, accès direct aux packs les
 * plus utilisés. Le bilan n'est lancé que sur demande ("Vérifier maintenant") puis gardé en cache.
 */
export function PcStatusStrip() {
    const { t } = useTranslation();
    const { data: report, refetch, isFetching, error } = useHealthReport();
    const systemDisk = report?.snapshot.disks.find((disk) => disk.is_system);
    const issues = report?.checks.filter(
        (check) => check.status === "warning" || check.status === "critical",
    ).length;

    return (
        <section className="card-level-1 rounded-xl p-6" data-testid="pc-status-strip">
            <div className="flex flex-wrap items-center gap-6">
                <ScoreRing
                    score={report?.score ?? null}
                    size={104}
                    label={t("toolkit.health.score")}
                />
                <div className="min-w-[220px] flex-1">
                    <p className="font-label-caps text-label-caps uppercase tracking-wider text-on-surface-variant">
                        {t("toolkit.dashboard.eyebrow")}
                    </p>
                    <h3 className="font-headline-md text-headline-md text-on-surface">
                        {report
                            ? `${t(`toolkit.health.grades.${report.grade}`)} · ${report.snapshot.hostname}`
                            : t("toolkit.dashboard.title")}
                    </h3>
                    <p className="font-body-md text-body-md mt-1 text-on-surface-variant">
                        {report
                            ? [
                                  systemDisk &&
                                      `${systemDisk.mount_point} ${formatBytes(systemDisk.available_bytes)}`,
                                  `RAM ${Math.round((report.snapshot.memory_used_bytes / Math.max(report.snapshot.memory_total_bytes, 1)) * 100)} %`,
                                  issues
                                      ? t("toolkit.health.issues", { count: issues })
                                      : t("toolkit.health.noIssues"),
                              ]
                                  .filter(Boolean)
                                  .join(" · ")
                            : t("toolkit.health.intro")}
                    </p>
                </div>
                <div className="flex flex-wrap gap-2">
                    <Button onClick={() => void refetch()} disabled={isFetching}>
                        <span className="material-symbols-outlined text-[18px]">monitor_heart</span>
                        {isFetching
                            ? t("toolkit.health.running")
                            : report
                              ? t("toolkit.health.rerun")
                              : t("toolkit.dashboard.check")}
                    </Button>
                    {report && (
                        <Button variant="secondary" asChild>
                            <Link to="/toolkit/health">{t("toolkit.health.present")}</Link>
                        </Button>
                    )}
                </div>
            </div>
            <ErrorNote error={error} />
            <nav className="mt-5 flex flex-wrap gap-2" aria-label={t("toolkit.title")}>
                {QUICK_PACKS.map((pack) => {
                    const meta = PACKS.find((entry) => entry.pack === pack);
                    if (!meta) return null;
                    return (
                        <Link
                            key={pack}
                            to={meta.to}
                            className="inline-flex items-center gap-2 rounded-full border border-outline-variant px-3 py-1.5 font-body-md text-sm text-on-surface transition-colors duration-150 hover:border-primary hover:text-primary"
                        >
                            <span className="material-symbols-outlined text-[16px]">
                                {meta.icon}
                            </span>
                            {t(`toolkit.packs.${pack}.title`)}
                        </Link>
                    );
                })}
                <Link
                    to="/toolkit"
                    className="inline-flex items-center gap-1 px-2 py-1.5 font-body-md text-sm text-primary hover:underline"
                >
                    {t("toolkit.dashboard.openToolkit")}
                    <span className="material-symbols-outlined text-[16px]">arrow_forward</span>
                </Link>
            </nav>
        </section>
    );
}
