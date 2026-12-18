/**
 * Client Tauri typé (docs/03-arborescence.md `lib/tauriClient.ts`) : seul point du frontend qui appelle
 * `invoke`/`listen` directement — toutes les features passent par ces fonctions, jamais par un `invoke`
 * ad hoc dispersé dans les composants.
 *
 * `callCommand`/`subscribeEvent` détournent vers `window.__E2E_MOCKS__` quand présent (docs/adr/0007) :
 * les tests Playwright tournent contre le frontend seul (`vite preview`), sans runtime Tauri réel, et
 * injectent ce mock via `page.addInitScript` plutôt que de reproduire le protocole IPC interne de Tauri.
 */

import { invoke } from "@tauri-apps/api/core";
import { listen, type UnlistenFn } from "@tauri-apps/api/event";

import type {
    CleanupCandidate,
    CleanupHistoryEntry,
    CustomRule,
    DeletionBehavior,
    DeletionStrategy,
    LocateInTrashResult,
    PluginDescriptor,
    ReportBranding,
    ScanEvent,
    ScanOutcome,
    ScanProfile,
    ScanSession,
    WorkspaceSummary,
} from "@/lib/types";

export interface E2eMocks {
    invoke: (command: string, args?: Record<string, unknown>) => Promise<unknown>;
    listen: (event: string, handler: (payload: unknown) => void) => () => void;
    /** Opt-in explicite pour tester le tutoriel de découverte (`useOnboardingStore`) : par défaut, un
     * contexte Playwright (localStorage vide = "premier lancement") ne doit jamais ouvrir automatiquement
     * cette boîte de dialogue plein écran, qui bloquerait tous les autres tests e2e sans rapport avec
     * l'onboarding. Seul `onboarding-tutorial.spec.ts` met ce champ à `true`. */
    showOnboarding?: boolean;
}

declare global {
    interface Window {
        __E2E_MOCKS__?: E2eMocks;
    }
}

/** Point d'appel unique de l'IPC, partagé avec `toolkitClient.ts`. */
export async function callCommand<T>(command: string, args?: Record<string, unknown>): Promise<T> {
    if (window.__E2E_MOCKS__) {
        return window.__E2E_MOCKS__.invoke(command, args) as Promise<T>;
    }
    return invoke<T>(command, args);
}

async function subscribeEvent<T>(
    event: string,
    handler: (payload: T) => void,
): Promise<UnlistenFn> {
    if (window.__E2E_MOCKS__) {
        const unsubscribe = window.__E2E_MOCKS__.listen(
            event,
            handler as (payload: unknown) => void,
        );
        return async () => unsubscribe();
    }
    return listen<T>(event, (e) => handler(e.payload));
}

export interface StartScanRequest {
    path: string;
    followSymlinks: boolean;
    dryRun: boolean;
}

export interface StartScanResponse {
    scanHandle: string;
}

export async function startScan(request: StartScanRequest): Promise<StartScanResponse> {
    return callCommand<StartScanResponse>("start_scan", { request });
}

export async function cancelScan(scanHandle: string): Promise<void> {
    await callCommand("cancel_scan", { scanHandle });
}

export async function onScanProgress(
    scanHandle: string,
    handler: (events: ScanEvent[]) => void,
): Promise<UnlistenFn> {
    return subscribeEvent<ScanEvent[]>(`scan://progress/${scanHandle}`, handler);
}

export async function onScanResult(
    scanHandle: string,
    handler: (outcome: ScanOutcome) => void,
): Promise<UnlistenFn> {
    return subscribeEvent<ScanOutcome>(`scan://result/${scanHandle}`, handler);
}

export async function onScanError(
    scanHandle: string,
    handler: (message: string) => void,
): Promise<UnlistenFn> {
    return subscribeEvent<string>(`scan://scan-error/${scanHandle}`, handler);
}

export async function listFavorites(): Promise<string[]> {
    return callCommand<string[]>("list_favorites");
}

export async function addFavorite(path: string): Promise<string[]> {
    return callCommand<string[]>("add_favorite", { path });
}

export async function removeFavorite(path: string): Promise<string[]> {
    return callCommand<string[]>("remove_favorite", { path });
}

export async function listExclusions(): Promise<string[]> {
    return callCommand<string[]>("list_exclusions");
}

export async function addExclusion(path: string): Promise<string[]> {
    return callCommand<string[]>("add_exclusion", { path });
}

export async function removeExclusion(path: string): Promise<string[]> {
    return callCommand<string[]>("remove_exclusion", { path });
}

/** Plugins WASM Tier 2 découverts (docs/adr/0009), activés ou non. */
export async function listAvailablePlugins(): Promise<PluginDescriptor[]> {
    return callCommand<PluginDescriptor[]>("list_available_plugins");
}

export async function listEnabledPlugins(): Promise<string[]> {
    return callCommand<string[]>("list_enabled_plugins");
}

