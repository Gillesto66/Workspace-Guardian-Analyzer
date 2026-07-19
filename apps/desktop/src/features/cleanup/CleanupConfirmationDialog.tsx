import { useMemo, useState } from "react";
import { useTranslation } from "react-i18next";

import { useKeyboardShortcut } from "@/app/useKeyboardShortcut";
import { Button } from "@/components/ui/button";
import { Checkbox } from "@/components/ui/checkbox";
import { Dialog, DialogContent, DialogDescription, DialogTitle } from "@/components/ui/dialog";
import { executeCleanup } from "@/lib/tauriClient";
import { formatBytes } from "@/lib/formatters";
import type { CleanupCandidate, CleanupHistoryEntry } from "@/lib/types";
import { useScanStore } from "@/stores/scanStore";
import { useSelectionStore } from "@/stores/selectionStore";

interface CleanupConfirmationDialogProps {
    candidates: CleanupCandidate[];
    onClose: () => void;
}

type Phase = "review" | "confirm" | "processing" | "result";

export function CleanupConfirmationDialog({ candidates, onClose }: CleanupConfirmationDialogProps) {
    const { t } = useTranslation();
    const sessionId = useScanStore((state) => state.outcome?.session.id);
    const clearSelection = useSelectionStore((state) => state.clear);

    const needsReview = useMemo(() => candidates.filter((c) => c.risk !== "safe"), [candidates]);
    const [reviewedIds, setReviewedIds] = useState<Set<string>>(new Set());
    const [dryRun, setDryRun] = useState(false);
    const [phase, setPhase] = useState<Phase>(needsReview.length > 0 ? "review" : "confirm");
    const [result, setResult] = useState<CleanupHistoryEntry | null>(null);
    const [error, setError] = useState<string | null>(null);

    const totalSize = candidates.reduce((sum, c) => sum + c.size, 0);
    const allReviewed = needsReview.every((c) => reviewedIds.has(c.id));

    useKeyboardShortcut("confirmCleanup", () => void handleConfirm(), phase === "confirm");

    async function handleConfirm() {
        if (!sessionId) return;
        setPhase("processing");
        setError(null);
        try {
            const entry = await executeCleanup({
                sessionId,
                items: candidates,
                reviewedCandidateIds: [...reviewedIds],
                dryRun,
            });
            setResult(entry);
            setPhase("result");
            clearSelection();
        } catch (cause) {
            setError(String(cause));
            setPhase("confirm");
        }
    }

    return (
        <Dialog open onOpenChange={(open) => !open && onClose()}>
            <DialogContent>
                {phase === "review" && (
                    <>
                        <DialogTitle className="font-headline-md text-headline-md text-on-surface">
                            {t("cleanup.individualReviewRequired")}
                        </DialogTitle>
                        <DialogDescription className="font-body-md text-body-md mb-4 mt-2 text-on-surface-variant">
                            {t("cleanup.individualReviewDescription")}
                        </DialogDescription>
                        <div className="max-h-64 space-y-2 overflow-y-auto">
                            {needsReview.map((candidate) => {
                                const checkboxId = `review-${candidate.id}`;
                                return (
                                    <label
                                        key={candidate.id}
                                        htmlFor={checkboxId}
                                        className="flex items-center gap-3 rounded border border-outline-variant p-3"
                                    >
                                        <Checkbox
                                            id={checkboxId}
                                            checked={reviewedIds.has(candidate.id)}
                                            onCheckedChange={(checked) =>
                                                setReviewedIds((prev) => {
                                                    const next = new Set(prev);
                                                    if (checked) {
                                                        next.add(candidate.id);
                                                    } else {
                                                        next.delete(candidate.id);
                                                    }
                                                    return next;
                                                })
                                            }
                                        />
                                        <div className="min-w-0">
                                            <p className="font-code-sm text-code-sm truncate text-on-surface">
                                                {candidate.path}
                                            </p>
                                            <p className="font-body-md text-body-md text-on-surface-variant">
                                                {candidate.description}
                                            </p>
                                        </div>
                                    </label>
                                );
                            })}
                        </div>
                        <div className="mt-6 flex justify-end gap-3">
                            <Button variant="secondary" onClick={onClose}>
                                {t("cleanup.cancel")}
                            </Button>
                            <Button disabled={!allReviewed} onClick={() => setPhase("confirm")}>
                                {t("cleanup.continue")}
                            </Button>
                        </div>
                    </>
                )}

                {phase === "confirm" && (
                    <>
                        <div className="mb-4 flex items-center gap-4">
                            <div className="flex h-10 w-10 items-center justify-center rounded-full bg-secondary/10">
                                <span className="material-symbols-outlined text-secondary">
                                    check_circle
                                </span>
                            </div>
                            <DialogTitle className="font-headline-md text-headline-md text-on-surface">
                                {t("cleanup.readyToCleanUp")}
                            </DialogTitle>
                        </div>
                        <DialogDescription className="font-body-md text-body-md mb-6 leading-relaxed text-on-surface-variant">
                            {t("cleanup.confirmDescription", { count: candidates.length })}
                        </DialogDescription>
                        <div className="mb-4 flex items-center justify-between rounded border border-outline-variant bg-background p-4">
                            <span className="font-label-caps text-label-caps uppercase text-on-surface-variant">
                                {t("cleanup.reclaimableSpace")}
                            </span>
                            <span className="font-code-sm text-code-sm text-lg font-bold text-secondary">
                                {formatBytes(totalSize)}
                            </span>
                        </div>
                        <label htmlFor="cleanup-dry-run" className="mb-6 flex items-center gap-2">
                            <Checkbox
                                id="cleanup-dry-run"
                                checked={dryRun}
                                onCheckedChange={(checked) => setDryRun(checked === true)}
                            />
                            <span className="font-body-md text-body-md text-on-surface-variant">
                                {t("cleanup.dryRunSimulateOnly")}
                            </span>
                        </label>
                        {error && <p className="mb-4 text-error">{error}</p>}
                        <div className="flex justify-end gap-3">
                            <Button variant="secondary" onClick={onClose}>
                                {t("cleanup.cancel")}
                            </Button>
                            <Button variant="destructive" onClick={() => void handleConfirm()}>
                                {t("cleanup.deleteArtifacts")}
                            </Button>
                        </div>
                    </>
                )}

                {phase === "processing" && (
                    <p className="font-body-md text-body-md py-8 text-center text-on-surface-variant">
                        {t("cleanup.cleaningUp")}
                    </p>
                )}

                {phase === "result" && result && (
                    <>
                        <DialogTitle className="font-headline-md text-headline-md text-on-surface">
                            {result.dry_run
                                ? t("cleanup.simulationComplete")
                                : t("cleanup.cleanupComplete")}
                        </DialogTitle>
                        <div className="mt-4 space-y-1">
                            {result.items.map((item) => (
                                <div
                                    key={item.path}
                                    className="font-code-sm text-code-sm flex justify-between"
                                >
                                    <span className="truncate text-on-surface-variant">
                                        {item.path}
                                    </span>
                                    <span className="text-on-surface">
                                        {typeof item.outcome === "string"
                                            ? item.outcome
                                            : t("cleanup.failed")}
                                    </span>
                                </div>
                            ))}
                        </div>
                        <div className="mt-4 flex items-center justify-between rounded border border-outline-variant bg-background p-4">
                            <span className="font-label-caps text-label-caps uppercase text-on-surface-variant">
                                {t("cleanup.reclaimed")}
                            </span>
                            <span className="font-code-sm text-code-sm text-lg font-bold text-secondary">
                                {formatBytes(result.total_reclaimed)}
                            </span>
                        </div>
                        <div className="mt-6 flex justify-end">
                            <Button onClick={onClose}>{t("cleanup.done")}</Button>
                        </div>
                    </>
                )}
            </DialogContent>
        </Dialog>
    );
}
