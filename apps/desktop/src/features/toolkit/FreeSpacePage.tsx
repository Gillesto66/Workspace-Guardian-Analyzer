import { useMemo, useState } from "react";
import { useQuery } from "@tanstack/react-query";
import { useTranslation } from "react-i18next";

import { Button } from "@/components/ui/button";
import { Checkbox } from "@/components/ui/checkbox";
import { Dialog, DialogContent, DialogDescription, DialogTitle } from "@/components/ui/dialog";
import { Switch } from "@/components/ui/switch";
import { WeighFolderCard } from "@/features/toolkit/components/WeighFolderCard";
import {
    ActionTags,
    Card,
    DetailsToggle,
    ErrorNote,
    ToolkitHeader,
} from "@/features/toolkit/components/ToolkitParts";
import { useItemText } from "@/features/toolkit/toolkitModel";
import { TOOLKIT_KEYS, useToolkitMutation } from "@/features/toolkit/useToolkitQueries";
import { formatBytes } from "@/lib/formatters";
import { freeSpace, previewSpace } from "@/lib/toolkitClient";
import type { SpaceReclaimOutcome, SpaceTarget } from "@/lib/toolkitTypes";

function defaultSelection(targets: SpaceTarget[]): Set<string> {
    return new Set(
        targets
            .filter((target) => target.risk === "safe" && target.size_bytes > 0)
            .map((target) => target.id),
    );
}

/**
 * "Libérer de l'espace" : mesure en direct, cibles sûres pré-cochées, une seule confirmation pour tout le
 * lot (une seule invite administrateur si besoin), résultat chiffré, journalisation côté moteur.
 */
