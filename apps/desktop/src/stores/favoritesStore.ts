import { create } from "zustand";

import { addFavorite, listFavorites, removeFavorite } from "@/lib/tauriClient";

interface FavoritesState {
    favorites: Set<string>;
    loaded: boolean;
    load: () => Promise<void>;
    toggle: (path: string) => Promise<void>;
}

/**
 * Cache client des favoris persistés côté backend (docs/03-arborescence.md `stores/favoritesStore.ts`).
 * Contrairement à `selectionStore`/`filtersStore` (état UI pur), les favoris sont une donnée serveur
 * (`AppConfig.favorites`, `wg-infra-config`) : ce store se contente de mettre en cache la dernière liste
 * connue et de la synchroniser à chaque bascule, plutôt que de dupliquer une logique métier côté client.
 */
export const useFavoritesStore = create<FavoritesState>((set, get) => ({
    favorites: new Set(),
    loaded: false,
    load: async () => {
        const favorites = await listFavorites();
        set({ favorites: new Set(favorites), loaded: true });
    },
    toggle: async (path) => {
        const isFavorite = get().favorites.has(path);
        const updated = isFavorite ? await removeFavorite(path) : await addFavorite(path);
        set({ favorites: new Set(updated) });
    },
}));
