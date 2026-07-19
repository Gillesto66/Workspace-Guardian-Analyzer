import { create } from "zustand";

import { deleteScanProfile, listScanProfiles, saveScanProfile } from "@/lib/tauriClient";
import type { ScanProfile } from "@/lib/types";

interface ScanProfilesState {
    profiles: ScanProfile[];
    loaded: boolean;
    load: () => Promise<void>;
    save: (profile: ScanProfile) => Promise<void>;
    remove: (name: string) => Promise<void>;
}

/**
 * Cache client des profils de scan (docs/09-roadmap-v2.md Phase 10). Même principe que
 * `favoritesStore`/`pluginsStore` : une donnée serveur (`AppConfig.scan_profiles`) reflétée puis
 * synchronisée à chaque écriture, sans dupliquer la logique de fusion par nom déjà côté
 * `ManageScanProfilesUseCase`.
 */
export const useScanProfilesStore = create<ScanProfilesState>((set) => ({
    profiles: [],
    loaded: false,
    load: async () => {
        const profiles = await listScanProfiles();
        set({ profiles, loaded: true });
    },
    save: async (profile) => {
        const profiles = await saveScanProfile(profile);
        set({ profiles });
    },
    remove: async (name) => {
        const profiles = await deleteScanProfile(name);
        set({ profiles });
    },
}));
