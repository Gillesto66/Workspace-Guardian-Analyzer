import { useTranslation } from "react-i18next";

import { Button } from "@/components/ui/button";
import { useOnboardingStore } from "@/stores/onboardingStore";

export function TutorialSection() {
    const { t } = useTranslation();
    const openTutorial = useOnboardingStore((state) => state.open);

    return (
        <section className="rounded-lg border border-outline-variant bg-surface-container-low p-6">
            <h3 className="font-label-caps text-label-caps mb-1 uppercase tracking-wider text-on-surface-variant">
                {t("settings.tutorialTitle")}
            </h3>
            <p className="font-body-md text-body-md mb-4 text-on-surface-variant">
                {t("settings.tutorialSubtitle")}
            </p>
            <Button variant="secondary" onClick={openTutorial}>
                <span className="material-symbols-outlined text-sm">help_outline</span>
                {t("settings.tutorialReplay")}
            </Button>
        </section>
    );
}
