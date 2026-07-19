import i18n from "i18next";
import { initReactI18next } from "react-i18next";

import en from "@/app/locales/en.json";
import es from "@/app/locales/es.json";
import fr from "@/app/locales/fr.json";

export const STORAGE_KEY = "workspace-guardian.locale";
export type SupportedLocale = "en" | "fr" | "es";
export const SUPPORTED_LOCALES: SupportedLocale[] = ["en", "fr", "es"];

function storedLocale(): SupportedLocale {
    const stored = window.localStorage.getItem(STORAGE_KEY);
    return stored === "fr" || stored === "es" ? stored : "en";
}

// Dictionnaires statiques importés (pas de backend HTTP ni de détection navigateur) : une app desktop
// doit rester utilisable hors ligne, et le choix de langue est explicite via les Réglages, pas deviné
// (docs/08-dependances.md).
void i18n.use(initReactI18next).init({
    resources: {
        en: { translation: en },
        fr: { translation: fr },
        es: { translation: es },
    },
    lng: storedLocale(),
    fallbackLng: "en",
    interpolation: { escapeValue: false },
});

export default i18n;
