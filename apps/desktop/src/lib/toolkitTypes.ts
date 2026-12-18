/**
 * Types de la boîte à outils PC, miroir exact des modèles `wg_domain::toolkit` (sérialisation serde,
 * `kebab-case` pour les énumérations).
 */

import type { RiskLevel } from "@/lib/types";

export type ActionPack =
    | "check-health"
    | "free-space"
    | "free-memory"
    | "speed-up"
    | "privacy"
    | "repair"
    | "personalize"
    | "apps";

export type HealthStatus = "good" | "unknown" | "warning" | "critical";
export type HealthGrade = "excellent" | "good" | "fair" | "poor";
export type HealthCheckId =
    | "system-disk-space"
    | "memory-pressure"
    | "uptime"
    | "startup-load"
    | "reclaimable-space"
    | "antivirus"
    | "firewall"
    | "pending-reboot";

export type HealthMeasure =
    | { kind: "percent"; value: number }
    | { kind: "bytes"; value: number }
    | { kind: "seconds"; value: number }
    | { kind: "count"; value: number }
    | { kind: "enabled"; value: boolean }
    | { kind: "unavailable" };

export interface HealthCheck {
    id: HealthCheckId;
    status: HealthStatus;
    measure: HealthMeasure;
    fix_pack: ActionPack | null;
}

export interface DiskUsage {
    mount_point: string;
    label: string;
    total_bytes: number;
    available_bytes: number;
    is_system: boolean;
}

export interface SystemSnapshot {
    os_name: string;
    os_version: string;
    hostname: string;
    cpu_brand: string;
    cpu_cores: number;
    cpu_usage_percent: number;
    memory_total_bytes: number;
    memory_used_bytes: number;
    uptime_seconds: number;
    disks: DiskUsage[];
    security: {
        antivirus_enabled: boolean | null;
        firewall_enabled: boolean | null;
        pending_reboot: boolean | null;
    };
}

export interface HealthReport {
    generated_at: string;
    score: number;
    grade: HealthGrade;
    checks: HealthCheck[];
    recommendations: PackRecommendation[];
    snapshot: SystemSnapshot;
}

export interface PackRecommendation {
    pack: ActionPack;
    severity: HealthStatus;
    checks: HealthCheckId[];
}

export type SpaceCategory =
    "temporary-files" | "system-cache" | "browser-cache" | "recycle-bin" | "developer-cache";

export interface SpaceTarget {
    id: string;
    category: SpaceCategory;
    label: string;
    description: string;
    paths: string[];
    size_bytes: number;
    file_count: number;
    requires_admin: boolean;
    risk: RiskLevel;
}

export interface SpaceReclaimOutcome {
    target_id: string;
    freed_bytes: number;
    deleted_files: number;
    skipped_files: number;
    success: boolean;
    message: string | null;
}

export interface TweakState {
    id: string;
    pack: ActionPack;
    label: string;
    description: string;
    requires_admin: boolean;
    requires_restart: boolean;
    recommended: boolean;
    enabled: boolean;
}

export interface TweakRequest {
    tweak_id: string;
    enabled: boolean;
}

export interface MaintenanceDescriptor {
    id: string;
    pack: ActionPack;
    label: string;
    description: string;
    requires_admin: boolean;
    requires_restart: boolean;
    estimated_seconds: number;
}

export interface MaintenanceOutcome {
    id: string;
    success: boolean;
    exit_code: number | null;
    output: string;
    duration_ms: number;
}

export interface StartupEntry {
    id: string;
    name: string;
    command: string;
    scope: "current-user" | "all-users" | "startup-folder";
    enabled: boolean;
    requires_admin: boolean;
}

export interface InstalledAppInfo {
    id: string;
    name: string;
    kind: "desktop" | "store";
    publisher: string | null;
    version: string | null;
    estimated_size_bytes: number | null;
    install_date: string | null;
}

export type ServiceStartMode = "automatic" | "manual" | "disabled" | "other";

export interface ServiceInfo {
    name: string;
    display_name: string;
    status: "running" | "stopped" | "other";
    start_mode: ServiceStartMode;
    optional: boolean;
    hint: string | null;
}

export interface ToolkitJournalEntry {
    id: string;
    executed_at: string;
    kind:
        | "tweak"
        | "tweak-restore"
        | "space-reclaim"
        | "maintenance"
        | "startup"
        | "service"
        | "app-uninstall"
        | "memory-sleep"
        | "memory-freeze"
        | "memory-wake"
        | "memory-close";
    target_id: string;
    detail: string;
    success: boolean;
    freed_bytes: number | null;
}

export interface DirectoryChildSize {
    name: string;
    path: string;
    is_dir: boolean;
    size_bytes: number;
    file_count: number;
}

export interface DirectorySizeReport {
    root: string;
    total_bytes: number;
    file_count: number;
    dir_count: number;
    inaccessible_count: number;
    children: DirectoryChildSize[];
    elapsed_ms: number;
}

export interface MemoryUsage {
    total_bytes: number;
    available_bytes: number;
}

export type AutoPermission = "always" | "ask" | "never";

export interface MemorySettings {
    watch_enabled: boolean;
    threshold_percent: number;
}

export interface RunningApp {
    id: string;
    name: string;
    executable: string | null;
    memory_bytes: number;
    cpu_percent: number;
    window: "foreground" | "visible" | "minimized" | "none";
    processes: { pid: number; started_at: number }[];
    protection: "system" | "security" | "shared-component" | "workspace-guardian" | null;
    state: "awake" | "asleep" | "frozen";
    permission: AutoPermission;
}

export interface MemoryOverview {
    usage: MemoryUsage;
    settings: MemorySettings;
    apps: RunningApp[];
}

export interface RamPlan {
    usage: MemoryUsage;
    threshold_percent: number;
    target_percent: number;
    needed_bytes: number;
    estimated_bytes: number;
    items: {
        app_id: string;
        name: string;
        action: "sleep" | "close";
        score: number;
        reasons: ("heavy-memory" | "idle" | "no-window" | "minimized")[];
        estimated_bytes: number;
        automatic: boolean;
    }[];
}

export type RamActionKind = "sleep" | "freeze" | "close" | "force-close";

export interface RamAction {
    app_id: string;
    kind: RamActionKind;
}

export interface RamActionOutcome extends RamAction {
    name: string;
    success: boolean;
    close_status: "closed" | "still-running" | "no-window" | null;
    freed_bytes: number;
    message: string | null;
}

export interface RamReport {
    before: MemoryUsage;
    after: MemoryUsage;
    outcomes: RamActionOutcome[];
}

export interface RamAutoPassReport {
    usage: MemoryUsage;
    triggered: boolean;
    executed: RamActionOutcome[];
    pending: RamPlan | null;
}
