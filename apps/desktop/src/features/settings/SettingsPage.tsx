import { useTranslation } from "react-i18next";

import { AccentColorSection } from "@/features/settings/components/AccentColorSection";
import { DeletionBehaviorSection } from "@/features/settings/components/DeletionBehaviorSection";
import { ExclusionsList } from "@/features/settings/components/ExclusionsList";
import { FavoritesList } from "@/features/settings/components/FavoritesList";
import { LocaleSection } from "@/features/settings/components/LocaleSection";
import { NotificationsSection } from "@/features/settings/components/NotificationsSection";
import { PluginsSection } from "@/features/settings/components/PluginsSection";
import { ReportTemplateSection } from "@/features/settings/components/ReportTemplateSection";
import { ScanProfilesSection } from "@/features/settings/components/ScanProfilesSection";
import { ShortcutsSection } from "@/features/settings/components/ShortcutsSection";
import { ThemeSection } from "@/features/settings/components/ThemeSection";
import { TutorialSection } from "@/features/settings/components/TutorialSection";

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
            <AccentColorSection />
            <LocaleSection />
            <ExclusionsList />
            <FavoritesList />
            <DeletionBehaviorSection />
            <ScanProfilesSection />
            <ShortcutsSection />
            <ReportTemplateSection />
            <NotificationsSection />
            <PluginsSection />
            <TutorialSection />
        </div>
    );
}
