import { useTranslation } from "react-i18next";

import { Card } from "@/features/toolkit/components/ToolkitParts";
import { usedPercent } from "@/features/toolkit/toolkitModel";
import { formatBytes } from "@/lib/formatters";
import { cn } from "@/lib/utils";
import type { MemoryUsage } from "@/lib/toolkitTypes";

/** RAM utilisée, avec le repère du seuil au-delà duquel le mode intelligent intervient. */
export function RamGauge({ usage, threshold }: { usage: MemoryUsage; threshold: number }) {
    const { t } = useTranslation();
    const percent = usedPercent(usage);
    const isOver = percent >= threshold;

    return (
        <Card>
            <p className="font-label-caps text-label-caps uppercase text-on-surface-variant">
                {t("toolkit.ram.used")}
            </p>
            <p
                className={`font-display-lg text-display-lg ${isOver ? "text-error" : "text-on-surface"}`}
            >
                {percent} %
            </p>
            <div
                role="meter"
                aria-label={t("toolkit.ram.used")}
                aria-valuenow={percent}
                aria-valuemin={0}
                aria-valuemax={100}
                className="relative mt-3 h-2 rounded-full bg-surface-variant"
            >
                <div
                    className={cn(
                        "h-2 rounded-full transition-[width] duration-300 motion-reduce:transition-none",
                        isOver ? "bg-error" : "bg-primary",
                    )}
                    style={{ width: `${percent}%` }}
                />
                <span
                    className="absolute -top-1 h-4 w-0.5 bg-on-surface"
                    style={{ left: `${threshold}%` }}
                    aria-hidden="true"
                />
            </div>
            <p className="font-body-md mt-3 text-sm text-on-surface-variant">
                {t("toolkit.ram.usedOf", {
                    used: formatBytes(usage.total_bytes - usage.available_bytes),
                    total: formatBytes(usage.total_bytes),
                })}{" "}
                · {t("toolkit.ram.threshold", { percent: threshold })}
            </p>
        </Card>
    );
}
