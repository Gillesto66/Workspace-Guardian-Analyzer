import { useMemo, useState } from "react";
import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import { useTranslation } from "react-i18next";

import { Button } from "@/components/ui/button";
import { CleanupConfirmationDialog } from "@/features/cleanup/CleanupConfirmationDialog";
import { ResultsTree } from "@/features/results/components/ResultsTree";
import { formatBytes } from "@/lib/formatters";
import {
    deleteCustomRule,
    evaluateCustomRule,
    listCustomRules,
    saveCustomRule,
} from "@/lib/tauriClient";
import type { CleanupCandidate, CustomRule } from "@/lib/types";
import { useSelectionStore } from "@/stores/selectionStore";

import { CustomRuleForm } from "./CustomRuleForm";

/**
 * Mode Custom Cleanup (V3, docs/adr/0016, docs/11-roadmap-v3.md Phase 7) : règles utilisateur combinant
 * extension/taille/ancienneté/emplacement (toujours en ET), aperçu obligatoire avant toute suppression
 * (mission V3 §10) — l'aperçu est la seule voie d'accès aux résultats ici, jamais un bouton "supprimer"
 * direct sans être passé par cet écran. Classification toujours `Advanced`, jamais `Safe`.
 */
export function CustomCleanupPage() {
    const { t } = useTranslation();
    const queryClient = useQueryClient();
    const selectedIds = useSelectionStore((state) => state.selectedIds);
    const [previewCandidates, setPreviewCandidates] = useState<CleanupCandidate[] | null>(null);
    const [previewedRuleName, setPreviewedRuleName] = useState<string | null>(null);
    const [cleanupSessionId, setCleanupSessionId] = useState<string | null>(null);

    const { data: rules } = useQuery({
        queryKey: ["custom-rules"],
        queryFn: () => listCustomRules(),
    });

    const previewMutation = useMutation({
        mutationFn: (rule: CustomRule) => evaluateCustomRule(rule),
        onSuccess: (candidates, rule) => {
            setPreviewCandidates(candidates);
            setPreviewedRuleName(rule.name);
        },
    });

    const saveMutation = useMutation({
        mutationFn: (rule: CustomRule) => saveCustomRule(rule),
        onSuccess: (updated) => queryClient.setQueryData(["custom-rules"], updated),
    });

    const deleteMutation = useMutation({
        mutationFn: (id: string) => deleteCustomRule(id),
        onSuccess: (updated) => queryClient.setQueryData(["custom-rules"], updated),
    });

    const selectedSize = useMemo(
        () =>
            (previewCandidates ?? [])
                .filter((candidate) => selectedIds.has(candidate.id))
                .reduce((total, candidate) => total + candidate.size, 0),
        [previewCandidates, selectedIds],
    );

    return (
        <div className="space-y-gutter">
            <div>
                <h2 className="font-headline-lg text-headline-lg text-on-surface">
                    {t("customCleanup.title")}
                </h2>
                <p className="font-body-md text-body-md mt-1 text-on-surface-variant">
                    {t("customCleanup.subtitle")}
                </p>
            </div>

            {rules && rules.length > 0 && (
                <section className="rounded-lg border border-outline-variant bg-surface-container-low p-6">
                    <h3 className="font-label-caps text-label-caps mb-4 uppercase tracking-wider text-on-surface-variant">
                        {t("customCleanup.savedRules")}
                    </h3>
                    <ul className="space-y-2">
                        {rules.map((rule) => (
                            <li
                                key={rule.id}
                                className="flex items-center justify-between rounded border border-outline-variant/50 px-3 py-2"
                            >
                                <span className="font-body-md text-body-md text-on-surface">
                                    {rule.name}
                                </span>
                                <div className="flex gap-2">
                                    <Button
                                        variant="secondary"
                                        size="compact"
                                        disabled={previewMutation.isPending}
                                        onClick={() => previewMutation.mutate(rule)}
                                    >
                                        {t("customCleanup.preview")}
                                    </Button>
                                    <Button
                                        variant="ghost"
                                        size="compact"
                                        onClick={() => deleteMutation.mutate(rule.id)}
                                    >
                                        {t("customCleanup.deleteRule")}
                                    </Button>
                                </div>
                            </li>
                        ))}
                    </ul>
                </section>
            )}

            <CustomRuleForm
                onPreview={(draft) => previewMutation.mutate(draft)}
                onSave={(draft) => saveMutation.mutate(draft)}
                isBusy={previewMutation.isPending || saveMutation.isPending}
            />

            {previewMutation.isPending && (
                <p className="font-body-md text-body-md text-on-surface-variant">
                    {t("customCleanup.evaluating")}
                </p>
            )}

            {previewCandidates && (
                <section className="space-y-3">
                    <h3 className="font-label-caps text-label-caps uppercase tracking-wider text-on-surface-variant">
                        {t("customCleanup.previewResultsFor", { name: previewedRuleName })}
                    </h3>
                    {previewCandidates.length === 0 ? (
                        <p className="font-body-md text-body-md text-on-surface-variant">
                            {t("customCleanup.noMatches")}
                        </p>
                    ) : (
                        <>
                            <ResultsTree candidates={previewCandidates} />
                            <div className="flex items-center justify-between rounded-lg border border-outline-variant bg-surface-container-high p-4">
                                <span className="font-body-md text-body-md text-on-surface-variant">
                                    {t("systemPlus.candidatesFound", {
                                        count: previewCandidates.length,
                                    })}
                                </span>
                                <Button
                                    variant="destructive"
                                    disabled={selectedIds.size === 0}
                                    onClick={() => setCleanupSessionId(crypto.randomUUID())}
                                >
                                    <span className="material-symbols-outlined text-sm">
                                        delete
                                    </span>
                                    {t("results.deleteSelected", {
                                        size: formatBytes(selectedSize),
                                    })}
                                </Button>
                            </div>
                        </>
                    )}
                </section>
            )}

            {cleanupSessionId && previewCandidates && (
                <CleanupConfirmationDialog
                    candidates={previewCandidates.filter((candidate) =>
                        selectedIds.has(candidate.id),
                    )}
                    onClose={() => setCleanupSessionId(null)}
                    sessionId={cleanupSessionId}
                />
            )}
        </div>
    );
}
