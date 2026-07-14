import { useTranslation } from "react-i18next";

import { useTheme, type ThemePreference } from "@/app/theme";

const OPTIONS: Array<{ value: ThemePreference; labelKey: string }> = [
    { value: "light", labelKey: "settings.themeLight" },
    { value: "dark", labelKey: "settings.themeDark" },
    { value: "system", labelKey: "settings.themeSystem" },
];

export function ThemeSection() {
    const { t } = useTranslation();
    const { preference, setPreference } = useTheme();

    return (
        <section className="rounded-lg border border-outline-variant bg-surface-container-low p-6">
            <h3 className="font-label-caps text-label-caps mb-4 uppercase tracking-wider text-on-surface-variant">
                {t("settings.appearance")}
            </h3>
            <div className="flex gap-4">
                {OPTIONS.map((option) => (
                    <button
                        key={option.value}
                        type="button"
                        onClick={() => setPreference(option.value)}
                        className={`font-body-md text-body-md flex-1 rounded border px-4 py-2 transition-colors ${
                            preference === option.value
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
