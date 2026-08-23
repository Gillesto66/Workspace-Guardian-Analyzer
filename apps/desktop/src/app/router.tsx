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
]);
