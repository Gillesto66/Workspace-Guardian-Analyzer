import { useTranslation } from "react-i18next";

import type { CleanupCategory, RiskLevel } from "@/lib/types";
import { categoryLabel, riskLabel } from "@/lib/labels";
import { useFiltersStore } from "@/stores/filtersStore";

const RISK_OPTIONS: Array<RiskLevel | "all"> = [
    "all",
    "safe",
    "review-recommended",
    "advanced",
    "high-risk",
];
const CATEGORY_OPTIONS: Array<CleanupCategory | "all"> = [
    "all",
    "dependencies",
    "build-cache",
    "virtual-env",
    "logs",
    "archive",
    "video-media",
    "database-file",
    "sql-dump",
    "iso-image",
    "large-binary",
    "duplicate-file",
    "app-residue",
    "other",
];

export function FiltersBar() {
    const { t } = useTranslation();
    const { search, risk, category, setSearch, setRisk, setCategory } = useFiltersStore();

    return (
        <div className="flex flex-wrap items-center gap-3">
            <div className="relative">
                <span className="material-symbols-outlined absolute left-3 top-1/2 -translate-y-1/2 text-[18px] text-on-surface-variant">
                    search
                </span>
                <input
                    value={search}
                    onChange={(event) => setSearch(event.target.value)}
                    placeholder={t("results.searchPlaceholder")}
                    className="font-body-md text-body-md w-64 rounded-full border border-outline-variant bg-surface-container-low py-1.5 pl-10 pr-4 text-on-surface placeholder:text-outline focus:border-primary focus:outline-none focus:ring-1 focus:ring-primary"
                />
            </div>
            <select
                value={risk}
                onChange={(event) => setRisk(event.target.value as RiskLevel | "all")}
                className="font-body-md text-body-md rounded-md border border-outline-variant bg-surface-container-low px-3 py-1.5 text-on-surface"
            >
                {RISK_OPTIONS.map((option) => (
                    <option key={option} value={option}>
                        {option === "all" ? t("results.allRiskLevels") : riskLabel(option)}
                    </option>
                ))}
            </select>
            <select
                value={category}
                onChange={(event) => setCategory(event.target.value as CleanupCategory | "all")}
                className="font-body-md text-body-md rounded-md border border-outline-variant bg-surface-container-low px-3 py-1.5 text-on-surface"
            >
                {CATEGORY_OPTIONS.map((option) => (
                    <option key={option} value={option}>
                        {option === "all" ? t("results.allCategories") : categoryLabel(option)}
                    </option>
                ))}
            </select>
        </div>
    );
}
