/**
 * Raccourcis clavier configurables (docs/09-roadmap-v2.md Phase 10) — portée volontairement limitée à
 * quelques actions critiques réelles (lancer/annuler un scan, confirmer une suppression) plutôt qu'une
 * couverture exhaustive de tous les écrans, aucune implémentation n'existant avant cette phase. Préférence
 * purement frontend (`localStorage`, comme thème/langue) : sans intérêt pour `wg-cli`, jamais synchronisée
 * entre machines (docs/09-roadmap-v2.md Phase 13 ne la mentionne pas dans ce qui serait synchronisé).
 */

export type ShortcutActionId = "startScan" | "cancelScan" | "confirmCleanup";

export interface ShortcutAction {
    id: ShortcutActionId;
    labelKey: string;
    defaultBinding: string;
}

export const SHORTCUT_ACTIONS: ShortcutAction[] = [
    { id: "startScan", labelKey: "settings.shortcutStartScan", defaultBinding: "Ctrl+Enter" },
    { id: "cancelScan", labelKey: "settings.shortcutCancelScan", defaultBinding: "Escape" },
    {
        id: "confirmCleanup",
        labelKey: "settings.shortcutConfirmCleanup",
        defaultBinding: "Ctrl+Shift+Enter",
    },
];

export function defaultBindings(): Record<ShortcutActionId, string> {
    return Object.fromEntries(
        SHORTCUT_ACTIONS.map((action) => [action.id, action.defaultBinding]),
    ) as Record<ShortcutActionId, string>;
}

const MODIFIER_KEYS = new Set(["Control", "Shift", "Alt", "Meta"]);

/**
 * Construit une chaîne canonique (`"Ctrl+Shift+K"`) à partir d'un `KeyboardEvent` — `null` si la touche
 * relâchée est elle-même un modificateur seul (pas une combinaison valide).
 */
export function keyComboFromEvent(
    event: Pick<KeyboardEvent, "key" | "ctrlKey" | "shiftKey" | "altKey" | "metaKey">,
): string | null {
    if (MODIFIER_KEYS.has(event.key)) {
        return null;
    }

    const parts: string[] = [];
    if (event.ctrlKey) parts.push("Ctrl");
    if (event.shiftKey) parts.push("Shift");
    if (event.altKey) parts.push("Alt");
    if (event.metaKey) parts.push("Meta");

    const key = event.key.length === 1 ? event.key.toUpperCase() : event.key;
    parts.push(key);

    return parts.join("+");
}

export function isEditableTarget(target: EventTarget | null): boolean {
    if (!(target instanceof HTMLElement)) {
        return false;
    }
    return target.tagName === "INPUT" || target.tagName === "TEXTAREA" || target.isContentEditable;
}
