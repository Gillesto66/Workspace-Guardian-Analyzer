import { useRef } from "react";
import {
    createColumnHelper,
    flexRender,
    getCoreRowModel,
    useReactTable,
} from "@tanstack/react-table";
import { useVirtualizer } from "@tanstack/react-virtual";
import { useTranslation } from "react-i18next";

import { Checkbox } from "@/components/ui/checkbox";
import { RiskBadge } from "@/components/ui/risk-badge";
import { formatBytes } from "@/lib/formatters";
import { categoryLabel, originLabel } from "@/lib/labels";
import type { CleanupCandidate } from "@/lib/types";
import { useSelectionStore } from "@/stores/selectionStore";
import { useFavoritesStore } from "@/stores/favoritesStore";
import { useExclusionsStore } from "@/stores/exclusionsStore";

const columnHelper = createColumnHelper<CleanupCandidate>();
const ROW_HEIGHT = 44;

interface ResultsTreeProps {
    candidates: CleanupCandidate[];
}

export function ResultsTree({ candidates }: ResultsTreeProps) {
    const { t } = useTranslation();
    const parentRef = useRef<HTMLDivElement>(null);
    const { selectedIds, toggle } = useSelectionStore();
    const favorites = useFavoritesStore((state) => state.favorites);
    const toggleFavorite = useFavoritesStore((state) => state.toggle);
    const exclusions = useExclusionsStore((state) => state.exclusions);
    const toggleExclusion = useExclusionsStore((state) => state.toggle);

    const columns = [
        columnHelper.display({
            id: "select",
            header: () => null,
            cell: ({ row }) => (
                <Checkbox
                    checked={selectedIds.has(row.original.id)}
                    onCheckedChange={() => toggle(row.original.id)}
                    aria-label={t("results.selectRow", { path: row.original.path })}
                />
            ),
        }),
        columnHelper.accessor("path", {
            header: t("results.columnPath"),
            cell: (info) => (
                <div className="flex min-w-0 items-center gap-2">
                    <span className="material-symbols-outlined text-outline">
                        {info.row.original.kind === "directory" ? "folder" : "description"}
                    </span>
                    <span
                        className="font-code-sm text-code-sm truncate text-on-surface-variant"
                        title={info.getValue()}
                    >
                        {info.getValue()}
                    </span>
                </div>
            ),
        }),
        columnHelper.accessor("size", {
            header: t("results.columnSize"),
            cell: (info) => (
                <span className="font-code-sm text-code-sm text-on-surface-variant">
                    {formatBytes(info.getValue())}
                </span>
            ),
        }),
        columnHelper.accessor("risk", {
            header: t("results.columnRisk"),
            cell: (info) => <RiskBadge risk={info.getValue()} />,
        }),
        columnHelper.accessor("category", {
            header: t("results.columnCategory"),
            cell: (info) => (
                <span className="font-body-md text-body-md text-on-surface-variant">
                    {categoryLabel(info.getValue())}
                </span>
            ),
        }),
        columnHelper.accessor("origin", {
            header: t("results.columnOrigin"),
            cell: (info) => (
                <span className="font-code-sm text-code-sm text-on-surface-variant">
                    {originLabel(info.getValue())}
                </span>
            ),
        }),
        columnHelper.display({
            id: "actions",
            header: "",
            cell: ({ row }) => {
                const path = row.original.path;
                const isFavorite = favorites.has(path);
                const isExcluded = exclusions.has(path);
                return (
                    <div className="flex items-center justify-end gap-2">
                        <button
                            type="button"
                            onClick={() => void toggleFavorite(path)}
                            aria-label={t("results.toggleFavorite")}
                            className={
                                isFavorite ? "text-tertiary" : "text-outline hover:text-tertiary"
                            }
                        >
                            <span className="material-symbols-outlined text-[18px]">
                                {isFavorite ? "star" : "star_outline"}
                            </span>
                        </button>
                        <button
                            type="button"
                            onClick={() => void toggleExclusion(path)}
                            aria-label={t("results.toggleExclusion")}
                            className={isExcluded ? "text-error" : "text-outline hover:text-error"}
                        >
                            <span className="material-symbols-outlined text-[18px]">
                                {isExcluded ? "block" : "remove_circle_outline"}
                            </span>
                        </button>
                    </div>
                );
            },
        }),
    ];

    const table = useReactTable({
        data: candidates,
        columns,
        getCoreRowModel: getCoreRowModel(),
        getRowId: (row) => row.id,
    });

    const rows = table.getRowModel().rows;
    const virtualizer = useVirtualizer({
        count: rows.length,
        getScrollElement: () => parentRef.current,
        estimateSize: () => ROW_HEIGHT,
        overscan: 12,
    });

    return (
        <div className="flex flex-1 flex-col overflow-hidden rounded-lg border border-outline-variant bg-surface-container-low">
            <div className="grid grid-cols-[48px_1fr_120px_120px_140px_1fr_90px] items-center border-b border-outline-variant bg-surface-container px-4 py-3">
                {table.getFlatHeaders().map((header) => (
                    <div
                        key={header.id}
                        className="font-label-caps text-label-caps uppercase tracking-wider text-on-surface-variant"
                    >
                        {flexRender(header.column.columnDef.header, header.getContext())}
                    </div>
                ))}
            </div>
            <div ref={parentRef} className="flex-1 overflow-y-auto">
                <div style={{ height: virtualizer.getTotalSize(), position: "relative" }}>
                    {virtualizer.getVirtualItems().map((virtualRow) => {
                        const row = rows[virtualRow.index];
                        return (
                            <div
                                key={row.id}
                                className="absolute left-0 top-0 grid w-full grid-cols-[48px_1fr_120px_120px_140px_1fr_90px] items-center border-t border-outline-variant/30 px-4 transition-colors hover:bg-surface-variant/30"
                                style={{
                                    height: ROW_HEIGHT,
                                    transform: `translateY(${virtualRow.start}px)`,
                                }}
                            >
                                {row.getVisibleCells().map((cell) => (
                                    <div key={cell.id} className="min-w-0 pr-2">
                                        {flexRender(cell.column.columnDef.cell, cell.getContext())}
                                    </div>
                                ))}
                            </div>
                        );
                    })}
                </div>
            </div>
        </div>
    );
}