export async function setEnabledPlugins(ids: string[]): Promise<string[]> {
    return callCommand<string[]>("set_enabled_plugins", { ids });
}

/** Profils de scan nommés et réutilisables (docs/09-roadmap-v2.md Phase 10). */
export async function listScanProfiles(): Promise<ScanProfile[]> {
    return callCommand<ScanProfile[]>("list_scan_profiles");
}

export async function saveScanProfile(profile: ScanProfile): Promise<ScanProfile[]> {
    return callCommand<ScanProfile[]>("save_scan_profile", { profile });
}

export async function deleteScanProfile(name: string): Promise<ScanProfile[]> {
    return callCommand<ScanProfile[]>("delete_scan_profile", { name });
}

export interface ExecuteCleanupRequest {
    sessionId: string;
    items: CleanupCandidate[];
    reviewedCandidateIds: string[];
    dryRun: boolean;
    /** V3 Axe 4 — absent/`undefined` conserve le comportement historique (repli automatique trash→permanent). */
    deletionStrategy?: DeletionStrategy;
}

export async function executeCleanup(request: ExecuteCleanupRequest): Promise<CleanupHistoryEntry> {
    return callCommand<CleanupHistoryEntry>("execute_cleanup", { request });
}

export async function listHistory(sessionId?: string): Promise<CleanupHistoryEntry[]> {
    return callCommand<CleanupHistoryEntry[]>("list_history", {
        request: { sessionId: sessionId ?? null },
    });
}

/** Localise un élément d'historique dans la corbeille système et ouvre l'explorateur de fichiers
 * (docs/09-roadmap-v2.md Phase 14, docs/adr/0012) — `path` est le chemin d'origine (`CleanupHistoryItem.path`),
 * jamais un chemin dans la corbeille elle-même (résolu côté backend). */
export async function locateInTrash(path: string): Promise<LocateInTrashResult> {
    return callCommand<LocateInTrashResult>("locate_in_trash", { path });
}

export type ReportFormat = "json" | "csv" | "html";

export interface GenerateReportRequest {
    format: ReportFormat;
    session: ScanSession;
    candidates: CleanupCandidate[];
}

export async function generateReport(request: GenerateReportRequest): Promise<string> {
    return callCommand<string>("generate_report", { request });
}

export async function writeTextFile(path: string, content: string): Promise<void> {
    await callCommand("write_text_file", { path, content });
}

/** Modèle de rapport personnalisé (docs/09-roadmap-v2.md Phase 10) — appliqué automatiquement par
 * `generate_report` côté backend, jamais besoin de le repasser explicitement à chaque génération. */
export async function getReportBranding(): Promise<ReportBranding> {
    return callCommand<ReportBranding>("get_report_branding");
}

export async function setReportBranding(branding: ReportBranding): Promise<ReportBranding> {
    return callCommand<ReportBranding>("set_report_branding", { branding });
}

/** Tableau de bord multi-workspace (docs/09-roadmap-v2.md Phase 15, docs/adr/0013) — construit uniquement
 * depuis l'historique et les favoris déjà persistés, ne déclenche jamais de scan. */
export async function getWorkspaceDashboard(): Promise<WorkspaceSummary[]> {
    return callCommand<WorkspaceSummary[]>("get_workspace_dashboard");
}

/** Préférence globale de suppression (V3 Axe 4, docs/11-roadmap-v3.md Phase 5). */
export async function getDeletionBehavior(): Promise<DeletionBehavior> {
    return callCommand<DeletionBehavior>("get_deletion_behavior");
}

export async function setDeletionBehavior(behavior: DeletionBehavior): Promise<DeletionBehavior> {
    return callCommand<DeletionBehavior>("set_deletion_behavior", { behavior });
}

/** Mode System Plus (V3, docs/adr/0015, docs/11-roadmap-v3.md Phase 6) — résidus d'applications avec
 * preuve croisée, jamais déclenché automatiquement, uniquement sur demande explicite de l'utilisateur. */
export async function scanSystemResidues(): Promise<CleanupCandidate[]> {
    return callCommand<CleanupCandidate[]>("scan_system_residues");
}

/** Mode Custom Cleanup (V3, docs/adr/0016, docs/11-roadmap-v3.md Phase 7). */
export async function listCustomRules(): Promise<CustomRule[]> {
    return callCommand<CustomRule[]>("list_custom_rules");
}

export async function saveCustomRule(rule: CustomRule): Promise<CustomRule[]> {
    return callCommand<CustomRule[]>("save_custom_rule", { rule });
}

export async function deleteCustomRule(id: string): Promise<CustomRule[]> {
    return callCommand<CustomRule[]>("delete_custom_rule", { id });
}

/** Aperçu d'une règle — jamais persistée par cet appel (mission V3 §10, aperçu obligatoire avant toute
 * exécution). */
export async function evaluateCustomRule(rule: CustomRule): Promise<CleanupCandidate[]> {
    return callCommand<CleanupCandidate[]>("evaluate_custom_rule", { rule });
}
