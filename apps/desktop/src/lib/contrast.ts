/**
 * Calcul de contraste WCAG (formule officielle : luminance relative sRGB, puis ratio
 * `(L1 + 0.05) / (L2 + 0.05)`). Utilisé pour valider automatiquement, au runtime, qu'une couleur
 * d'accent proposée dans le sélecteur des Réglages respecte le ratio AA (docs/09-roadmap-v2.md Phase 10 :
 * "validation automatique dans le sélecteur de couleur, pas seulement documentée").
 */

const WCAG_AA_NORMAL_TEXT_RATIO = 4.5;

function hexToRgb(hex: string): { r: number; g: number; b: number } {
    const normalized = hex.replace("#", "");
    return {
        r: parseInt(normalized.slice(0, 2), 16),
        g: parseInt(normalized.slice(2, 4), 16),
        b: parseInt(normalized.slice(4, 6), 16),
    };
}

function srgbChannelToLinear(channel: number): number {
    const c = channel / 255;
    return c <= 0.03928 ? c / 12.92 : Math.pow((c + 0.055) / 1.055, 2.4);
}

function relativeLuminance(hex: string): number {
    const { r, g, b } = hexToRgb(hex);
    return (
        0.2126 * srgbChannelToLinear(r) +
        0.7152 * srgbChannelToLinear(g) +
        0.0722 * srgbChannelToLinear(b)
    );
}

export function contrastRatio(hexA: string, hexB: string): number {
    const luminanceA = relativeLuminance(hexA);
    const luminanceB = relativeLuminance(hexB);
    const lighter = Math.max(luminanceA, luminanceB);
    const darker = Math.min(luminanceA, luminanceB);
    return (lighter + 0.05) / (darker + 0.05);
}

export function meetsWcagAaForNormalText(hexA: string, hexB: string): boolean {
    return contrastRatio(hexA, hexB) >= WCAG_AA_NORMAL_TEXT_RATIO;
}
