import { createContext, useContext, useEffect, useMemo, useState, type ReactNode } from "react";

export type ThemePreference = "light" | "dark" | "system";

interface ThemeContextValue {
    preference: ThemePreference;
    setPreference: (preference: ThemePreference) => void;
}

const ThemeContext = createContext<ThemeContextValue | null>(null);

const STORAGE_KEY = "workspace-guardian.theme";

function resolvesToDark(preference: ThemePreference): boolean {
    if (preference === "system") {
        return window.matchMedia("(prefers-color-scheme: dark)").matches;
    }
    return preference === "dark";
}

export function ThemeProvider({ children }: { children: ReactNode }) {
    const [preference, setPreferenceState] = useState<ThemePreference>(() => {
        const stored = window.localStorage.getItem(STORAGE_KEY);
        return stored === "light" || stored === "dark" || stored === "system" ? stored : "dark";
    });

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

    const setPreference = (next: ThemePreference) => {
        window.localStorage.setItem(STORAGE_KEY, next);
        setPreferenceState(next);
    };

    const value = useMemo(() => ({ preference, setPreference }), [preference]);

    return <ThemeContext.Provider value={value}>{children}</ThemeContext.Provider>;
}

export function useTheme(): ThemeContextValue {
    const context = useContext(ThemeContext);
    if (!context) {
        throw new Error("useTheme must be used within a ThemeProvider");
    }
    return context;
}
