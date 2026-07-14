import { useTranslation } from "react-i18next";

import { STORAGE_KEY, SUPPORTED_LOCALES, type SupportedLocale } from "@/app/i18n";

export { SUPPORTED_LOCALES };
export type { SupportedLocale };

/**
 * Réactivité fournie par `react-i18next` lui-même (pas de Context maison dupliqué) : `useTranslation`
 * se ré-abonne déjà aux changements de langue de l'instance `i18next` globale initialisée dans
 * `app/i18n.ts`. Seule la persistance dans `localStorage` (choix explicite via les Réglages, jamais deviné
 * — voir docs/08-dependances.md) est ajoutée ici.
 */
export function useLocale(): {
    locale: SupportedLocale;
    setLocale: (locale: SupportedLocale) => void;
} {
    const { i18n } = useTranslation();

    const setLocale = (locale: SupportedLocale) => {
        window.localStorage.setItem(STORAGE_KEY, locale);
        void i18n.changeLanguage(locale);
    };

    const locale = SUPPORTED_LOCALES.includes(i18n.language as SupportedLocale)
        ? (i18n.language as SupportedLocale)
        : "en";

    return { locale, setLocale };
}
