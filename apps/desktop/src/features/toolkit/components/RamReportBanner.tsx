import { useTranslation } from "react-i18next";

import { Button } from "@/components/ui/button";
import { usedPercent } from "@/features/toolkit/toolkitModel";
import { formatBytes } from "@/lib/formatters";
import type { RamReport } from "@/lib/toolkitTypes";

/** Résultat mesuré. Une application qui ne s'est pas fermée est dite telle quelle ; la forcer reste un choix
 * distinct, avec sa propre confirmation. */
export function RamReportBanner({
    report,
    onForce,
}: {
    report: RamReport;
    onForce: (appId: string, name: string) => void;
}) {
    const { t } = useTranslation();
    const succeeded = report.outcomes.filter((outcome) => outcome.success);
    const freed = succeeded.reduce((sum, outcome) => sum + outcome.freed_bytes, 0);

    return (
        <div
            role="status"
            className="space-y-2 rounded-xl border border-secondary/40 bg-secondary/5 p-4"
        >
            {succeeded.length > 0 && (
                <>
                    <p className="font-headline-md text-headline-md text-secondary">
                        {t("toolkit.ram.freed", { size: formatBytes(freed) })}
                    </p>
                    <p className="font-body-md text-sm text-on-surface-variant">
                        {t("toolkit.ram.beforeAfter", {
                            before: usedPercent(report.before),
                            after: usedPercent(report.after),
                        })}
                    </p>
                </>
            )}
            {report.outcomes
                .filter((outcome) => !outcome.success)
                .map((outcome) => (
                    <div
                        key={outcome.app_id}
                        className="flex flex-wrap items-center justify-between gap-3"
                    >
                        <p className="font-body-md text-sm text-on-surface">
                            {outcome.close_status
                                ? t(`toolkit.ram.closeStatus.${outcome.close_status}`, {
                                      name: outcome.name,
                                  })
                                : `${outcome.name} : ${outcome.message ?? ""}`}
                        </p>
                        {outcome.close_status && outcome.kind === "close" && (
                            <Button
                                variant="secondary"
                                size="compact"
                                onClick={() => onForce(outcome.app_id, outcome.name)}
                            >
                                {t("toolkit.ram.actions.force-close")}
                            </Button>
                        )}
                    </div>
                ))}
        </div>
    );
}
