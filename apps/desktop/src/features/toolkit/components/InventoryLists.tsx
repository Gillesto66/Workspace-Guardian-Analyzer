import { useMemo, useState } from "react";
import { useQuery } from "@tanstack/react-query";
import { useTranslation } from "react-i18next";

import { Button } from "@/components/ui/button";
import { Dialog, DialogContent, DialogDescription, DialogTitle } from "@/components/ui/dialog";
import { Switch } from "@/components/ui/switch";
import {
    ActionTags,
    DetailsToggle,
    ErrorNote,
    Tag,
} from "@/features/toolkit/components/ToolkitParts";
import { TOOLKIT_KEYS, useToolkitMutation } from "@/features/toolkit/useToolkitQueries";
import { formatBytes } from "@/lib/formatters";
import {
    listApps,
    listServices,
    listStartup,
    setService,
    setStartup,
    uninstallApp,
} from "@/lib/toolkitClient";
import type { InstalledAppInfo, ServiceStartMode } from "@/lib/toolkitTypes";

const LIST = "card-level-1 divide-y divide-outline-variant/40 rounded-xl";
const ROW = "flex items-center gap-4 px-5 py-3";

export function AppsList() {
    const { t } = useTranslation();
    const [search, setSearch] = useState("");
    const [pending, setPending] = useState<InstalledAppInfo | null>(null);
    const [started, setStarted] = useState<string | null>(null);
    const { data, isLoading, error } = useQuery({ queryKey: TOOLKIT_KEYS.apps, queryFn: listApps });
    const uninstall = useToolkitMutation((id: string) => uninstallApp(id), []);

    const apps = useMemo(() => {
        const needle = search.trim().toLowerCase();
        return (data ?? []).filter(
            (app) =>
                !needle ||
                app.name.toLowerCase().includes(needle) ||
                (app.publisher ?? "").toLowerCase().includes(needle),
        );
    }, [data, search]);

    async function confirmUninstall(app: InstalledAppInfo) {
        setPending(null);
        await uninstall.mutateAsync(app.id);
        setStarted(app.name);
    }

    return (
        <div className="space-y-3">
            <div className="flex flex-wrap items-center justify-between gap-3">
                <input
                    type="search"
                    value={search}
                    onChange={(event) => setSearch(event.target.value)}
                    placeholder={t("toolkit.apps.search")}
                    aria-label={t("toolkit.apps.search")}
                    className="font-body-md h-10 w-full max-w-sm rounded-md border border-outline-variant bg-surface-container-lowest px-3 text-on-surface focus:border-primary focus:outline-none"
                />
                <span className="font-body-md text-sm text-on-surface-variant">
                    {t("toolkit.apps.count", { count: apps.length })}
                </span>
            </div>
            {started && (
                <p role="status" className="font-body-md text-sm text-secondary">
                    {t("toolkit.apps.uninstallStarted", { name: started })}
                </p>
            )}
            <ErrorNote error={error ?? uninstall.error} />
            {isLoading && <p className="text-on-surface-variant">{t("toolkit.common.loading")}</p>}
            <ul className={LIST}>
                {apps.map((app) => (
                    <li key={app.id} className={ROW}>
                        <div className="min-w-0 flex-1">
                            <p className="font-body-md text-body-md truncate font-medium text-on-surface">
                                {app.name}
                            </p>
                            <p className="font-body-md truncate text-xs text-on-surface-variant">
                                {[app.publisher, app.version, app.install_date]
                                    .filter(Boolean)
                                    .join(" · ")}
                            </p>
                        </div>
                        <Tag>
                            {app.kind === "store"
                                ? t("toolkit.apps.store")
                                : t("toolkit.apps.desktop")}
                        </Tag>
                        <span className="font-code-sm w-24 text-right text-on-surface-variant">
                            {app.estimated_size_bytes !== null
                                ? formatBytes(app.estimated_size_bytes)
                                : "—"}
                        </span>
                        <Button variant="secondary" size="compact" onClick={() => setPending(app)}>
                            {t("toolkit.apps.uninstall")}
                        </Button>
                    </li>
                ))}
            </ul>
            <Dialog open={pending !== null} onOpenChange={(open) => !open && setPending(null)}>
                <DialogContent>
                    <DialogTitle className="font-headline-md text-headline-md text-on-surface">
                        {t("toolkit.apps.confirmUninstall", { name: pending?.name ?? "" })}
                    </DialogTitle>
                    <DialogDescription className="font-body-md text-body-md mt-2 text-on-surface-variant">
                        {t("toolkit.apps.confirmUninstallBody")}
                    </DialogDescription>
                    <div className="mt-6 flex justify-end gap-2">
                        <Button variant="secondary" onClick={() => setPending(null)}>
                            {t("toolkit.space.cancel")}
                        </Button>
                        <Button
                            variant="destructive"
                            onClick={() => pending && void confirmUninstall(pending)}
                        >
                            {t("toolkit.apps.uninstall")}
                        </Button>
                    </div>
                </DialogContent>
            </Dialog>
        </div>
    );
}

