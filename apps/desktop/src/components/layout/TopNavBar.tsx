import type { ReactNode } from "react";
import { useTranslation } from "react-i18next";

import { useOnboardingStore } from "@/stores/onboardingStore";

interface TopNavBarProps {
    /** Contenu central optionnel (barre de recherche, fil d'ariane) — spécifique à chaque écran. */
    children?: ReactNode;
}

export function TopNavBar({ children }: TopNavBarProps) {
    const { t } = useTranslation();
    const openTutorial = useOnboardingStore((state) => state.open);

    return (
        <header className="bg-surface fixed right-0 top-0 z-40 flex h-16 w-[calc(100%-240px)] items-center justify-between border-b border-outline-variant px-margin-desktop">
            <div className="flex items-center gap-4">
                <h2 className="font-headline-lg text-headline-lg font-black tracking-tight text-primary">
                    {t("app.title")}
                </h2>
            </div>
            <div className="flex flex-1 items-center justify-end gap-6">
                {children}
                <div className="flex items-center gap-4 border-l border-outline-variant/30 pl-4 text-on-surface-variant">
                    <button
                        type="button"
                        className="opacity-80 transition-colors duration-150 hover:text-primary hover:opacity-100"
                        aria-label={t("topNav.notifications")}
                    >
                        <span className="material-symbols-outlined">notifications</span>
                    </button>
                    <button
                        type="button"
                        onClick={openTutorial}
                        className="opacity-80 transition-colors duration-150 hover:text-primary hover:opacity-100"
                        aria-label={t("topNav.help")}
                    >
                        <span className="material-symbols-outlined">help_outline</span>
                    </button>
                </div>
            </div>
        </header>
    );
}
