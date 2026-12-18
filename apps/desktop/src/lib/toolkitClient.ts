/**
 * Client typé de la boîte à outils PC (commandes `toolkit_*`, docs/adr/0017). Passe par le même
 * `callCommand` que `tauriClient.ts`, donc par les mocks Playwright en e2e.
 */

import { callCommand } from "@/lib/tauriClient";
import type {
    ActionPack,
    AutoPermission,
    DirectorySizeReport,
    HealthReport,
    InstalledAppInfo,
    MaintenanceDescriptor,
    MaintenanceOutcome,
    MemoryOverview,
    MemorySettings,
    RamAction,
    RamAutoPassReport,
    RamPlan,
    RamReport,
    ServiceInfo,
    ServiceStartMode,
    SpaceReclaimOutcome,
    SpaceTarget,
    StartupEntry,
    ToolkitJournalEntry,
    TweakRequest,
    TweakState,
} from "@/lib/toolkitTypes";

export const checkHealth = () => callCommand<HealthReport>("toolkit_check_health");

export const healthPresentation = (report: HealthReport) =>
    callCommand<string>("toolkit_health_presentation", { report });

export const previewSpace = (includeDeveloperCaches: boolean) =>
    callCommand<SpaceTarget[]>("toolkit_preview_space", { includeDeveloperCaches });

export const freeSpace = (targetIds: string[], includeDeveloperCaches: boolean) =>
    callCommand<SpaceReclaimOutcome[]>("toolkit_free_space", { targetIds, includeDeveloperCaches });

export const listTweaks = (pack: ActionPack | null) =>
    callCommand<TweakState[]>("toolkit_list_tweaks", { pack });

export const applyTweaks = (requests: TweakRequest[]) =>
    callCommand<unknown[]>("toolkit_apply_tweaks", { requests });

export const applyRecommended = (pack: ActionPack) =>
    callCommand<unknown[]>("toolkit_apply_recommended", { pack });

export const restoreTweak = (id: string) => callCommand<void>("toolkit_restore_tweak", { id });

export const listMaintenance = (pack: ActionPack | null) =>
    callCommand<MaintenanceDescriptor[]>("toolkit_list_maintenance", { pack });

export const runMaintenance = (id: string) =>
    callCommand<MaintenanceOutcome>("toolkit_run_maintenance", { id });

export const listStartup = () => callCommand<StartupEntry[]>("toolkit_list_startup");

export const setStartup = (id: string, enabled: boolean) =>
    callCommand<void>("toolkit_set_startup", { id, enabled });

export const listApps = () => callCommand<InstalledAppInfo[]>("toolkit_list_apps");

export const uninstallApp = (id: string) => callCommand<void>("toolkit_uninstall_app", { id });

export const listServices = (optionalOnly: boolean) =>
    callCommand<ServiceInfo[]>("toolkit_list_services", { optionalOnly });

export const setService = (name: string, mode: ServiceStartMode) =>
    callCommand<void>("toolkit_set_service", { name, mode });

export const loadToolkitJournal = () => callCommand<ToolkitJournalEntry[]>("toolkit_journal");

export const measureDirectory = (path: string, top: number) =>
    callCommand<DirectorySizeReport>("toolkit_measure_directory", { path, top });

export const loadRamOverview = () => callCommand<MemoryOverview>("toolkit_memory_overview");

export const loadRamPlan = () => callCommand<RamPlan>("toolkit_memory_plan");

export const applyRam = (actions: RamAction[]) =>
    callCommand<RamReport>("toolkit_memory_apply", { actions });

export const wakeApp = (appId: string) => callCommand<void>("toolkit_memory_wake", { appId });

export const setRamPermission = (appId: string, permission: AutoPermission) =>
    callCommand<void>("toolkit_memory_set_permission", { appId, permission });

export const loadRamSettings = () => callCommand<MemorySettings>("toolkit_memory_settings");

export const setRamSettings = (settings: MemorySettings) =>
    callCommand<void>("toolkit_memory_set_settings", { settings });

export const runRamAutoPass = () => callCommand<RamAutoPassReport>("toolkit_memory_auto_pass");
