import { meetsWcagAaForNormalText } from "@/lib/contrast";

/**
 * Couleurs d'accent personnalisables (docs/09-roadmap-v2.md Phase 10) : "un jeu restreint validé pour le
 * contraste — pas une palette libre qui casserait les garanties de contraste." `blue` est la couleur
 * primaire déjà livrée en v1 (`src/styles/globals.css`, jetons `--primary`/`--on-primary`), sans surcouche
 * CSS nécessaire. Les trois autres sont de nouveaux jetons dédiés (`[data-accent="..."]` dans
 * `globals.css`), choisis et mesurés pour rester au-dessus du ratio AA dans les deux modes — réutiliser
 * tel quel les jetons `secondary`/`tertiary` existants a été essayé et rejeté : leur variante claire
 * (texte blanc sur fond de teinte moyenne) ne passe le ratio AA que d'environ 3.2:1, en dessous du seuil
 * 4.5:1 requis pour du texte normal (`accentColors.test.ts` aurait échoué avec ces valeurs).
 */
export type AccentColor = "blue" | "green" | "purple" | "rose";

export const ACCENT_COLOR_VALUES: AccentColor[] = ["blue", "green", "purple", "rose"];

interface AccentModeTokens {
    background: string;
    onBackground: string;
}

interface AccentTokens {
    light: AccentModeTokens;
    dark: AccentModeTokens;
}

/**
 * Miroir, côté TypeScript, des jetons `--primary`/`--on-primary` (`blue`, déjà dans
 * `src/styles/globals.css`) et `[data-accent="..."]` (`green`/`purple`/`rose`, ajoutés pour cette
 * fonctionnalité) — dupliqué ici uniquement parce que la validation de contraste doit s'exécuter en JS.
 * Si l'une de ces valeurs change dans `globals.css`, mettre à jour cette table à l'identique ;
 * `accentColors.test.ts` échoue sinon plutôt que de laisser une dérive silencieuse.
 */
const ACCENT_TOKENS: Record<AccentColor, AccentTokens> = {
    blue: {
        light: { background: "#005ac2", onBackground: "#ffffff" },
        dark: { background: "#adc6ff", onBackground: "#002e6a" },
    },
    green: {
        light: { background: "#00693c", onBackground: "#ffffff" },
        dark: { background: "#8fdbaa", onBackground: "#00391c" },
    },
    purple: {
        light: { background: "#54408e", onBackground: "#ffffff" },
        dark: { background: "#cdbdff", onBackground: "#2a1163" },
    },
    rose: {
        light: { background: "#b3264d", onBackground: "#ffffff" },
        dark: { background: "#ffb1c1", onBackground: "#5e1130" },
    },
};

function accentMeetsWcagAa(accent: AccentColor): boolean {
    const tokens = ACCENT_TOKENS[accent];
    return (
        meetsWcagAaForNormalText(tokens.light.background, tokens.light.onBackground) &&
        meetsWcagAaForNormalText(tokens.dark.background, tokens.dark.onBackground)
    );
}

/**
 * Options réellement proposées dans le sélecteur — filtrées par une vérification de contraste exécutée à
 * chaque appel, pas une liste figée : une entrée qui ne passerait plus le ratio AA (ex. après une
 * modification malencontreuse de `ACCENT_TOKENS`) disparaît du sélecteur plutôt que d'être proposée quand
 * même (docs/09-roadmap-v2.md Phase 10, jalon mesurable).
 */
export function getAccessibleAccentColors(): AccentColor[] {
    return ACCENT_COLOR_VALUES.filter(accentMeetsWcagAa);
}

/** Couleur représentative pour l'aperçu du sélecteur (toujours la variante claire, quel que soit le thème
 * actif) — un simple repère visuel, pas la valeur réellement appliquée (voir `globals.css`). */
export function accentPreviewColor(accent: AccentColor): string {
    return ACCENT_TOKENS[accent].light.background;
}
