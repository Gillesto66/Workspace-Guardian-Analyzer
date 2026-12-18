/**
 * Types miroir des DTO Rust (docs/03-arborescence.md `lib/types.ts`). Maintenus manuellement en
 * cohérence avec `wg-domain`/`wg-application` — voir la représentation serde de chaque type source pour
 * la forme JSON exacte (enums à tag externe par défaut, `SystemTime`/`Duration` en `{secs, nanos}`).
 */

/** 4 niveaux depuis la V3 (docs/adr/0014-risk-level-four-tiers.md) — anciennement "safe" | "caution" |
 * "manual" en V1/V2. */
export type RiskLevel = "safe" | "review-recommended" | "advanced" | "high-risk";

/** Préférence globale de suppression (V3 Axe 4, `AppConfig.default_deletion_behavior`). */
export type DeletionBehavior = "move-to-trash" | "ask-every-time" | "permanent-delete";

/** Choix explicite Trash/Permanent pour un nettoyage donné (V3 Axe 4, `CleanupRequest.deletion_strategy`). */
export type DeletionStrategy = "move-to-trash" | "permanent-delete";

export type CandidateKind = "directory" | "file";

export type CleanupCategory =
    | "dependencies"
    | "build-cache"
    | "virtual-env"
    | "logs"
    | "archive"
    | "video-media"
    | "database-file"
    | "sql-dump"
    | "iso-image"
    | "large-binary"
    | "duplicate-file"
    | "app-residue"
    | "other";

/** V3 — dérivé de `CandidateOrigin`, jamais un champ séparé côté backend (voir `CandidateOrigin::mode`). */
export type CleanupMode = "developer" | "system-plus" | "custom";

export type CandidateOrigin =
    | { EcosystemRule: { ecosystem_id: string; trigger_file: string; rule_target_id: string } }
    | { Heuristic: { detector_id: string; matched_signal: string } }
    | { OrphanHeuristic: { expected_ecosystem_id: string } }
    | "RawSizeAggregate"
    | {
          PluginRule: {
              plugin_id: string;
              ecosystem_id: string;
              trigger_file: string;
              rule_target_id: string;
          };
      }
    | { DuplicateContent: { content_hash: string; duplicate_of: string } }
    | { SystemResidue: { associated_app_name: string | null; evidence: string } }
    | { CustomRule: { rule_id: string; rule_name: string } };

export interface SystemTimeDto {
    secs_since_epoch: number;
    nanos_since_epoch: number;
}

export interface DurationDto {
    secs: number;
    nanos: number;
}

export interface CleanupCandidate {
    id: string;
    path: string;
    kind: CandidateKind;
    size: number;
    origin: CandidateOrigin;
    risk: RiskLevel;
    confidence: number;
    category: CleanupCategory;
    last_modified: SystemTimeDto;
    description: string;
    is_excluded_permanently: boolean;
    is_favorite: boolean;
}

export type ScanStatus = "Running" | "Paused" | "Cancelled" | "Completed" | "Failed";

export interface ScanStats {
    files_scanned: number;
    directories_scanned: number;
    bytes_scanned: number;
    candidates_found: number;
    reclaimable_bytes: number;
    errors: number;
    permission_denied: number;
    symlinks_skipped: number;
    network_paths_detected: number;
    duration: DurationDto;
}

export interface ScanCheckpoint {
    root: string;
    completed_subpaths: string[];
    saved_at: string;
}

export interface ScanOptions {
    follow_symlinks: boolean;
    respect_gitignore: boolean;
    include_network_paths: boolean;
    max_parallelism: number | null;
    permanent_exclusions: string[];
    dry_run: boolean;
}

export interface ScanSession {
    id: string;
    roots: string[];
    started_at: string;
    finished_at: string | null;
    status: ScanStatus;
    stats: ScanStats;
    checkpoints: ScanCheckpoint[];
    options: ScanOptions;
}

export interface ScanOutcome {
    session: ScanSession;
    top_candidates: CleanupCandidate[];
    /** Candidats trouvés mais écartés par le plafond de rétention du moteur. */
    omitted_candidates?: number;
}

export type ScanWarning =
    | { PermissionDenied: { path: string } }
    | { SymlinkCycleDetected: { path: string } }
    | { NetworkFilesystemDetected: { path: string } }
    | { IoError: { path: string; message: string } }
    | { LockedFile: { path: string } };

export type ScanEvent =
    | { Started: { session_id: string; roots: string[] } }
    | { DirectoryEntered: { path: string } }
    | { EcosystemDetected: { root: string; ecosystem_id: string; trigger_file: string } }
    | { CandidateFound: CleanupCandidate }
    | { Progress: ScanStats }
    | { Warning: ScanWarning }
    | { Checkpoint: ScanCheckpoint }
    | { Completed: ScanStats }
    | { Cancelled: { at: string; partial_stats: ScanStats } }
    | { Failed: { error: string } };

export type CleanupOutcome =
    "MovedToTrash" | "DeletedPermanently" | { Failed: { reason: string } } | "SkippedStateChanged";

export interface CleanupHistoryItem {
    path: string;
    size: number;
    origin: CandidateOrigin;
    outcome: CleanupOutcome;
}

export interface CleanupHistoryEntry {
    id: string;
    session_id: string;
    executed_at: string;
    dry_run: boolean;
    items: CleanupHistoryItem[];
    total_reclaimed: number;
    disk_usage_before: number;
    disk_usage_after: number | null;
}

export interface PluginDescriptor {
    id: string;
    name: string;
    version: string;
    verified: boolean;
}

export interface ScanProfile {
    name: string;
    roots: string[];
    options: ScanOptions;
}

export interface ReportBranding {
    header_html: string | null;
    footer_html: string | null;
}

/** Règle Custom Cleanup définie par l'utilisateur (V3, docs/11-roadmap-v3.md Phase 7). */
export interface CustomRule {
    id: string;
    name: string;
    extensions: string[];
    min_size_bytes: number | null;
    min_age_days: number | null;
    locations: string[];
}

export interface AppConfig {
    default_scan_options: ScanOptions;
    favorites: string[];
    enabled_plugins: string[];
    scan_profiles: ScanProfile[];
    report_branding: ReportBranding | null;
    default_deletion_behavior: DeletionBehavior;
    custom_rules: CustomRule[];
}

/** Résultat de "Localiser dans la corbeille" (docs/09-roadmap-v2.md Phase 14, docs/adr/0012). */
export type LocateInTrashResult =
    { kind: "located" } | { kind: "trash_root_only" } | { kind: "not_found" };

/** Tableau de bord multi-workspace (docs/09-roadmap-v2.md Phase 15, docs/adr/0013). */
export interface TrendPoint {
    at: string;
    detected_bytes: number;
    reclaimed_bytes: number;
}

export interface WorkspaceSummary {
    root: string;
    last_activity_at: string | null;
    detected_bytes: number;
    reclaimed_bytes: number;
    trend: TrendPoint[];
}
