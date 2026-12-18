import type { QueryKey } from "@tanstack/react-query";
import { useTranslation } from "react-i18next";

import { Button } from "@/components/ui/button";
import { Switch } from "@/components/ui/switch";
import { ActionTags, DetailsToggle, ErrorNote } from "@/features/toolkit/components/ToolkitParts";
import { useItemText } from "@/features/toolkit/toolkitModel";
import { useToolkitMutation } from "@/features/toolkit/useToolkitQueries";
import { applyTweaks, restoreTweak } from "@/lib/toolkitClient";
import type { TweakState } from "@/lib/toolkitTypes";

/**
 * Un réglage : interrupteur immédiat (réversible, journalisé — aucune confirmation supplémentaire),
 * détails et annulation exacte de la dernière modification à un clic.
 */
export function TweakRow({ tweak, queryKey }: { tweak: TweakState; queryKey: QueryKey }) {
    const { t } = useTranslation();
    const itemText = useItemText();
    const text = itemText(tweak.id, tweak.label, tweak.description);
    const toggle = useToolkitMutation(
        (enabled: boolean) => applyTweaks([{ tweak_id: tweak.id, enabled }]),
        [queryKey],
    );
    const restore = useToolkitMutation(() => restoreTweak(tweak.id), [queryKey]);

    return (
        <li className="flex items-start gap-4 px-5 py-4">
            <div className="min-w-0 flex-1 space-y-1">
                <div className="flex flex-wrap items-center gap-2">
                    <label
                        htmlFor={`tweak-${tweak.id}`}
                        className="font-body-md text-body-md font-medium text-on-surface"
                    >
                        {text.label}
                    </label>
                    <ActionTags
                        admin={tweak.requires_admin}
                        restart={tweak.requires_restart}
                        recommended={tweak.recommended}
                    />
                </div>
                <DetailsToggle>
                    <p>{text.description}</p>
                    <p className="font-code-sm">{tweak.id}</p>
                    <Button
                        variant="ghost"
                        size="compact"
                        className="-ml-3"
                        disabled={restore.isPending}
                        onClick={() => restore.mutate(undefined)}
                    >
                        <span className="material-symbols-outlined text-[16px]">undo</span>
                        {t("toolkit.common.restore")}
                    </Button>
                </DetailsToggle>
                <ErrorNote error={toggle.error ?? restore.error} />
            </div>
            <Switch
                id={`tweak-${tweak.id}`}
                checked={toggle.isPending ? toggle.variables : tweak.enabled}
                disabled={toggle.isPending}
                onCheckedChange={(enabled) => toggle.mutate(enabled)}
            />
        </li>
    );
}