export function StartupList() {
    const { t } = useTranslation();
    const { data, error, isLoading } = useQuery({
        queryKey: TOOLKIT_KEYS.startup,
        queryFn: listStartup,
    });
    const toggle = useToolkitMutation(
        ({ id, enabled }: { id: string; enabled: boolean }) => setStartup(id, enabled),
        [TOOLKIT_KEYS.startup, TOOLKIT_KEYS.health],
    );
    const entries = data ?? [];

    return (
        <div className="space-y-3">
            <p className="font-body-md text-body-md text-on-surface-variant">
                {t("toolkit.apps.startupCount", {
                    enabled: entries.filter((entry) => entry.enabled).length,
                    total: entries.length,
                })}{" "}
                · {t("toolkit.apps.startupHint")}
            </p>
            <ErrorNote error={error ?? toggle.error} />
            {isLoading && <p className="text-on-surface-variant">{t("toolkit.common.loading")}</p>}
            <ul className={LIST}>
                {entries.map((entry) => (
                    <li key={entry.id} className={ROW}>
                        <div className="min-w-0 flex-1 space-y-1">
                            <div className="flex flex-wrap items-center gap-2">
                                <label
                                    htmlFor={`startup-${entry.id}`}
                                    className="font-body-md text-body-md font-medium text-on-surface"
                                >
                                    {entry.name}
                                </label>
                                <Tag>{t(`toolkit.apps.scopes.${entry.scope}`)}</Tag>
                                <ActionTags admin={entry.requires_admin} restart={false} />
                            </div>
                            <DetailsToggle>
                                <p className="font-code-sm break-all">{entry.command}</p>
                            </DetailsToggle>
                        </div>
                        <Switch
                            id={`startup-${entry.id}`}
                            checked={entry.enabled}
                            disabled={toggle.isPending}
                            onCheckedChange={(enabled) => toggle.mutate({ id: entry.id, enabled })}
                        />
                    </li>
                ))}
            </ul>
        </div>
    );
}

const MODES: ServiceStartMode[] = ["automatic", "manual", "disabled"];

export function ServicesList() {
    const { t } = useTranslation();
    const [showAll, setShowAll] = useState(false);
    const key = TOOLKIT_KEYS.services(showAll);
    const { data, error, isLoading } = useQuery({
        queryKey: key,
        queryFn: () => listServices(!showAll),
    });
    const update = useToolkitMutation(
        ({ name, mode }: { name: string; mode: ServiceStartMode }) => setService(name, mode),
        [key],
    );

    return (
        <div className="space-y-3">
            <div className="flex flex-wrap items-center justify-between gap-3">
                <p className="font-body-md text-body-md text-on-surface-variant">
                    {t("toolkit.apps.servicesHint")}
                </p>
                <label className="font-body-md flex items-center gap-2 text-sm text-on-surface">
                    <Switch checked={showAll} onCheckedChange={setShowAll} />
                    {t("toolkit.apps.showAllServices")}
                </label>
            </div>
            <ErrorNote error={error ?? update.error} />
            {isLoading && <p className="text-on-surface-variant">{t("toolkit.common.loading")}</p>}
            <ul className={LIST}>
                {(data ?? []).map((service) => (
                    <li key={service.name} className={ROW}>
                        <span
                            className={`material-symbols-outlined text-[18px] ${service.status === "running" ? "text-secondary" : "text-on-surface-variant"}`}
                        >
                            {service.status === "running" ? "play_circle" : "stop_circle"}
                        </span>
                        <div className="min-w-0 flex-1">
                            <p className="font-body-md text-body-md truncate font-medium text-on-surface">
                                {service.display_name}
                            </p>
                            <p className="font-body-md truncate text-xs text-on-surface-variant">
                                {service.name}
                                {service.hint ? ` · ${service.hint}` : ""}
                            </p>
                        </div>
                        {service.optional ? (
                            <select
                                aria-label={service.display_name}
                                value={service.start_mode}
                                disabled={update.isPending}
                                onChange={(event) => {
                                    const mode = MODES.find(
                                        (entry) => entry === event.target.value,
                                    );
                                    if (mode) update.mutate({ name: service.name, mode });
                                }}
                                className="font-body-md h-9 rounded-md border border-outline-variant bg-surface-container-lowest px-2 text-sm text-on-surface"
                            >
                                {MODES.map((mode) => (
                                    <option key={mode} value={mode}>
                                        {t(`toolkit.apps.modes.${mode}`)}
                                    </option>
                                ))}
                            </select>
                        ) : (
                            <span className="font-body-md text-sm text-on-surface-variant">
                                {t(`toolkit.apps.modes.${service.start_mode}`)}
                            </span>
                        )}
                    </li>
                ))}
            </ul>
        </div>
    );
}
