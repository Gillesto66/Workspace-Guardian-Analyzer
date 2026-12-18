import { useEffect, useRef } from "react";
import { useQuery, useQueryClient } from "@tanstack/react-query";
import { useTranslation } from "react-i18next";

import { notifyRamPlan } from "@/app/notifications";
import { TOOLKIT_KEYS } from "@/features/toolkit/useToolkitQueries";
import { formatBytes } from "@/lib/formatters";
import { loadRamSettings, runRamAutoPass } from "@/lib/toolkitClient";

const PASS_INTERVAL_MS = 60_000;

/**
 * Surveillance de la RAM tant que l'application est ouverte, si l'utilisateur l'a activée. Le moteur décide :
 * il n'endort que les applications autorisées en permanence. Le reste du plan ne donne lieu qu'à une
 * notification, une seule fois par dépassement du seuil.
 */
export function RamWatcher() {
    const { t } = useTranslation();
    const queryClient = useQueryClient();
    const alreadyNotified = useRef(false);

    const settings = useQuery({
        queryKey: TOOLKIT_KEYS.ramSettings,
        queryFn: loadRamSettings,
        retry: false,
    });
    const pass = useQuery({
        queryKey: TOOLKIT_KEYS.ramAutoPass,
        queryFn: runRamAutoPass,
        enabled: settings.data?.watch_enabled === true,
        refetchInterval: PASS_INTERVAL_MS,
        // La fenêtre réduite est précisément le cas d'usage.
        refetchIntervalInBackground: true,
        retry: false,
    });

    const report = pass.data;
    useEffect(() => {
        if (!report) return;
        if (report.executed.length > 0) {
            void queryClient.invalidateQueries({ queryKey: TOOLKIT_KEYS.ram });
            void queryClient.invalidateQueries({ queryKey: TOOLKIT_KEYS.journal });
        }
        if (!report.pending) {
            alreadyNotified.current = false;
            return;
        }
        if (!alreadyNotified.current) {
            alreadyNotified.current = true;
            void notifyRamPlan(
                t("toolkit.ram.notifyTitle"),
                t("toolkit.ram.notifyBody", {
                    size: formatBytes(report.pending.estimated_bytes),
                }),
            );
        }
    }, [report, queryClient, t]);

    return null;
}
