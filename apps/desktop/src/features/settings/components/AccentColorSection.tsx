import { useTranslation } from "react-i18next";

import { accentPreviewColor, getAccessibleAccentColors } from "@/app/accentColors";
import { useTheme } from "@/app/theme";

const LABEL_KEYS = {
    blue: "settings.accentBlue",
    green: "settings.accentGreen",
    purple: "settings.accentPurple",
    rose: "settings.accentRose",
} as const;

export function AccentColorSection() {
    const { t } = useTranslation();
    const { accent, setAccent } = useTheme();
    const options = getAccessibleAccentColors();

    return (
        <section className="rounded-lg border border-outline-variant bg-surface-container-low p-6">
            <h3 className="font-label-caps text-label-caps mb-4 uppercase tracking-wider text-on-surface-variant">
                {t("settings.accentColor")}
            </h3>
            <div className="flex gap-4">
                {options.map((option) => (
                    <button
                        key={option}
                        type="button"
                        onClick={() => setAccent(option)}
                        className={`font-body-md text-body-md flex flex-1 items-center justify-center gap-2 rounded border px-4 py-2 transition-colors ${
                            accent === option
                                ? "border-primary bg-primary/10 font-bold text-primary"
                                : "border-outline-variant bg-surface-container-low text-on-surface-variant hover:border-primary/40"
                        }`}
                    >
                        <span
                            className="h-3 w-3 rounded-full"
                            style={{ backgroundColor: accentPreviewColor(option) }}
                            aria-hidden="true"
                        />
                        {t(LABEL_KEYS[option])}
                    </button>
                ))}
            </div>
        </section>
    );
}