export function FreeSpacePage() {
    const { t } = useTranslation();
    const itemText = useItemText();
    const [includeDev, setIncludeDev] = useState(false);
    // Sélection manuelle rattachée à la mesure qui l'a vue naître : une nouvelle mesure (actualisation,
    // caches de développement inclus) repart de la sélection par défaut au lieu d'un état obsolète.
    const [manual, setManual] = useState<{ source: SpaceTarget[]; ids: Set<string> } | null>(null);
    const [confirming, setConfirming] = useState(false);
    const [outcomes, setOutcomes] = useState<SpaceReclaimOutcome[] | null>(null);

    const {
        data: targets,
        isFetching,
        error,
        refetch,
    } = useQuery({
        queryKey: TOOLKIT_KEYS.space(includeDev),
        queryFn: () => previewSpace(includeDev),
    });

    const reclaim = useToolkitMutation(
        (ids: string[]) => freeSpace(ids, includeDev),
        [TOOLKIT_KEYS.space(includeDev), TOOLKIT_KEYS.health],
    );

    const list = useMemo(() => targets ?? [], [targets]);
    const selected = manual && manual.source === targets ? manual.ids : defaultSelection(list);
    const total = list.reduce((sum, target) => sum + target.size_bytes, 0);
    const selectedBytes = list
        .filter((target) => selected.has(target.id))
        .reduce((sum, target) => sum + target.size_bytes, 0);
    const freed = outcomes?.reduce((sum, outcome) => sum + outcome.freed_bytes, 0) ?? 0;
    const skipped = outcomes?.reduce((sum, outcome) => sum + outcome.skipped_files, 0) ?? 0;

    function toggle(id: string, checked: boolean) {
        const next = new Set(selected);
        if (checked) next.add(id);
        else next.delete(id);
        setManual({ source: list, ids: next });
    }

    async function handleConfirm() {
        setConfirming(false);
        setOutcomes(await reclaim.mutateAsync([...selected]));
    }

    return (
        <div className="space-y-6">
            <ToolkitHeader
                icon="auto_delete"
                title={t("toolkit.packs.free-space.title")}
                subtitle={t("toolkit.space.intro")}
                action={
                    <Button
                        size="lg"
                        disabled={selected.size === 0 || reclaim.isPending || isFetching}
                        onClick={() => setConfirming(true)}
                    >
                        <span className="material-symbols-outlined">auto_delete</span>
                        {reclaim.isPending
                            ? t("toolkit.space.freeing")
                            : t("toolkit.space.free", { size: formatBytes(selectedBytes) })}
                    </Button>
                }
            />

            <div className="grid grid-cols-1 gap-gutter md:grid-cols-3">
                <Card>
                    <p className="font-label-caps text-label-caps uppercase text-on-surface-variant">
                        {t("toolkit.space.total")}
                    </p>
                    <p className="font-display-lg text-display-lg text-on-surface">
                        {isFetching ? "…" : formatBytes(total)}
                    </p>
                </Card>
                <Card>
                    <p className="font-label-caps text-label-caps uppercase text-on-surface-variant">
                        {t("toolkit.space.selected")}
                    </p>
                    <p className="font-display-lg text-display-lg text-primary">
                        {formatBytes(selectedBytes)}
                    </p>
                </Card>
                <Card className="flex items-center justify-between gap-4">
                    <label
                        htmlFor="include-dev"
                        className="font-body-md text-body-md text-on-surface"
                    >
                        {t("toolkit.space.includeDev")}
                    </label>
                    <Switch id="include-dev" checked={includeDev} onCheckedChange={setIncludeDev} />
                </Card>
            </div>

            {outcomes && (
                <div
                    role="status"
                    className="rounded-xl border border-secondary/40 bg-secondary/5 p-4"
                >
                    <p className="font-headline-md text-headline-md text-secondary">
                        {t("toolkit.space.result", { size: formatBytes(freed) })}
                    </p>
                    {skipped > 0 && (
                        <p className="font-body-md text-sm text-on-surface-variant">
                            {t("toolkit.space.skipped", { count: skipped })}
                        </p>
                    )}
                    {outcomes
                        .filter((outcome) => outcome.message)
                        .map((outcome) => (
                            <p key={outcome.target_id} className="font-body-md text-sm text-error">
                                {outcome.target_id} : {outcome.message}
                            </p>
                        ))}
                </div>
            )}
            <ErrorNote error={error ?? reclaim.error} />

            <Card className="p-0">
                {isFetching && !targets && (
                    <p className="font-body-md p-5 text-on-surface-variant">
                        {t("toolkit.common.loading")}
                    </p>
                )}
                <ul className="divide-y divide-outline-variant/40">
                    {list.map((target) => {
                        const text = itemText(target.id, target.label, target.description);
                        return (
                            <li key={target.id} className="flex items-start gap-4 px-5 py-4">
                                <Checkbox
                                    className="mt-1"
                                    checked={selected.has(target.id)}
                                    disabled={target.size_bytes === 0}
                                    onCheckedChange={(checked) =>
                                        toggle(target.id, checked === true)
                                    }
                                    aria-label={text.label}
                                />
                                <div className="min-w-0 flex-1 space-y-1">
                                    <div className="flex flex-wrap items-center gap-2">
                                        <span className="font-body-md text-body-md font-medium text-on-surface">
                                            {text.label}
                                        </span>
                                        {t(`toolkit.space.categories.${target.category}`) !==
                                            text.label && (
                                            <span className="font-body-md text-xs text-on-surface-variant">
                                                {t(`toolkit.space.categories.${target.category}`)}
                                            </span>
                                        )}
                                        <ActionTags admin={target.requires_admin} restart={false} />
                                    </div>
                                    <DetailsToggle>
                                        <p>{text.description}</p>
                                        <p>
                                            {t("toolkit.space.files", { count: target.file_count })}
                                        </p>
                                        {target.paths.length > 0 && (
                                            <p className="font-code-sm break-all">
                                                {t("toolkit.space.paths")} :{" "}
                                                {target.paths.join(" · ")}
                                            </p>
                                        )}
                                    </DetailsToggle>
                                </div>
                                <span
                                    className={`font-code-sm shrink-0 ${target.size_bytes > 0 ? "text-on-surface" : "text-on-surface-variant"}`}
                                >
                                    {target.size_bytes > 0
                                        ? formatBytes(target.size_bytes)
                                        : t("toolkit.space.empty")}
                                </span>
                            </li>
                        );
                    })}
                </ul>
            </Card>
            <p className="font-body-md text-sm text-on-surface-variant">
                {t("toolkit.common.adminNote")}
            </p>
            <div className="flex justify-end">
                <Button variant="ghost" onClick={() => void refetch()} disabled={isFetching}>
                    <span className="material-symbols-outlined text-[18px]">refresh</span>
                    {t("toolkit.common.refresh")}
                </Button>
            </div>

            <WeighFolderCard />

            <Dialog open={confirming} onOpenChange={setConfirming}>
                <DialogContent>
                    <DialogTitle className="font-headline-md text-headline-md text-on-surface">
                        {t("toolkit.space.confirmTitle", { size: formatBytes(selectedBytes) })}
                    </DialogTitle>
                    <DialogDescription className="font-body-md text-body-md mt-2 text-on-surface-variant">
                        {t("toolkit.space.confirmBody", { count: selected.size })}
                    </DialogDescription>
                    <div className="mt-6 flex justify-end gap-2">
                        <Button variant="secondary" onClick={() => setConfirming(false)}>
                            {t("toolkit.space.cancel")}
                        </Button>
                        <Button variant="destructive" onClick={() => void handleConfirm()}>
                            {t("toolkit.space.confirm")}
                        </Button>
                    </div>
                </DialogContent>
            </Dialog>
        </div>
    );
}
