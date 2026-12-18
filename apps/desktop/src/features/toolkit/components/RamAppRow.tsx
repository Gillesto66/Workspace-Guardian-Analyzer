import { useTranslation } from "react-i18next";

import { Button } from "@/components/ui/button";
import { DetailsToggle, Tag } from "@/features/toolkit/components/ToolkitParts";
import { formatBytes } from "@/lib/formatters";
import type { AutoPermission, RamActionKind, RunningApp } from "@/lib/toolkitTypes";

const PERMISSIONS: AutoPermission[] = ["ask", "always", "never"];

/** Une application en cours : sa part de RAM, son état, et les trois moyens d'en récupérer. */
export function RamAppRow({
    app,
    totalBytes,
    busy,
    onAction,
    onWake,
    onPermission,
}: {
    app: RunningApp;
    totalBytes: number;
    busy: boolean;
    onAction: (kind: RamActionKind) => void;
    onWake: () => void;
    onPermission: (value: AutoPermission) => void;
}) {
    const { t } = useTranslation();
    const share = Math.min(100, (app.memory_bytes / Math.max(totalBytes, 1)) * 100);

    return (
        <li
            className="flex flex-wrap items-start gap-x-4 gap-y-3 px-5 py-4"
            data-testid={`ram-app-${app.id}`}
        >
            <div className="min-w-[200px] flex-1 space-y-2">
                <div className="flex flex-wrap items-center gap-2">
                    <span className="font-body-md text-body-md font-medium text-on-surface">
                        {app.name}
                    </span>
                    <Tag>{t(`toolkit.ram.window.${app.window}`)}</Tag>
                    {app.state !== "awake" && (
                        <Tag tone={app.state === "frozen" ? "warning" : "primary"}>
                            {t(`toolkit.ram.state.${app.state}`)}
                        </Tag>
                    )}
                </div>
                <div className="h-1 max-w-md rounded-full bg-surface-variant" aria-hidden="true">
                    <div
                        className="h-1 rounded-full bg-primary transition-[width] duration-300 motion-reduce:transition-none"
                        style={{ width: `${share}%` }}
                    />
                </div>
                <DetailsToggle>
                    <p>{t("toolkit.ram.processes", { count: app.processes.length })}</p>
                    {app.executable && <p className="font-code-sm break-all">{app.executable}</p>}
                    <label className="flex flex-wrap items-center gap-2 pt-1">
                        {t("toolkit.ram.permissionLabel")}
                        <select
                            aria-label={`${t("toolkit.ram.permissionLabel")} ${app.name}`}
                            value={app.permission}
                            onChange={(event) => {
                                const value = PERMISSIONS.find(
                                    (entry) => entry === event.target.value,
                                );
                                if (value) onPermission(value);
                            }}
                            className="font-body-md h-9 rounded-md border border-outline-variant bg-surface-container-lowest px-2 text-sm text-on-surface"
                        >
                            {PERMISSIONS.map((value) => (
                                <option key={value} value={value}>
                                    {t(`toolkit.ram.permission.${value}`)}
                                </option>
                            ))}
                        </select>
                    </label>
                </DetailsToggle>
            </div>
            <span className="font-code-sm w-24 shrink-0 whitespace-nowrap pt-1 text-right text-on-surface">
                {formatBytes(app.memory_bytes)}
            </span>
            <div className="flex shrink-0 flex-wrap gap-2">
                {app.state === "awake" ? (
                    <Button
                        variant="secondary"
                        size="compact"
                        disabled={busy}
                        onClick={() => onAction("sleep")}
                    >
                        {t("toolkit.ram.actions.sleep")}
                    </Button>
                ) : (
                    <Button size="compact" disabled={busy} onClick={onWake}>
                        {t("toolkit.ram.actions.wake")}
                    </Button>
                )}
                {app.state !== "frozen" && (
                    <Button
                        variant="ghost"
                        size="compact"
                        disabled={busy}
                        onClick={() => onAction("freeze")}
                    >
                        {t("toolkit.ram.actions.freeze")}
                    </Button>
                )}
                <Button
                    variant="ghost"
                    size="compact"
                    disabled={busy}
                    className="text-error hover:text-error"
                    onClick={() => onAction("close")}
                >
                    {t("toolkit.ram.actions.close")}
                </Button>
            </div>
        </li>
    );
}
