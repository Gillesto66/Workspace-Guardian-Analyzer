import { useMemo } from "react";
import { Bar, BarChart, CartesianGrid, ResponsiveContainer, Tooltip, XAxis, YAxis } from "recharts";
import { useTranslation } from "react-i18next";

import { formatBytes } from "@/lib/formatters";
import { categoryLabel } from "@/lib/labels";
import type { CleanupCandidate } from "@/lib/types";

interface CategoryBreakdownChartProps {
    candidates: CleanupCandidate[];
}

export function CategoryBreakdownChart({ candidates }: CategoryBreakdownChartProps) {
    const { t } = useTranslation();
    const data = useMemo(() => {
        const totals = new Map<string, number>();
        for (const candidate of candidates) {
            const label = categoryLabel(candidate.category);
            totals.set(label, (totals.get(label) ?? 0) + candidate.size);
        }
        return [...totals.entries()]
            .map(([category, bytes]) => ({ category, bytes }))
            .sort((a, b) => b.bytes - a.bytes);
    }, [candidates]);

    if (data.length === 0) {
        return (
            <p className="font-body-md text-body-md text-on-surface-variant">
                {t("reports.noCandidatesToVisualize")}
            </p>
        );
    }

    return (
        <div className="h-72 w-full">
            <ResponsiveContainer width="100%" height="100%">
                <BarChart data={data} layout="vertical" margin={{ left: 24 }}>
                    <CartesianGrid
                        strokeDasharray="3 3"
                        stroke="var(--outline-variant)"
                        horizontal={false}
                    />
                    <XAxis
                        type="number"
                        tickFormatter={(value: number) => formatBytes(value)}
                        stroke="var(--on-surface-variant)"
                        fontSize={12}
                    />
                    <YAxis
                        type="category"
                        dataKey="category"
                        width={110}
                        stroke="var(--on-surface-variant)"
                        fontSize={12}
                    />
                    <Tooltip
                        formatter={(value) => formatBytes(Number(value))}
                        contentStyle={{
                            background: "var(--surface-container-high)",
                            border: "1px solid var(--outline-variant)",
                            color: "var(--on-surface)",
                        }}
                    />
                    <Bar dataKey="bytes" fill="var(--primary)" radius={[0, 4, 4, 0]} />
                </BarChart>
            </ResponsiveContainer>
        </div>
    );
}
