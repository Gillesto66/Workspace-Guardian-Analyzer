import { useState } from "react";
import { useQuery } from "@tanstack/react-query";
import { useTranslation } from "react-i18next";

import { Button } from "@/components/ui/button";
import { ActionTags, DetailsToggle, ErrorNote } from "@/features/toolkit/components/ToolkitParts";
import { useItemText } from "@/features/toolkit/toolkitModel";
import { TOOLKIT_KEYS, useToolkitMutation } from "@/features/toolkit/useToolkitQueries";
import { formatDuration } from "@/lib/formatters";
import { listMaintenance, runMaintenance } from "@/lib/toolkitClient";
import type { ActionPack, MaintenanceDescriptor, MaintenanceOutcome } from "@/lib/toolkitTypes";

/** Opérations ponctuelles d'un pack (réparation, alimentation, Explorateur…). */
export function MaintenanceList({ pack }: { pack: ActionPack }) {
    const { t } = useTranslation();
    const { data } = useQuery({
        queryKey: TOOLKIT_KEYS.maintenance(pack),
        queryFn: () => listMaintenance(pack),
    });
    if (!data || data.length === 0) return null;

    return (
        <section className="space-y-3">
            <h3 className="font-label-caps text-label-caps uppercase tracking-wider text-on-surface-variant">
                {t("toolkit.pack.actions")}
            </h3>
            <ul className="card-level-1 divide-y divide-outline-variant/40 rounded-xl">
                {data.map((action) => (
                    <MaintenanceRow key={action.id} action={action} />
                ))}
            </ul>
        </section>
    );
}

function MaintenanceRow({ action }: { action: MaintenanceDescriptor }) {
    const { t } = useTranslation();
    const itemText = useItemText();
    const text = itemText(action.id, action.label, action.description);
    const [outcome, setOutcome] = useState<MaintenanceOutcome | null>(null);
    const run = useToolkitMutation(() => runMaintenance(action.id), [TOOLKIT_KEYS.health]);

    async function handleRun() {
        setOutcome(await run.mutateAsync(undefined));
    }

    return (
        <li className="px-5 py-4">
            <div className="flex items-start gap-4">
                <div className="min-w-0 flex-1 space-y-1">
                    <div className="flex flex-wrap items-center gap-2">
                        <span className="font-body-md text-body-md font-medium text-on-surface">
                            {text.label}
                        </span>
                        <ActionTags
                            admin={action.requires_admin}
                            restart={action.requires_restart}
                        />
                    </div>
                    <DetailsToggle>
                        <p>{text.description}</p>
                        <p>
                            {t("toolkit.pack.estimated", {
                                duration: formatDuration(action.estimated_seconds),
                            })}
                        </p>
                    </DetailsToggle>
                </div>
                <Button
                    variant="secondary"
                    disabled={run.isPending}
                    onClick={() => void handleRun()}
                >
                    <span className="material-symbols-outlined text-[18px]">
                        {outcome?.success ? "check" : "play_arrow"}
                    </span>
                    {run.isPending
                        ? t("toolkit.common.running")
                        : outcome?.success
                          ? t("toolkit.common.done")
                          : t("toolkit.common.run")}
                </Button>
            </div>
            <ErrorNote error={run.error} />
            {outcome && (
                <div className="mt-3 space-y-2">
                    {outcome.success && action.requires_restart && (
                        <p className="font-body-md text-sm text-tertiary">
                            {t("toolkit.pack.restartHint")}
                        </p>
                    )}
                    {outcome.output && (
                        <DetailsToggle>
                            <pre className="font-code-sm max-h-60 overflow-auto whitespace-pre-wrap rounded-lg bg-surface-container p-3 text-xs">
                                {outcome.output}
                            </pre>
                        </DetailsToggle>
                    )}
                </div>
            )}
        </li>
    );
}
