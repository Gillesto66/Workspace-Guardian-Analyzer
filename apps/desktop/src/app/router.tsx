import { lazy, Suspense, type ReactNode } from "react";
import { createHashRouter } from "react-router-dom";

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

function withShell(page: ReactNode) {
    return (
        <AppShell>
            <Suspense fallback={<PageLoadingFallback />}>{page}</Suspense>
        </AppShell>
    );
}

function PageLoadingFallback() {
    return <p className="font-body-md text-body-md text-on-surface-variant">Loading…</p>;
}

export const router = createHashRouter([
    { path: "/", element: withShell(<ScanPage />) },
    { path: "/scanner", element: withShell(<ScannerPage />) },
    { path: "/results", element: withShell(<ResultsPage />) },
    { path: "/history", element: withShell(<HistoryPage />) },
    { path: "/reports", element: withShell(<ReportsPage />) },
    { path: "/workspaces", element: withShell(<WorkspacesPage />) },
    { path: "/settings", element: withShell(<SettingsPage />) },
]);
