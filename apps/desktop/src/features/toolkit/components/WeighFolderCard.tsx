import { useMutation } from "@tanstack/react-query";
import { useTranslation } from "react-i18next";

import { Button } from "@/components/ui/button";
import { Card, ErrorNote } from "@/features/toolkit/components/ToolkitParts";
import { openDirectoryDialog } from "@/lib/dialogClient";
import { formatBytes } from "@/lib/formatters";
import { measureDirectory } from "@/lib/toolkitClient";

/** "Peser un dossier" (équivalent de `wg size`) : poids total et sous-dossiers les plus lourds. */
export function WeighFolderCard() {
    const { t } = useTranslation();
    const weigh = useMutation({
        mutationFn: async () => {
            const path = await openDirectoryDialog();
            return path ? measureDirectory(path, 12) : null;
        },
    });
    const report = weigh.data;

    return (
        <Card>
            <div className="flex flex-wrap items-center justify-between gap-4">
                <div>
                    <h3 className="font-headline-md text-headline-md text-on-surface">
                        {t("toolkit.space.weigh")}
                    </h3>
                    <p className="font-body-md text-sm text-on-surface-variant">
                        {t("toolkit.space.weighIntro")}
                    </p>
                </div>
                <Button
                    variant="secondary"
                    onClick={() => weigh.mutate()}
                    disabled={weigh.isPending}
                >
                    <span className="material-symbols-outlined text-[18px]">folder_open</span>
                    {weigh.isPending ? t("toolkit.common.running") : t("toolkit.space.weigh")}
                </Button>
            </div>
            <ErrorNote error={weigh.error} />
            {report && (
                <div className="mt-4 space-y-2">
                    <p className="font-code-sm break-all text-on-surface">{report.root}</p>
                    <p className="font-body-md text-sm text-on-surface-variant">
                        {t("toolkit.space.weighResult", {
                            size: formatBytes(report.total_bytes),
                            files: report.file_count,
                            ms: report.elapsed_ms,
                        })}
                    </p>
                    <ul className="space-y-1.5">
                        {report.children.map((child) => {
                            const share = report.total_bytes
                                ? (child.size_bytes / report.total_bytes) * 100
                                : 0;
                            return (
                                <li
                                    key={child.path}
                                    className="grid grid-cols-[1fr_auto] items-center gap-3 text-sm"
                                >
                                    <div className="min-w-0">
                                        <p className="flex items-center gap-1 truncate text-on-surface">
                                            <span className="material-symbols-outlined text-[16px] text-on-surface-variant">
                                                {child.is_dir ? "folder" : "draft"}
                                            </span>
                                            {child.name}
                                        </p>
                                        <div className="mt-1 h-1.5 overflow-hidden rounded-full bg-surface-variant">
                                            <div
                                                className="h-full rounded-full bg-primary"
                                                style={{ width: `${share}%` }}
                                            />
                                        </div>
                                    </div>
                                    <span className="font-code-sm text-on-surface-variant">
                                        {formatBytes(child.size_bytes)}
                                    </span>
                                </li>
                            );
                        })}
                    </ul>
                </div>
            )}
        </Card>
    );
}
