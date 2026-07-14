import { create } from "zustand";

import type { CleanupCategory, RiskLevel } from "@/lib/types";

interface FiltersState {
    search: string;
    risk: RiskLevel | "all";
    category: CleanupCategory | "all";
    setSearch: (search: string) => void;
    setRisk: (risk: RiskLevel | "all") => void;
    setCategory: (category: CleanupCategory | "all") => void;
    reset: () => void;
}

/** Filtres actifs sur l'écran Results (docs/03-arborescence.md `stores/filtersStore.ts`) : état client
 * pur (doc08 §2), recalculé à chaque nouveau scan via `reset()`. */
export const useFiltersStore = create<FiltersState>((set) => ({
    search: "",
    risk: "all",
    category: "all",
    setSearch: (search) => set({ search }),
    setRisk: (risk) => set({ risk }),
    setCategory: (category) => set({ category }),
    reset: () => set({ search: "", risk: "all", category: "all" }),
}));
