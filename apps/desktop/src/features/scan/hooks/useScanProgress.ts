import { useCallback } from "react";

import { notifyScanCompleted } from "@/app/notifications";
import {
    cancelScan,
    onScanError,
    onScanProgress,
    onScanResult,
    startScan,
} from "@/lib/tauriClient";
import { formatBytes } from "@/lib/formatters";
import { useScanStore } from "@/stores/scanStore";

export interface StartScanOptions {
    followSymlinks: boolean;
    dryRun: boolean;
}

/**
 * Orchestration du scan (docs/03-arborescence.md `features/scan/hooks/useScanProgress.ts`) : démarre un
 * scan, abonne les écouteurs d'événements Tauri qui alimentent `useScanStore`. Les écouteurs sont créés
 * indépendamment du cycle de vie d'un composant précis (pas dans un `useEffect` d'écran) : le scan se
 * poursuit côté backend même si l'utilisateur navigue ailleurs, et le store continue de se mettre à jour.
 */
export function useScanProgress() {
    const state = useScanStore();

    const start = useCallback(async (path: string, options: StartScanOptions) => {
        useScanStore.getState().reset(path);

        const { scanHandle } = await startScan({
            path,
            followSymlinks: options.followSymlinks,
            dryRun: options.dryRun,
        });
        useScanStore.getState().setScanHandle(scanHandle);

        await onScanProgress(scanHandle, (events) => useScanStore.getState().appendEvents(events));
        await onScanResult(scanHandle, (outcome) => {
            useScanStore.getState().setOutcome(outcome);
            void notifyScanCompleted(
                "Workspace Guardian",
                `Scan complete — ${formatBytes(outcome.session.stats.reclaimable_bytes)} reclaimable`,
            );
        });
        await onScanError(scanHandle, (message) => useScanStore.getState().setError(message));
    }, []);

    const cancel = useCallback(async () => {
        const handle = useScanStore.getState().scanHandle;
        if (handle) {
            await cancelScan(handle);
        }
    }, []);

    return { ...state, start, cancel };
}
