import { lazy, Suspense, type ReactNode } from "react";
import { createHashRouter } from "react-router-dom";
import { useTranslation } from "react-i18next";

import { AppShell } from "@/components/layout/AppShell";
import { ScanPage } from "@/features/scan/ScanPage";
import { ScannerPage } from "@/features/scan/ScannerPage";

const ResultsPage = lazy(() =>
    import("@/features/results/ResultsPage").then((m) => ({ default: m.ResultsPage })),
);
const HistoryPage = lazy(() =>
    import("@/features/history/HistoryPage").then((m) => ({ default: m.HistoryPage })),
);
const ReportsPage = lazy(() =>
    import("@/features/reports/ReportsPage").then((m) => ({ default: m.ReportsPage })),
);
const SettingsPage = lazy(() =>
    import("@/features/settings/SettingsPage").then((m) => ({ default: m.SettingsPage })),
);
const WorkspacesPage = lazy(() =>
    import("@/features/workspaces/WorkspacesPage").then((m) => ({ default: m.WorkspacesPage })),
);
const SystemPlusPage = lazy(() =>
    import("@/features/systemPlus/SystemPlusPage").then((m) => ({ default: m.SystemPlusPage })),
);
const CustomCleanupPage = lazy(() =>
    import("@/features/customCleanup/CustomCleanupPage").then((m) => ({
        default: m.CustomCleanupPage,
    })),
);

const ToolkitPage = lazy(() =>
    import("@/features/toolkit/ToolkitPage").then((m) => ({ default: m.ToolkitPage })),
);
const HealthPage = lazy(() =>
    import("@/features/toolkit/HealthPage").then((m) => ({ default: m.HealthPage })),
);
const FreeSpacePage = lazy(() =>
    import("@/features/toolkit/FreeSpacePage").then((m) => ({ default: m.FreeSpacePage })),
);
const RamPage = lazy(() =>
    import("@/features/toolkit/RamPage").then((m) => ({ default: m.RamPage })),
);
const PackPage = lazy(() =>
    import("@/features/toolkit/PackPage").then((m) => ({ default: m.PackPage })),
);
const AppsPage = lazy(() =>
    import("@/features/toolkit/AppsPage").then((m) => ({ default: m.AppsPage })),
);

function withShell(page: ReactNode) {
    return (
        <AppShell>
            <Suspense fallback={<PageLoadingFallback />}>{page}</Suspense>
        </AppShell>
    );
}

function PageLoadingFallback() {
    const { t } = useTranslation();
    return (
        <p className="font-body-md text-body-md text-on-surface-variant">{t("common.loading")}</p>
    );
}

export const router = createHashRouter([
    { path: "/", element: withShell(<ScanPage />) },
    { path: "/scanner", element: withShell(<ScannerPage />) },
    { path: "/results", element: withShell(<ResultsPage />) },
    { path: "/history", element: withShell(<HistoryPage />) },
    { path: "/reports", element: withShell(<ReportsPage />) },
    { path: "/workspaces", element: withShell(<WorkspacesPage />) },
    { path: "/system-plus", element: withShell(<SystemPlusPage />) },
    { path: "/custom-cleanup", element: withShell(<CustomCleanupPage />) },
    { path: "/settings", element: withShell(<SettingsPage />) },
    { path: "/toolkit", element: withShell(<ToolkitPage />) },
    { path: "/toolkit/health", element: withShell(<HealthPage />) },
    { path: "/toolkit/free-space", element: withShell(<FreeSpacePage />) },
    { path: "/toolkit/ram", element: withShell(<RamPage />) },
    { path: "/toolkit/pack/:pack", element: withShell(<PackPage />) },
    { path: "/toolkit/apps", element: withShell(<AppsPage />) },
]);
