import { useState } from "react";
import { useTranslation } from "react-i18next";

import { Button } from "@/components/ui/button";
import { Checkbox } from "@/components/ui/checkbox";
import { Card, Tag } from "@/features/toolkit/components/ToolkitParts";
import { formatBytes } from "@/lib/formatters";
import type { RamAction, RamPlan } from "@/lib/toolkitTypes";

/**
 * Plan du nettoyage intelligent. Les veilles, réversibles, sont pré-cochées ; une fermeture ne l'est jamais
 * et doit être choisie une par une.
 */
export function RamPlanCard({
    plan,
    busy,
    onCancel,
    onApply,
}: {
    plan: RamPlan;
    busy: boolean;
    onCancel: () => void;
    onApply: (actions: RamAction[]) => void;
}) {
    const { t } = useTranslation();
    const [selected, setSelected] = useState(
        () =>
            new Set(
                plan.items.filter((item) => item.action === "sleep").map((item) => item.app_id),
            ),
    );
    const chosen = plan.items.filter((item) => selected.has(item.app_id));
    const estimated = chosen.reduce((sum, item) => sum + item.estimated_bytes, 0);

    function toggle(id: string, checked: boolean) {
        setSelected((current) => {
            const next = new Set(current);
            if (checked) next.add(id);
            else next.delete(id);
            return next;
        });
    }

    return (
        <Card className="border-primary/40 p-0">
            <section aria-label={t("toolkit.ram.planTitle")} data-testid="ram-plan">
                <div className="px-5 pt-5">
                    <h3 className="font-headline-md text-headline-md text-on-surface">
                        {t("toolkit.ram.planTitle")}
                    </h3>
                    <p className="font-body-md mt-1 text-sm text-on-surface-variant">
                        {plan.items.length === 0
                            ? t("toolkit.ram.planEmpty")
                            : t("toolkit.ram.planHint")}
                    </p>
                </div>
                <ul className="mt-3 divide-y divide-outline-variant/40">
                    {plan.items.map((item) => (
                        <li key={item.app_id} className="flex items-center gap-4 px-5 py-3">
                            <Checkbox
                                checked={selected.has(item.app_id)}
                                onCheckedChange={(checked) => toggle(item.app_id, checked === true)}
                                aria-label={item.name}
                            />
                            <div className="min-w-0 flex-1">
                                <p className="flex flex-wrap items-center gap-2 font-body-md text-body-md text-on-surface">
                                    {item.name}
                                    <Tag tone={item.action === "close" ? "warning" : "primary"}>
                                        {t(`toolkit.ram.planAction.${item.action}`)}
                                    </Tag>
                                </p>
                                <p className="font-body-md text-xs text-on-surface-variant">
                                    {item.reasons
                                        .map((reason) => t(`toolkit.ram.reasons.${reason}`))
                                        .join(" · ")}
                                </p>
                            </div>
                            <span className="font-code-sm shrink-0 text-on-surface">
                                ~ {formatBytes(item.estimated_bytes)}
                            </span>
                        </li>
                    ))}
                </ul>
                <div className="flex flex-wrap justify-end gap-2 px-5 py-4">
                    <Button variant="secondary" onClick={onCancel}>
                        {t("toolkit.space.cancel")}
                    </Button>
                    {plan.items.length > 0 && (
                        <Button
                            disabled={busy || chosen.length === 0}
                            onClick={() =>
                                onApply(
                                    chosen.map((item) => ({
                                        app_id: item.app_id,
                                        kind: item.action,
                                    })),
                                )
                            }
                        >
                            {t("toolkit.ram.applyPlan", { size: formatBytes(estimated) })}
                        </Button>
                    )}
                </div>
            </section>
        </Card>
    );
}
