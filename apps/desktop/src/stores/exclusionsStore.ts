import { create } from "zustand";

import { addExclusion, listExclusions, removeExclusion } from "@/lib/tauriClient";

interface ExclusionsState {
    exclusions: Set<string>;
    loaded: boolean;
    load: () => Promise<void>;
    toggle: (path: string) => Promise<void>;
}

/**
 * Cache client des exclusions permanentes (`AppConfig.default_scan_options.permanent_exclusions`),
 * même rôle que `favoritesStore.ts` pour une autre donnée serveur persistée par `wg-infra-config`.
 */
export const useExclusionsStore = create<ExclusionsState>((set, get) => ({
    exclusions: new Set(),
    loaded: false,
    load: async () => {
        const exclusions = await listExclusions();
        set({ exclusions: new Set(exclusions), loaded: true });
    },
    toggle: async (path) => {
        const isExcluded = get().exclusions.has(path);
        const updated = isExcluded ? await removeExclusion(path) : await addExclusion(path);
        set({ exclusions: new Set(updated) });
    },
}));
