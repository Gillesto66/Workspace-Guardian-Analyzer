import { useTranslation } from "react-i18next";

import { ExclusionsList } from "@/features/settings/components/ExclusionsList";
import { FavoritesList } from "@/features/settings/components/FavoritesList";
import { LocaleSection } from "@/features/settings/components/LocaleSection";
import { ThemeSection } from "@/features/settings/components/ThemeSection";

export function SettingsPage() {
    const { t } = useTranslation();

    return (
        <div className="max-w-3xl space-y-6">
            <div>
                <h2 className="font-headline-md text-headline-md text-on-surface">
                    {t("settings.title")}
                </h2>
                <p className="font-body-md text-body-md mt-1 text-on-surface-variant">
                    {t("settings.subtitle")}
                </p>
            </div>
            <ThemeSection />
            <LocaleSection />
            <ExclusionsList />
            <FavoritesList />
        </div>
    );
}
