import { useEffect, useRef } from "react";

import { isEditableTarget, keyComboFromEvent, type ShortcutActionId } from "@/app/shortcuts";
import { useShortcutsStore } from "@/stores/shortcutsStore";

/**
 * Écoute le raccourci configuré pour `actionId` et appelle `handler` — jamais quand le focus est dans un
 * champ de saisie (`isEditableTarget`), pour ne jamais interférer avec la frappe normale d'un formulaire
 * (docs/09-roadmap-v2.md Phase 10). `enabled` permet à l'écran appelant de désactiver l'écoute quand
 * l'action ne serait pas valide dans son état courant (ex. "confirmer" hors de la phase de confirmation),
 * plutôt que de garder un handler qui vérifierait lui-même une précondition à chaque frappe.
 */
export function useKeyboardShortcut(
    actionId: ShortcutActionId,
    handler: () => void,
    enabled = true,
) {
    const binding = useShortcutsStore((state) => state.bindings[actionId]);
    const handlerRef = useRef(handler);

    // Tenu à jour dans un effet, jamais pendant le rendu (interdit par les règles du React Compiler,
    // `react-hooks/refs`) : évite de fermer sur un `handler` obsolète dans l'écouteur `keydown` ci-dessous
    // sans pour autant re-attacher cet écouteur à chaque rendu.
    useEffect(() => {
        handlerRef.current = handler;
    });

    useEffect(() => {
        if (!enabled) return;

        function onKeyDown(event: KeyboardEvent) {
            if (isEditableTarget(event.target)) return;
            const combo = keyComboFromEvent(event);
            if (combo && combo === binding) {
                event.preventDefault();
                handlerRef.current();
            }
        }

        window.addEventListener("keydown", onKeyDown);
        return () => window.removeEventListener("keydown", onKeyDown);
    }, [binding, enabled]);
}
