import { Navigate, useParams } from "react-router-dom";
import { useQuery } from "@tanstack/react-query";
import { useTranslation } from "react-i18next";

import { Button } from "@/components/ui/button";
import { MaintenanceList } from "@/features/toolkit/components/MaintenanceList";
import { TweakRow } from "@/features/toolkit/components/TweakRow";
import { ErrorNote, ToolkitHeader } from "@/features/toolkit/components/ToolkitParts";
import { isGenericPack, packMeta } from "@/features/toolkit/toolkitModel";
import { TOOLKIT_KEYS, useToolkitMutation } from "@/features/toolkit/useToolkitQueries";
import { applyRecommended, listTweaks } from "@/lib/toolkitClient";
import type { ActionPack } from "@/lib/toolkitTypes";

/** Pack de réglages et d'opérations ("Accélérer", "Vie privée", "Réparer", "Personnaliser"). */
export function PackPage() {
    const { pack } = useParams();
    if (!isGenericPack(pack)) return <Navigate to="/toolkit" replace />;
    return <PackView pack={pack} />;
}

function PackView({ pack }: { pack: ActionPack }) {
    const { t } = useTranslation();
    const tweaksKey = TOOLKIT_KEYS.tweaks(pack);
    const {
        data: tweaks,
        error,
        isLoading,
    } = useQuery({
        queryKey: tweaksKey,
        queryFn: () => listTweaks(pack),
    });
    const recommended = useToolkitMutation(() => applyRecommended(pack), [tweaksKey]);
    const pending = (tweaks ?? []).filter((tweak) => tweak.recommended && !tweak.enabled).length;
    const hasTweaks = (tweaks ?? []).length > 0;

    return (
        <div className="space-y-6">
            <ToolkitHeader
                icon={packMeta(pack).icon}
                title={t(`toolkit.packs.${pack}.title`)}
                subtitle={t(`toolkit.packs.${pack}.subtitle`)}
                action={
                    hasTweaks && (
                        <Button
                            size="lg"
                            disabled={pending === 0 || recommended.isPending}
                            onClick={() => recommended.mutate(undefined)}
                        >
                            <span className="material-symbols-outlined">auto_fix_high</span>
                            {recommended.isPending
                                ? t("toolkit.pack.applyingRecommended")
                                : pending === 0
                                  ? t("toolkit.pack.allApplied")
                                  : `${t("toolkit.pack.applyRecommended")} (${pending})`}
                        </Button>
                    )
                }
            />
            <ErrorNote error={error ?? recommended.error} />
            {isLoading && (
                <p className="font-body-md text-on-surface-variant">
                    {t("toolkit.common.loading")}
                </p>
            )}

            {hasTweaks && (
                <section className="space-y-3">
                    <h3 className="font-label-caps text-label-caps uppercase tracking-wider text-on-surface-variant">
                        {t("toolkit.pack.tweaks")}
                    </h3>
                    <ul className="card-level-1 divide-y divide-outline-variant/40 rounded-xl">
                        {(tweaks ?? []).map((tweak) => (
                            <TweakRow key={tweak.id} tweak={tweak} queryKey={tweaksKey} />
                        ))}
                    </ul>
                </section>
            )}

            <MaintenanceList pack={pack} />
            <p className="font-body-md text-sm text-on-surface-variant">
                {t("toolkit.common.adminNote")}
            </p>
        </div>
    );
}
