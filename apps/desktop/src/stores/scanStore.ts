import { create } from "zustand";

import type { ScanEvent, ScanOutcome, ScanStats } from "@/lib/types";

export type ScanRunStatus = "idle" | "running" | "completed" | "cancelled" | "failed";

interface ScanState {
    scanHandle: string | null;
    status: ScanRunStatus;
    rootPath: string | null;
    stats: ScanStats | null;
    recentEvents: ScanEvent[];
    outcome: ScanOutcome | null;
    errorMessage: string | null;
    /**
     * Horodatage client (`Date.now()`) du lancement — `ScanStats.duration` n'est jamais renseigné par le
     * backend avant `Completed` (voir `wg-domain::services::aggregation`), donc le temps écoulé affiché en
     * direct est mesuré ici plutôt que dérivé d'un champ toujours à zéro pendant le scan.
     */
    startedAt: number | null;
    reset: (rootPath: string) => void;
    setScanHandle: (handle: string) => void;
    appendEvents: (events: ScanEvent[]) => void;
    setOutcome: (outcome: ScanOutcome) => void;
    setError: (message: string) => void;
}

/** Borne la mémoire du journal de traversée affiché en direct (doc04 §1 : jamais un historique complet). */
const MAX_LOG_EVENTS = 300;

function statsFromEvents(events: ScanEvent[]): ScanStats | null {
    for (let index = events.length - 1; index >= 0; index -= 1) {
        const event = events[index];
        if ("Progress" in event) return event.Progress;
        if ("Completed" in event) return event.Completed;
    }
    return null;
}

/**
 * État du scan en cours (docs/03-arborescence.md `stores/`) : survit à la navigation entre écrans
 * (contrairement à un état de composant) puisque le scan continue côté backend même si l'utilisateur
 * quitte l'écran Scanner — un store Zustand, hors de l'arbre React, ne se démonte jamais avec une route.
 */
export const useScanStore = create<ScanState>((set) => ({
    scanHandle: null,
    status: "idle",
    rootPath: null,
    stats: null,
    recentEvents: [],
    outcome: null,
    errorMessage: null,
    startedAt: null,
    reset: (rootPath) =>
        set({
            scanHandle: null,
            status: "running",
            rootPath,
            stats: null,
            recentEvents: [],
            outcome: null,
            errorMessage: null,
            startedAt: Date.now(),
        }),
    setScanHandle: (handle) => set({ scanHandle: handle }),
    appendEvents: (events) =>
        set((state) => {
            const merged = [...state.recentEvents, ...events].slice(-MAX_LOG_EVENTS);
            return { recentEvents: merged, stats: statsFromEvents(events) ?? state.stats };
        }),
    setOutcome: (outcome) =>
        set({
            outcome,
            status: outcome.session.status === "Cancelled" ? "cancelled" : "completed",
        }),
    setError: (message) => set({ errorMessage: message, status: "failed" }),
}));
