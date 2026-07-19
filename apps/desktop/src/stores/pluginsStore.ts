import { create } from "zustand";

import { listAvailablePlugins, listEnabledPlugins, setEnabledPlugins } from "@/lib/tauriClient";
import type { PluginDescriptor } from "@/lib/types";

interface PluginsState {
    available: PluginDescriptor[];
    enabled: Set<string>;
    loaded: boolean;
    load: () => Promise<void>;
    toggle: (id: string) => Promise<void>;
}

/**
 * Cache client des plugins WASM Tier 2 (docs/adr/0009). Même principe que `favoritesStore` : les plugins
 * activés sont une donnée serveur (`AppConfig.enabled_plugins`), ce store se contente de refléter le
 * dernier état connu et de synchroniser à chaque bascule.
 */
export const usePluginsStore = create<PluginsState>((set, get) => ({
    available: [],
    enabled: new Set(),
    loaded: false,
    load: async () => {
        const [available, enabled] = await Promise.all([
            listAvailablePlugins(),
            listEnabledPlugins(),
        ]);
        set({ available, enabled: new Set(enabled), loaded: true });
    },
    toggle: async (id) => {
        const current = get().enabled;
        const next = new Set(current);
        if (next.has(id)) {
            next.delete(id);
        } else {
            next.add(id);
        }
        const updated = await setEnabledPlugins([...next]);
        set({ enabled: new Set(updated) });
    },
}));
