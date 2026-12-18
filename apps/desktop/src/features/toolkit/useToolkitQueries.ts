/**
 * Requêtes et mutations React Query de la boîte à outils. Toute mutation invalide le journal et la
 * requête qu'elle modifie : l'interface reflète toujours l'état réel relu sur le système, jamais un état
 * supposé.
 */

import { useMutation, useQuery, useQueryClient, type QueryKey } from "@tanstack/react-query";

import { checkHealth } from "@/lib/toolkitClient";

export const TOOLKIT_KEYS = {
    health: ["toolkit", "health"] as const,
    space: (includeDev: boolean) => ["toolkit", "space", includeDev] as const,
    tweaks: (pack: string) => ["toolkit", "tweaks", pack] as const,
    maintenance: (pack: string) => ["toolkit", "maintenance", pack] as const,
    startup: ["toolkit", "startup"] as const,
    apps: ["toolkit", "apps"] as const,
    services: (all: boolean) => ["toolkit", "services", all] as const,
    ram: ["toolkit", "ram"] as const,
    ramSettings: ["toolkit", "ram-settings"] as const,
    ramAutoPass: ["toolkit", "ram-auto-pass"] as const,
    journal: ["toolkit", "journal"] as const,
};

/** Bilan de santé partagé par le tableau de bord et la page dédiée. Jamais lancé automatiquement : la
 * vérification prend quelques secondes (mesure disque, Centre de sécurité) et reste une action explicite. */
export function useHealthReport() {
    return useQuery({
        queryKey: TOOLKIT_KEYS.health,
        queryFn: checkHealth,
        enabled: false,
        staleTime: Infinity,
    });
}

export function useToolkitMutation<TArgs, TResult>(
    action: (args: TArgs) => Promise<TResult>,
    invalidate: QueryKey[],
) {
    const queryClient = useQueryClient();
    return useMutation({
        mutationFn: action,
        onSettled: async () => {
            await Promise.all(
                [...invalidate, TOOLKIT_KEYS.journal].map((queryKey) =>
                    queryClient.invalidateQueries({ queryKey }),
                ),
            );
        },
    });
}
