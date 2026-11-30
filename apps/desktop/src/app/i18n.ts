import i18n from "i18next";
import { initReactI18next } from "react-i18next";

import en from "@/app/locales/en.json";
import es from "@/app/locales/es.json";
import fr from "@/app/locales/fr.json";
import toolkitEn from "@/app/locales/toolkit/en.json";
import toolkitEs from "@/app/locales/toolkit/es.json";
import toolkitFr from "@/app/locales/toolkit/fr.json";
import toolkitItemsEn from "@/app/locales/toolkit/items.en.json";
import toolkitItemsEs from "@/app/locales/toolkit/items.es.json";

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
        // Boîte à outils PC (docs/adr/0017) : dictionnaires séparés, fusionnés sous `toolkit`. Les libellés
        // d'éléments de catalogue (`toolkitItems`) n'existent qu'en anglais et en espagnol : en français, le
        // texte source fourni par le moteur est affiché tel quel (voir `features/toolkit/itemText.ts`).
        en: { translation: { ...en, toolkit: toolkitEn, toolkitItems: toolkitItemsEn } },
        fr: { translation: { ...fr, toolkit: toolkitFr } },
        es: { translation: { ...es, toolkit: toolkitEs, toolkitItems: toolkitItemsEs } },
    },
    lng: storedLocale(),
    fallbackLng: "en",
    interpolation: { escapeValue: false },
});

export default i18n;
