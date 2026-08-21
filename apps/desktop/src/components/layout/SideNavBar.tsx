import { NavLink } from "react-router-dom";
import { useTranslation } from "react-i18next";

import { cn } from "@/lib/utils";

interface NavItem {
    to: string;
    labelKey: string;
    icon: string;
}

const NAV_ITEMS: NavItem[] = [
    { to: "/", labelKey: "nav.dashboard", icon: "dashboard" },
    { to: "/scanner", labelKey: "nav.scanner", icon: "biotech" },
    { to: "/results", labelKey: "nav.results", icon: "analytics" },
    { to: "/history", labelKey: "nav.history", icon: "history" },
    { to: "/reports", labelKey: "nav.reports", icon: "bar_chart" },
    { to: "/workspaces", labelKey: "nav.workspaces", icon: "workspaces" },
    { to: "/system-plus", labelKey: "nav.systemPlus", icon: "cleaning_services" },
    { to: "/custom-cleanup", labelKey: "nav.customCleanup", icon: "tune" },
    { to: "/settings", labelKey: "nav.settings", icon: "settings" },
];

export function SideNavBar() {
    const { t } = useTranslation();

    return (
        <nav className="bg-surface-container-low fixed left-0 top-0 z-50 flex h-full w-[240px] flex-col border-r border-outline-variant px-4 py-margin-desktop">
            <div className="mb-8 flex items-center gap-3">
                <div className="flex h-10 w-10 shrink-0 items-center justify-center rounded-lg border border-primary/20 bg-primary/10">
                    <span
                        className="material-symbols-outlined text-primary"
                        style={{ fontVariationSettings: "'FILL' 1" }}
                    >
                        shield
                    </span>
                </div>
                <div className="min-w-0 flex-1">
                    <h1 className="font-headline-md text-headline-md truncate font-bold tracking-tight text-primary">
                        {t("app.title")}
                    </h1>
                    <p className="font-label-caps text-label-caps truncate uppercase text-on-surface-variant">
                        {t("app.tagline")}
                    </p>
                </div>
            </div>
            <div className="flex-1 space-y-2">
                {NAV_ITEMS.map((item) => (
                    <NavLink
                        key={item.to}
                        to={item.to}
                        end={item.to === "/"}
                        className={({ isActive }) =>
                            cn(
                                "flex items-center gap-3 rounded-md px-3 py-2 font-medium transition-colors duration-150",
                                isActive
                                    ? "border-r-2 border-primary bg-primary/5 font-bold text-primary"
                                    : "text-on-surface-variant hover:bg-surface-variant hover:text-on-surface",
                            )
                        }
                    >
                        <span className="material-symbols-outlined shrink-0">{item.icon}</span>
                        <span className="min-w-0 flex-1 truncate font-body-md text-body-md">
                            {t(item.labelKey)}
                        </span>
                    </NavLink>
                ))}
            </div>
            <div className="mt-auto pt-4">
                <NavLink
                    to="/"
                    className="flex h-10 w-full items-center justify-center gap-2 rounded-md bg-primary px-2 font-body-md text-body-md font-semibold text-on-primary transition-colors duration-150 hover:bg-primary/90 active:scale-[0.98]"
                >
                    <span className="material-symbols-outlined shrink-0 text-[18px]">add</span>
                    <span className="truncate">{t("nav.newScan")}</span>
                </NavLink>
            </div>
        </nav>
    );
}
