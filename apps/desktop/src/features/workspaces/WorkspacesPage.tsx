import { useQuery } from "@tanstack/react-query";

import { getWorkspaceDashboard } from "@/lib/tauriClient";

import { WorkspaceCard } from "./WorkspaceCard";

/**
 * Tableau de bord multi-workspace (docs/09-roadmap-v2.md Phase 15, docs/adr/0013) : agrège, pour chaque
 * racine favorite, l'historique déjà persisté — jamais un scan, jamais une E/S disque au-delà de
 * `get_workspace_dashboard` (historique + configuration). Racines triées par espace détecté décroissant,
 * pour prioriser où lancer un scan complet.
 */
export function WorkspacesPage() {
    const { data, isLoading, error } = useQuery({
        queryKey: ["workspace-dashboard"],
        queryFn: () => getWorkspaceDashboard(),
    });

    const sorted = data ? [...data].sort((a, b) => b.detected_bytes - a.detected_bytes) : undefined;

    return (
        <div className="space-y-gutter">
            <div>
                <h2 className="font-headline-lg text-headline-lg text-on-surface">Workspaces</h2>
                <p className="font-body-md text-body-md mt-1 text-on-surface-variant">
                    Recoverable space over time for your favorite roots, from cleanup history alone
                    — never triggers a scan.
                </p>
            </div>

            {isLoading && (
                <p className="font-body-md text-body-md text-on-surface-variant">
                    Loading workspaces…
                </p>
            )}
            {error && <p className="text-error">{String(error)}</p>}

            {sorted && sorted.length === 0 && (
                <div className="rounded-xl border border-dashed border-outline-variant p-16 text-center">
                    <p className="font-body-md text-body-md text-on-surface-variant">
                        No favorite roots yet — mark a root as a favorite from the Results screen to
                        track it here.
                    </p>
                </div>
            )}

            {sorted && sorted.length > 0 && (
                <div className="grid grid-cols-1 gap-4 lg:grid-cols-2">
                    {sorted.map((summary) => (
                        <WorkspaceCard key={summary.root} summary={summary} />
                    ))}
                </div>
            )}
        </div>
    );
}
