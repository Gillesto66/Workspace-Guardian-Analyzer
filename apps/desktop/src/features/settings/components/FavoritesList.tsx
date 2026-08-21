import { useEffect } from "react";
import { useTranslation } from "react-i18next";

import { useFavoritesStore } from "@/stores/favoritesStore";

export function FavoritesList() {
    const { t } = useTranslation();
    const { favorites, load, toggle } = useFavoritesStore();

    useEffect(() => {
        void load();
    }, [load]);

    const paths = [...favorites];

    return (
        <section className="rounded-lg border border-outline-variant bg-surface-container-low p-6">
            <h3 className="font-label-caps text-label-caps mb-4 uppercase tracking-wider text-on-surface-variant">
                {t("settings.favoritesTitle")}
            </h3>
            {paths.length === 0 ? (
                <p className="font-body-md text-body-md text-on-surface-variant">
                    {t("settings.favoritesEmpty")}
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
                                aria-label={t("settings.favoritesRemove")}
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
