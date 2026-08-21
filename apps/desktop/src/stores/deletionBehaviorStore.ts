import { create } from "zustand";

import { getDeletionBehavior, setDeletionBehavior } from "@/lib/tauriClient";
import type { DeletionBehavior } from "@/lib/types";

interface DeletionBehaviorState {
    behavior: DeletionBehavior;
    loaded: boolean;
    load: () => Promise<void>;
    setBehavior: (behavior: DeletionBehavior) => Promise<void>;
}

/**
 * Cache client de la préférence globale de suppression (V3 Axe 4, `AppConfig.default_deletion_behavior`)
 * — même pattern que `useFavoritesStore` : donnée serveur mise en cache, jamais dupliquée en logique
 * métier côté client.
 */
export const useDeletionBehaviorStore = create<DeletionBehaviorState>((set) => ({
    behavior: "move-to-trash",
    loaded: false,
    load: async () => {
        const behavior = await getDeletionBehavior();
        set({ behavior, loaded: true });
    },
    setBehavior: async (behavior) => {
        const saved = await setDeletionBehavior(behavior);
        set({ behavior: saved });
    },
}));
