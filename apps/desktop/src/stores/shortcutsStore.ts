import { create } from "zustand";

import { defaultBindings, type ShortcutActionId } from "@/app/shortcuts";

const STORAGE_KEY = "workspace-guardian.shortcuts";

interface ShortcutsState {
    bindings: Record<ShortcutActionId, string>;
    setBinding: (id: ShortcutActionId, combo: string) => void;
    resetBinding: (id: ShortcutActionId) => void;
    conflictingAction: (id: ShortcutActionId, combo: string) => ShortcutActionId | null;
}

function loadBindings(): Record<ShortcutActionId, string> {
    const stored = window.localStorage.getItem(STORAGE_KEY);
    if (!stored) {
        return defaultBindings();
    }
    try {
        // Fusion additive avec les défauts : une version antérieure qui ne connaissait pas encore une
        // action donnée ne doit jamais laisser cette action sans liaison (docs/09-roadmap-v2.md, principe
        // de compatibilité ascendante appliqué ici aussi côté frontend).
        return { ...defaultBindings(), ...(JSON.parse(stored) as Record<string, string>) };
    } catch {
        return defaultBindings();
    }
}

/**
 * Cache client des raccourcis (`localStorage`, préférence purement frontend — voir le commentaire de
 * `app/shortcuts.ts`).
 */
export const useShortcutsStore = create<ShortcutsState>((set, get) => ({
    bindings: loadBindings(),
    setBinding: (id, combo) => {
        const next = { ...get().bindings, [id]: combo };
        window.localStorage.setItem(STORAGE_KEY, JSON.stringify(next));
        set({ bindings: next });
    },
    resetBinding: (id) => {
        const next = { ...get().bindings, [id]: defaultBindings()[id] };
        window.localStorage.setItem(STORAGE_KEY, JSON.stringify(next));
        set({ bindings: next });
    },
    conflictingAction: (id, combo) => {
        const entry = Object.entries(get().bindings).find(
            ([otherId, otherCombo]) => otherId !== id && otherCombo === combo,
        );
        return entry ? (entry[0] as ShortcutActionId) : null;
    },
}));
