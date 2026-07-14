import { useMemo } from "react";

import type { CleanupCandidate } from "@/lib/types";
import { useFiltersStore } from "@/stores/filtersStore";

export function useFilteredCandidates(candidates: CleanupCandidate[]): CleanupCandidate[] {
    const { search, risk, category } = useFiltersStore();

    return useMemo(() => {
        const query = search.trim().toLowerCase();
        return candidates.filter((candidate) => {
            if (risk !== "all" && candidate.risk !== risk) return false;
            if (category !== "all" && candidate.category !== category) return false;
            if (query.length > 0 && !candidate.path.toLowerCase().includes(query)) return false;
            return true;
        });
    }, [candidates, search, risk, category]);
}
