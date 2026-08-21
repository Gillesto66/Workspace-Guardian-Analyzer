import { useEffect } from "react";
import { useTranslation } from "react-i18next";

import { Button } from "@/components/ui/button";
import { openDirectoryDialog } from "@/lib/dialogClient";
import { useExclusionsStore } from "@/stores/exclusionsStore";

export function ExclusionsList() {
    const { t } = useTranslation();
    const { exclusions, load, toggle } = useExclusionsStore();

    useEffect(() => {
        void load();
    }, [load]);

    async function handleAdd() {
        const selection = await openDirectoryDialog();
        if (selection) {
            await toggle(selection);
        }
    }

    const paths = [...exclusions];

    return (
        <section className="rounded-lg border border-outline-variant bg-surface-container-low p-6">
            <div className="mb-4 flex items-center justify-between">
                <h3 className="font-label-caps text-label-caps uppercase tracking-wider text-on-surface-variant">
                    {t("settings.exclusionsTitle")}
                </h3>
                <Button size="compact" variant="secondary" onClick={() => void handleAdd()}>
                    <span className="material-symbols-outlined text-[16px]">add</span>
                    {t("settings.exclusionsAddPath")}
                </Button>
            </div>
            {paths.length === 0 ? (
                <p className="font-body-md text-body-md text-on-surface-variant">
                    {t("settings.exclusionsEmpty")}
                </p>
            ) : (
                <ul className="space-y-2">
                    {paths.map((path) => (
                        <li
                            key={path}
                            className="flex items-center justify-between rounded border border-outline-variant/50 px-3 py-2"
                        >
                            <span className="font-code-sm text-code-sm truncate text-on-surface-variant">
                                {path}
                            </span>
                            <button
                                type="button"
                                onClick={() => void toggle(path)}
                                aria-label={t("settings.exclusionsRemove")}
                                className="text-outline hover:text-error"
                            >
                                <span className="material-symbols-outlined text-[18px]">close</span>
                            </button>
                        </li>
                    ))}
                </ul>
            )}
        </section>
    );
}
