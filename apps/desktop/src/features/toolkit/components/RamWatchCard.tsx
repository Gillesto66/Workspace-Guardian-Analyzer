import { useTranslation } from "react-i18next";

import { Switch } from "@/components/ui/switch";
import { Card } from "@/features/toolkit/components/ToolkitParts";
import type { MemorySettings } from "@/lib/toolkitTypes";

const THRESHOLDS = [70, 75, 80, 85, 90, 95];

/** Surveillance semi-automatique : désactivée par défaut, active seulement tant que l'application est
 * ouverte. */
export function RamWatchCard({
    settings,
    disabled,
    onChange,
}: {
    settings: MemorySettings;
    disabled: boolean;
    onChange: (next: MemorySettings) => void;
}) {
    const { t } = useTranslation();
    // Un seuil réglé en ligne de commande peut être hors de la liste proposée.
    const thresholds = THRESHOLDS.includes(settings.threshold_percent)
        ? THRESHOLDS
        : [...THRESHOLDS, settings.threshold_percent].sort((left, right) => left - right);

    return (
        <Card className="space-y-4">
            <div className="flex items-start justify-between gap-4">
                <div>
                    <label
                        htmlFor="ram-watch"
                        className="font-body-md text-body-md font-medium text-on-surface"
                    >
                        {t("toolkit.ram.watch")}
                    </label>
                    <p className="font-body-md mt-1 text-sm text-on-surface-variant">
                        {t("toolkit.ram.watchHint")}
                    </p>
                </div>
                <Switch
                    id="ram-watch"
                    checked={settings.watch_enabled}
                    disabled={disabled}
                    onCheckedChange={(watch_enabled) => onChange({ ...settings, watch_enabled })}
                />
            </div>
            <label className="font-body-md flex items-center justify-between gap-4 text-sm text-on-surface">
                {t("toolkit.ram.thresholdLabel")}
                <select
                    value={settings.threshold_percent}
                    disabled={disabled}
                    onChange={(event) =>
                        onChange({ ...settings, threshold_percent: Number(event.target.value) })
                    }
                    className="h-9 rounded-md border border-outline-variant bg-surface-container-lowest px-2 text-on-surface"
                >
                    {thresholds.map((percent) => (
                        <option key={percent} value={percent}>
                            {percent} %
                        </option>
                    ))}
                </select>
            </label>
        </Card>
    );
}
