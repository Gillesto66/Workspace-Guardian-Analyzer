import { useState } from "react";
import { useQuery } from "@tanstack/react-query";
import { useTranslation } from "react-i18next";

import { Button } from "@/components/ui/button";
import { RamAppRow } from "@/features/toolkit/components/RamAppRow";
import {
    RamConfirmDialog,
    type RamConfirmation,
} from "@/features/toolkit/components/RamConfirmDialog";
import { RamGauge } from "@/features/toolkit/components/RamGauge";
import { RamPlanCard } from "@/features/toolkit/components/RamPlanCard";
import { RamReportBanner } from "@/features/toolkit/components/RamReportBanner";
import { RamWatchCard } from "@/features/toolkit/components/RamWatchCard";
import {
    Card,
    DetailsToggle,
    ErrorNote,
    ToolkitHeader,
} from "@/features/toolkit/components/ToolkitParts";
import { TOOLKIT_KEYS, useToolkitMutation } from "@/features/toolkit/useToolkitQueries";
import { formatBytes } from "@/lib/formatters";
import {
    applyRam,
    loadRamOverview,
    loadRamPlan,
    setRamPermission,
    setRamSettings,
    wakeApp,
} from "@/lib/toolkitClient";
import type { AutoPermission, RamAction, RamPlan, RamReport, RunningApp } from "@/lib/toolkitTypes";

const REFRESH_MS = 5000;
const VISIBLE_ROWS = 12;

/**
 * « Libérer de la RAM » : veille, gel et fermeture par application, et nettoyage intelligent. La veille est
 * réversible et s'exécute en un clic ; geler et fermer passent toujours par une confirmation.
 */
export function RamPage() {
    const { t } = useTranslation();
    const [confirmation, setConfirmation] = useState<RamConfirmation | null>(null);
    const [plan, setPlan] = useState<RamPlan | null>(null);
    const [report, setReport] = useState<RamReport | null>(null);
    const [showAll, setShowAll] = useState(false);

    const overview = useQuery({
        queryKey: TOOLKIT_KEYS.ram,
        queryFn: loadRamOverview,
        refetchInterval: REFRESH_MS,
    });
    const preparePlan = useToolkitMutation(() => loadRamPlan(), []);
    const apply = useToolkitMutation(
        (actions: RamAction[]) => applyRam(actions),
        [TOOLKIT_KEYS.ram],
    );
    const wake = useToolkitMutation((id: string) => wakeApp(id), [TOOLKIT_KEYS.ram]);
    const permission = useToolkitMutation(
        ({ id, value }: { id: string; value: AutoPermission }) => setRamPermission(id, value),
        [TOOLKIT_KEYS.ram],
    );
    const settings = useToolkitMutation(setRamSettings, [
        TOOLKIT_KEYS.ram,
        TOOLKIT_KEYS.ramSettings,
    ]);

    const apps = overview.data?.apps ?? [];
    const available = apps.filter((app) => app.protection === null);
    const protectedApps = apps.filter((app) => app.protection !== null);
    const rows = showAll ? available : available.slice(0, VISIBLE_ROWS);
    const busy = apply.isPending || wake.isPending;

    async function execute(actions: RamAction[]) {
        setConfirmation(null);
        setPlan(null);
        setReport(await apply.mutateAsync(actions));
    }

    function request(app: RunningApp, kind: RamAction["kind"]) {
        if (kind === "sleep") {
            void execute([{ app_id: app.id, kind }]);
        } else {
            setConfirmation({ appId: app.id, name: app.name, kind });
        }
    }

    return (
        <div className="space-y-6">
            <ToolkitHeader
                icon="memory"
                title={t("toolkit.packs.free-memory.title")}
                subtitle={t("toolkit.ram.intro")}
                action={
                    <Button
                        size="lg"
                        disabled={preparePlan.isPending || busy}
                        onClick={() =>
                            preparePlan.mutate(undefined, {
                                onSuccess: (next) => {
                                    setReport(null);
                                    setPlan(next);
                                },
                            })
                        }
                    >
                        <span className="material-symbols-outlined">auto_awesome</span>
                        {preparePlan.isPending
                            ? t("toolkit.common.loading")
                            : t("toolkit.ram.smartClean")}
                    </Button>
                }
            />

            {overview.data && (
                <div className="grid grid-cols-1 gap-gutter lg:grid-cols-2">
                    <RamGauge
                        usage={overview.data.usage}
                        threshold={overview.data.settings.threshold_percent}
                    />
                    <RamWatchCard
                        settings={overview.data.settings}
                        disabled={settings.isPending}
                        onChange={(next) => settings.mutate(next)}
                    />
                </div>
            )}

            <ErrorNote
                error={
                    overview.error ??
                    apply.error ??
                    wake.error ??
                    permission.error ??
                    settings.error ??
                    preparePlan.error
                }
            />
            {report && (
                <RamReportBanner
                    report={report}
                    onForce={(appId, name) => setConfirmation({ appId, name, kind: "force-close" })}
                />
            )}
            {plan && (
                <RamPlanCard
                    plan={plan}
                    busy={busy}
                    onCancel={() => setPlan(null)}
                    onApply={(actions) => void execute(actions)}
                />
            )}

            <Card className="p-0">
                <h3 className="font-label-caps text-label-caps px-5 pt-5 uppercase tracking-wider text-on-surface-variant">
                    {t("toolkit.ram.running")}
                </h3>
                {overview.isLoading && (
                    <p className="font-body-md p-5 text-on-surface-variant">
                        {t("toolkit.common.loading")}
                    </p>
                )}
                <ul className="divide-y divide-outline-variant/40">
                    {rows.map((app) => (
                        <RamAppRow
                            key={app.id}
                            app={app}
                            totalBytes={overview.data?.usage.total_bytes ?? 0}
                            busy={busy}
                            onAction={(kind) => request(app, kind)}
                            onWake={() => wake.mutate(app.id)}
                            onPermission={(value) => permission.mutate({ id: app.id, value })}
                        />
                    ))}
                </ul>
                <div className="flex flex-wrap items-start justify-between gap-3 border-t border-outline-variant/40 px-5 py-4">
                    <DetailsToggle
                        label={t("toolkit.ram.protected", {
                            count: protectedApps.length,
                            size: formatBytes(
                                protectedApps.reduce((sum, app) => sum + app.memory_bytes, 0),
                            ),
                        })}
                    >
                        <p>{t("toolkit.ram.protectedHint")}</p>
                        <p className="font-code-sm break-words">
                            {protectedApps.map((app) => app.id).join(" · ")}
                        </p>
                    </DetailsToggle>
                    {available.length > VISIBLE_ROWS && (
                        <Button
                            variant="ghost"
                            size="compact"
                            onClick={() => setShowAll((value) => !value)}
                        >
                            {showAll
                                ? t("toolkit.ram.showLess")
                                : t("toolkit.ram.showAll", { count: available.length })}
                        </Button>
                    )}
                </div>
            </Card>

            <RamConfirmDialog
                confirmation={confirmation}
                onCancel={() => setConfirmation(null)}
                onConfirm={({ appId, kind }) => void execute([{ app_id: appId, kind }])}
            />
        </div>
    );
}
