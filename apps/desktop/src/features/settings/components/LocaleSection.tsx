import { useTranslation } from "react-i18next";

import { useLocale, type SupportedLocale } from "@/app/locale";

const OPTIONS: Array<{ value: SupportedLocale; labelKey: string }> = [
    { value: "en", labelKey: "settings.languageEnglish" },
    { value: "fr", labelKey: "settings.languageFrench" },
    { value: "es", labelKey: "settings.languageSpanish" },
];

export function LocaleSection() {
    const { t } = useTranslation();
    const { locale, setLocale } = useLocale();

    return (
        <section className="rounded-lg border border-outline-variant bg-surface-container-low p-6">
            <h3 className="font-label-caps text-label-caps mb-4 uppercase tracking-wider text-on-surface-variant">
                {t("settings.language")}
            </h3>
            <div className="flex gap-4">
                {OPTIONS.map((option) => (
                    <button
                        key={option.value}
                        type="button"
                        onClick={() => setLocale(option.value)}
                        className={`font-body-md text-body-md flex-1 rounded border px-4 py-2 transition-colors ${
                            locale === option.value
                                ? "border-primary bg-primary/10 font-bold text-primary"
                                : "border-outline-variant bg-surface-container-low text-on-surface-variant hover:border-primary/40"
                        }`}
                    >
                        {t(option.labelKey)}
                    </button>
                ))}
            </div>
        </section>
    );
}
