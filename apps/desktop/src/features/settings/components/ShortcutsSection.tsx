import { useEffect, useState } from "react";
import { useTranslation } from "react-i18next";

import { Button } from "@/components/ui/button";
import { SHORTCUT_ACTIONS, keyComboFromEvent, type ShortcutActionId } from "@/app/shortcuts";
import { useShortcutsStore } from "@/stores/shortcutsStore";

export function ShortcutsSection() {
    const { t } = useTranslation();
    const { bindings, setBinding, resetBinding, conflictingAction } = useShortcutsStore();
    const [recording, setRecording] = useState<ShortcutActionId | null>(null);
    const [conflictMessage, setConflictMessage] = useState<string | null>(null);

    useEffect(() => {
        if (!recording) return;
        const actionId = recording;

        function onKeyDown(event: KeyboardEvent) {
            event.preventDefault();
            const combo = keyComboFromEvent(event);
            if (!combo) return;

            const conflictWith = conflictingAction(actionId, combo);
            if (conflictWith) {
                const conflictingLabel = SHORTCUT_ACTIONS.find(
                    (a) => a.id === conflictWith,
                )?.labelKey;
                setConflictMessage(
                    t("settings.shortcutConflict", {
                        action: conflictingLabel ? t(conflictingLabel) : conflictWith,
                    }),
                );
                return;
            }

            setBinding(actionId, combo);
            setConflictMessage(null);
            setRecording(null);
        }

        window.addEventListener("keydown", onKeyDown);
        return () => window.removeEventListener("keydown", onKeyDown);
    }, [recording, conflictingAction, setBinding, t]);

    return (
        <section className="rounded-lg border border-outline-variant bg-surface-container-low p-6">
            <h3 className="font-label-caps text-label-caps mb-1 uppercase tracking-wider text-on-surface-variant">
                {t("settings.shortcuts")}
            </h3>
            <p className="font-body-md text-body-md mb-4 text-on-surface-variant">
                {t("settings.shortcutsSubtitle")}
            </p>
            <ul className="space-y-2">
                {SHORTCUT_ACTIONS.map((action) => (
                    <li
                        key={action.id}
                        className="flex items-center justify-between rounded border border-outline-variant/50 px-3 py-2"
                    >
                        <span className="font-body-md text-body-md text-on-surface">
                            {t(action.labelKey)}
                        </span>
                        <div className="flex items-center gap-2">
                            <kbd className="font-code-sm text-code-sm rounded border border-outline-variant bg-surface-container px-2 py-1 text-on-surface-variant">
                                {recording === action.id
                                    ? t("settings.shortcutRecording")
                                    : bindings[action.id]}
                            </kbd>
                            <Button
                                size="compact"
                                variant="secondary"
                                onClick={() => {
                                    setConflictMessage(null);
                                    setRecording(action.id);
                                }}
                            >
                                {t("settings.shortcutChange")}
                            </Button>
                            <Button
                                size="compact"
                                variant="ghost"
                                onClick={() => resetBinding(action.id)}
                            >
                                {t("settings.shortcutReset")}
                            </Button>
                        </div>
                    </li>
                ))}
            </ul>
            {conflictMessage && <p className="mt-3 text-error">{conflictMessage}</p>}
        </section>
    );
}
