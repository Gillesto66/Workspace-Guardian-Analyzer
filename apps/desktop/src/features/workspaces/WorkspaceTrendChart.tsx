import { Line, LineChart, ResponsiveContainer, Tooltip, XAxis, YAxis } from "recharts";
import { useTranslation } from "react-i18next";

import { formatBytes, formatDate } from "@/lib/formatters";
import type { TrendPoint } from "@/lib/types";

interface WorkspaceTrendChartProps {
    trend: TrendPoint[];
}

/**
 * Tendance de l'espace détecté/réclamé sur les N dernières exécutions de nettoyage d'une racine
 * (docs/09-roadmap-v2.md Phase 15, docs/adr/0013) — première utilisation d'un graphe de tendance dans le
 * projet, calquée sur les conventions déjà établies par `CategoryBreakdownChart` (theming via variables
 * CSS, `ResponsiveContainer`, état vide explicite).
 */
export function WorkspaceTrendChart({ trend }: WorkspaceTrendChartProps) {
    const { t } = useTranslation();
    if (trend.length === 0) {
        return (
            <p className="font-body-md text-body-md text-on-surface-variant">
                {t("workspaces.noHistoryYet")}
            </p>
        );
    }

    const data = trend.map((point) => ({
        at: point.at,
        detected: point.detected_bytes,
        reclaimed: point.reclaimed_bytes,
    }));

    return (
        <div className="h-40 w-full">
            <ResponsiveContainer width="100%" height="100%">
                <LineChart data={data} margin={{ left: 8, right: 8 }}>
                    <XAxis
                        dataKey="at"
                        tickFormatter={(value: string) => formatDate(value).split(",")[0] ?? value}
                        stroke="var(--on-surface-variant)"
                        fontSize={11}
                    />
                    <YAxis
                        tickFormatter={(value: number) => formatBytes(value)}
                        stroke="var(--on-surface-variant)"
                        fontSize={11}
                        width={70}
                    />
                    <Tooltip
                        labelFormatter={(label) => formatDate(String(label))}
                        formatter={(value, name) => [
                            formatBytes(Number(value)),
                            name === "detected"
                                ? t("workspaces.detected")
                                : t("workspaces.reclaimed"),
                        ]}
                        contentStyle={{
                            background: "var(--surface-container-high)",
                            border: "1px solid var(--outline-variant)",
                            color: "var(--on-surface)",
                        }}
                    />
                    <Line
                        type="monotone"
                        dataKey="detected"
                        stroke="var(--outline)"
                        strokeWidth={2}
                        dot={false}
                    />
                    <Line
                        type="monotone"
                        dataKey="reclaimed"
                        stroke="var(--primary)"
                        strokeWidth={2}
                        dot={false}
                    />
                </LineChart>
            </ResponsiveContainer>
        </div>
    );
}
