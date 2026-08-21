import { useState } from "react";
import { useNavigate } from "react-router-dom";
import { useTranslation } from "react-i18next";

import { Button } from "@/components/ui/button";
import { CategoryBreakdownChart } from "@/features/reports/components/CategoryBreakdownChart";
import { saveFileDialog } from "@/lib/dialogClient";
import { formatBytes } from "@/lib/formatters";
import { generateReport, writeTextFile, type ReportFormat } from "@/lib/tauriClient";
import { useScanStore } from "@/stores/scanStore";

const FORMAT_EXTENSIONS: Record<ReportFormat, string> = {
    json: "json",
    csv: "csv",
    html: "html",
};

export function ReportsPage() {
    const { t } = useTranslation();
    const navigate = useNavigate();
    const outcome = useScanStore((state) => state.outcome);
    const [format, setFormat] = useState<ReportFormat>("json");
    const [preview, setPreview] = useState<string | null>(null);
    const [isBusy, setBusy] = useState(false);
    const [error, setError] = useState<string | null>(null);

    if (!outcome) {
        return (
            <div className="flex flex-col items-center justify-center rounded-xl border border-dashed border-outline-variant p-16 text-center">
                <h2 className="font-headline-md text-headline-md text-on-surface">
                    {t("reports.noReportTitle")}
                </h2>
                <p className="font-body-md text-body-md mt-2 text-on-surface-variant">
                    {t("reports.noReportSubtitle")}
                </p>
                <Button className="mt-6" onClick={() => navigate("/")}>
                    {t("results.startAScan")}
                </Button>
            </div>
        );
    }

    async function handlePreview() {
        setBusy(true);
        setError(null);
        try {
            const content = await generateReport({
                format,
                session: outcome!.session,
                candidates: outcome!.top_candidates,
            });
            setPreview(content);
        } catch (cause) {
            setError(String(cause));
        } finally {
            setBusy(false);
        }
    }

    async function handleExport() {
        setBusy(true);
        setError(null);
        try {
            const content = await generateReport({
                format,
                session: outcome!.session,
                candidates: outcome!.top_candidates,
            });
            const path = await saveFileDialog(
                `workspace-guardian-report.${FORMAT_EXTENSIONS[format]}`,
            );
            if (path) {
                await writeTextFile(path, content);
            }
        } catch (cause) {
            setError(String(cause));
        } finally {
            setBusy(false);
        }
    }

    return (
        <div className="space-y-gutter">
            <div>
                <h2 className="font-headline-lg text-headline-lg text-on-surface">
                    {t("reports.title")}
                </h2>
                <p className="font-body-md text-body-md mt-1 text-on-surface-variant">
                    {t("reports.subtitle")}
                </p>
            </div>

            <div className="rounded-lg border border-outline-variant bg-surface-container-low p-6">
                <h3 className="font-label-caps text-label-caps mb-4 uppercase tracking-wider text-on-surface-variant">
                    {t("reports.categoryBreakdown", {
                        total: formatBytes(outcome.session.stats.reclaimable_bytes),
                    })}
                </h3>
                <CategoryBreakdownChart candidates={outcome.top_candidates} />
            </div>

            <div className="rounded-lg border border-outline-variant bg-surface-container-low p-6">
                <h3 className="font-label-caps text-label-caps mb-4 uppercase tracking-wider text-on-surface-variant">
                    {t("reports.export")}
                </h3>
                <div className="mb-4 flex gap-3">
                    {(["json", "csv", "html"] as ReportFormat[]).map((option) => (
                        <button
                            key={option}
                            type="button"
                            onClick={() => setFormat(option)}
                            className={`font-body-md text-body-md rounded border px-4 py-2 uppercase transition-colors ${
                                format === option
                                    ? "border-primary bg-primary/10 font-bold text-primary"
                                    : "border-outline-variant text-on-surface-variant hover:border-primary/40"
                            }`}
                        >
                            {option}
                        </button>
                    ))}
                </div>
                {error && <p className="mb-4 text-error">{error}</p>}
                <div className="flex gap-3">
                    <Button
                        variant="secondary"
                        disabled={isBusy}
                        onClick={() => void handlePreview()}
                    >
                        {t("reports.preview")}
                    </Button>
                    <Button disabled={isBusy} onClick={() => void handleExport()}>
                        <span className="material-symbols-outlined text-sm">download</span>
                        {t("reports.exportToFile")}
                    </Button>
                </div>
                {preview && (
                    <pre className="font-code-sm text-code-sm mt-4 max-h-72 overflow-auto rounded border border-outline-variant bg-background p-4 text-on-surface-variant">
                        {preview}
                    </pre>
                )}
            </div>
        </div>
    );
}
