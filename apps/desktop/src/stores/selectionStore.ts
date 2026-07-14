import { create } from "zustand";

interface SelectionState {
    selectedIds: Set<string>;
    toggle: (id: string) => void;
    setSelected: (ids: string[], selected: boolean) => void;
    clear: () => void;
}

/** Sélection courante des candidats (docs/03-arborescence.md `stores/selectionStore.ts`) : état client
 * pur, sans lien avec le backend — la sélection ne survit pas nécessairement à un nouveau scan. */
export const useSelectionStore = create<SelectionState>((set) => ({
    selectedIds: new Set(),
    toggle: (id) =>
        set((state) => {
            const next = new Set(state.selectedIds);
            if (next.has(id)) {
                next.delete(id);
            } else {
                next.add(id);
            }
            return { selectedIds: next };
        }),
    setSelected: (ids, selected) =>
        set((state) => {
            const next = new Set(state.selectedIds);
            for (const id of ids) {
                if (selected) {
                    next.add(id);
                } else {
                    next.delete(id);
                }
            }
            return { selectedIds: next };
        }),
    clear: () => set({ selectedIds: new Set() }),
}));
