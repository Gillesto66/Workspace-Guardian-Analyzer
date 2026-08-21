import { create } from "zustand";

import { loadTutorialCompleted, saveTutorialCompleted } from "@/app/onboarding";

interface OnboardingState {
    isOpen: boolean;
    stepIndex: number;
    /** Ouvre le tutoriel depuis n'importe où (bouton Help, Réglages) en repartant de la première étape. */
    open: () => void;
    close: () => void;
    next: () => void;
    back: () => void;
    /** Marque le tutoriel comme terminé (Passer ou Terminer) — ne réapparaît plus automatiquement. */
    dismiss: () => void;
}

/**
 * État du tutoriel de découverte (nouveauté V3, Axe 3) : s'ouvre automatiquement au tout premier lancement
 * (`!loadTutorialCompleted()` évalué une seule fois à la création du store, cohérent avec le pattern déjà
 * utilisé par `useNotificationsStore`), jamais ensuite tant que l'utilisateur ne le rejoue pas explicitement
 * depuis le bouton Help ou les Réglages.
 */
export const useOnboardingStore = create<OnboardingState>((set) => ({
    isOpen: !loadTutorialCompleted(),
    stepIndex: 0,
    open: () => set({ isOpen: true, stepIndex: 0 }),
    close: () => set({ isOpen: false }),
    next: () => set((state) => ({ stepIndex: state.stepIndex + 1 })),
    back: () => set((state) => ({ stepIndex: Math.max(0, state.stepIndex - 1) })),
    dismiss: () => {
        saveTutorialCompleted(true);
        set({ isOpen: false, stepIndex: 0 });
    },
}));
