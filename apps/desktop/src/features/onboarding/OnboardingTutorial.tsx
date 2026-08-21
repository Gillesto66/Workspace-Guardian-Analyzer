import { useTranslation } from "react-i18next";

import { Button } from "@/components/ui/button";
import { Dialog, DialogContent, DialogDescription, DialogTitle } from "@/components/ui/dialog";
import { useOnboardingStore } from "@/stores/onboardingStore";

import { TUTORIAL_STEPS } from "./tutorialSteps";

/**
 * Tutoriel de découverte (mission V3 §5) : s'affiche au premier lancement (`useOnboardingStore`), jamais
 * bloquant (fermeture/Échap = "Passer", mêmes conséquences), rejouable à tout moment depuis le bouton Help
 * (`TopNavBar`) ou les Réglages (`TutorialSection`). Respecte le Design System existant (`components/ui`),
 * même composant `Dialog` que `CleanupConfirmationDialog`.
 */
export function OnboardingTutorial() {
    const { t } = useTranslation();
    const { isOpen, stepIndex, next, back, dismiss } = useOnboardingStore();

    const step = TUTORIAL_STEPS[stepIndex];
    if (!step) {
        return null;
    }

    const isFirstStep = stepIndex === 0;
    const isLastStep = stepIndex === TUTORIAL_STEPS.length - 1;

    return (
        <Dialog open={isOpen} onOpenChange={(open) => !open && dismiss()}>
            <DialogContent>
                <div className="mb-4 flex items-center gap-4">
                    <div className="flex h-12 w-12 shrink-0 items-center justify-center rounded-full bg-primary/10">
                        <span className="material-symbols-outlined text-[24px] text-primary">
                            {step.icon}
                        </span>
                    </div>
                    <div className="min-w-0">
                        <p className="font-label-caps text-label-caps uppercase text-on-surface-variant">
                            {t("tutorial.stepCounter", {
                                current: stepIndex + 1,
                                total: TUTORIAL_STEPS.length,
                            })}
                        </p>
                        <DialogTitle className="font-headline-md text-headline-md text-on-surface">
                            {t(step.titleKey)}
                        </DialogTitle>
                    </div>
                </div>

                <DialogDescription className="font-body-md text-body-md mb-6 leading-relaxed text-on-surface-variant">
                    {t(step.bodyKey)}
                </DialogDescription>

                <div className="mb-6 flex items-center justify-center gap-1.5">
                    {TUTORIAL_STEPS.map((tutorialStep, index) => (
                        <span
                            key={tutorialStep.titleKey}
                            className={`h-1.5 w-1.5 rounded-full ${
                                index === stepIndex ? "bg-primary" : "bg-outline-variant"
                            }`}
                        />
                    ))}
                </div>

                <div className="flex items-center justify-between gap-3">
                    <Button variant="ghost" onClick={dismiss}>
                        {t("tutorial.skip")}
                    </Button>
                    <div className="flex gap-3">
                        {!isFirstStep && (
                            <Button variant="secondary" onClick={back}>
                                {t("tutorial.back")}
                            </Button>
                        )}
                        <Button onClick={isLastStep ? dismiss : next}>
                            {isLastStep ? t("tutorial.finish") : t("tutorial.next")}
                        </Button>
                    </div>
                </div>
            </DialogContent>
        </Dialog>
    );
}
