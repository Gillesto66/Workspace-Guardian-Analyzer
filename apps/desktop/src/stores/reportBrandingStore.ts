import { create } from "zustand";

import { getReportBranding, setReportBranding } from "@/lib/tauriClient";
import type { ReportBranding } from "@/lib/types";

interface ReportBrandingState {
    branding: ReportBranding;
    loaded: boolean;
    load: () => Promise<void>;
    save: (branding: ReportBranding) => Promise<void>;
}

const EMPTY_BRANDING: ReportBranding = { header_html: null, footer_html: null };

/**
 * Cache client du modèle de rapport personnalisé (docs/09-roadmap-v2.md Phase 10) — donnée serveur
 * (`AppConfig.report_branding`), même principe que les autres stores de Réglages.
 */
export const useReportBrandingStore = create<ReportBrandingState>((set) => ({
    branding: EMPTY_BRANDING,
    loaded: false,
    load: async () => {
        const branding = await getReportBranding();
        // Défensif à cette frontière IPC : le backend réel ne renvoie jamais `null` lui-même
        // (`ManageReportBrandingUseCase::get` retombe toujours sur `ReportBranding::default()`), mais un
        // appelant mocké (tests) qui ne connaît pas encore cette commande peut renvoyer `null`.
        set({ branding: branding ?? EMPTY_BRANDING, loaded: true });
    },
    save: async (branding) => {
        const saved = await setReportBranding(branding);
        set({ branding: saved });
    },
}));
