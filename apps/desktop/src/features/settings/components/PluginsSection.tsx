import { useEffect } from "react";
import { useTranslation } from "react-i18next";

import { Checkbox } from "@/components/ui/checkbox";
import { usePluginsStore } from "@/stores/pluginsStore";

export function PluginsSection() {
    const { t } = useTranslation();
    const { available, enabled, load, toggle } = usePluginsStore();

    useEffect(() => {
        void load();
    }, [load]);

    return (
        <section className="rounded-lg border border-outline-variant bg-surface-container-low p-6">
            <h3 className="font-label-caps text-label-caps mb-1 uppercase tracking-wider text-on-surface-variant">
                {t("settings.plugins")}
            </h3>
            <p className="font-body-md text-body-md mb-4 text-on-surface-variant">
                {t("settings.pluginsSubtitle")}
            </p>
            {available.length === 0 ? (
                <p className="font-body-md text-body-md text-on-surface-variant">
                    {t("settings.pluginsEmpty")}
                </p>
            ) : (
                <ul className="space-y-2">
                    {available.map((plugin) => {
                        const checkboxId = `plugin-${plugin.id}`;
                        return (
                            <li
                                key={plugin.id}
                                className="flex items-center justify-between rounded border border-outline-variant/50 px-3 py-2"
                            >
                                <div className="flex items-center gap-3">
                                    <Checkbox
                                        id={checkboxId}
                                        checked={enabled.has(plugin.id)}
                                        onCheckedChange={() => void toggle(plugin.id)}
                                        aria-label={t("settings.pluginsEnable")}
                                    />
                                    <label htmlFor={checkboxId} className="flex flex-col">
                                        <span className="font-body-md text-body-md text-on-surface">
                                            {plugin.name}
                                        </span>
                                        <span className="font-code-sm text-code-sm text-on-surface-variant">
                                            {t("settings.pluginsVersion", {
                                                version: plugin.version,
                                            })}
                                        </span>
                                    </label>
                                </div>
                                {!plugin.verified && (
                                    <span className="inline-flex items-center gap-1.5 rounded-full border border-error/30 bg-error-container/20 px-2 py-0.5">
                                        <span className="font-label-caps text-label-caps text-[10px] text-error">
                                            {t("settings.pluginsUnverified")}
                                        </span>
                                    </span>
                                )}
                            </li>
                        );
                    })}
                </ul>
            )}
        </section>
    );
}
