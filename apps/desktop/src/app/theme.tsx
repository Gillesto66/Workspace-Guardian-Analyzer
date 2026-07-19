import { createContext, useContext, useEffect, useMemo, useState, type ReactNode } from "react";

import { getAccessibleAccentColors, type AccentColor } from "@/app/accentColors";

export type ThemePreference = "light" | "dark" | "system";

interface ThemeContextValue {
    preference: ThemePreference;
    setPreference: (preference: ThemePreference) => void;
    accent: AccentColor;
    setAccent: (accent: AccentColor) => void;
}

const ThemeContext = createContext<ThemeContextValue | null>(null);

const STORAGE_KEY = "workspace-guardian.theme";
const ACCENT_STORAGE_KEY = "workspace-guardian.accent";
const DEFAULT_ACCENT: AccentColor = "blue";

function resolvesToDark(preference: ThemePreference): boolean {
    if (preference === "system") {
        return window.matchMedia("(prefers-color-scheme: dark)").matches;
    }
    return preference === "dark";
}

function storedAccent(): AccentColor {
    const stored = window.localStorage.getItem(ACCENT_STORAGE_KEY);
    // N'accepte que les couleurs qui passent encore la validation de contraste (docs/09-roadmap-v2.md
    // Phase 10) : une valeur stockée par une version antérieure dont les jetons auraient changé retombe
    // sur le défaut plutôt que d'appliquer un accent non garanti.
    const accessible = getAccessibleAccentColors();
    return accessible.includes(stored as AccentColor) ? (stored as AccentColor) : DEFAULT_ACCENT;
}

export function ThemeProvider({ children }: { children: ReactNode }) {
    const [preference, setPreferenceState] = useState<ThemePreference>(() => {
        const stored = window.localStorage.getItem(STORAGE_KEY);
        return stored === "light" || stored === "dark" || stored === "system" ? stored : "dark";
    });
    const [accent, setAccentState] = useState<AccentColor>(storedAccent);

    useEffect(() => {
        const root = document.documentElement;
        const applyDark = (isDark: boolean) => root.classList.toggle("dark", isDark);
        applyDark(resolvesToDark(preference));

        if (preference !== "system") {
            return;
        }
        const media = window.matchMedia("(prefers-color-scheme: dark)");
        const listener = (event: MediaQueryListEvent) => applyDark(event.matches);
        media.addEventListener("change", listener);
        return () => media.removeEventListener("change", listener);
    }, [preference]);

    useEffect(() => {
        // `blue` est la couleur primaire par défaut de globals.css : aucun attribut nécessaire pour elle
        // (voir le commentaire de `accentColors.ts`), seules les 3 autres portent `data-accent`.
        if (accent === "blue") {
            document.documentElement.removeAttribute("data-accent");
        } else {
            document.documentElement.setAttribute("data-accent", accent);
        }
    }, [accent]);

    const setPreference = (next: ThemePreference) => {
        window.localStorage.setItem(STORAGE_KEY, next);
        setPreferenceState(next);
    };

    const setAccent = (next: AccentColor) => {
        window.localStorage.setItem(ACCENT_STORAGE_KEY, next);
        setAccentState(next);
    };

    const value = useMemo(
        () => ({ preference, setPreference, accent, setAccent }),
        [preference, accent],
    );

    return <ThemeContext.Provider value={value}>{children}</ThemeContext.Provider>;
}

export function useTheme(): ThemeContextValue {
    const context = useContext(ThemeContext);
    if (!context) {
        throw new Error("useTheme must be used within a ThemeProvider");
    }
    return context;
}
