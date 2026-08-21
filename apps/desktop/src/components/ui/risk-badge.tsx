import { riskLabel } from "@/lib/labels";
import type { RiskLevel } from "@/lib/types";

const RISK_CLASSES: Record<RiskLevel, string> = {
    safe: "bg-secondary-container/20 border-secondary/30 text-secondary",
    "review-recommended": "bg-tertiary-container/20 border-tertiary/30 text-tertiary",
    advanced: "bg-primary-container/20 border-primary/30 text-primary",
    "high-risk": "bg-error-container/20 border-error/30 text-error",
};

const RISK_DOT: Record<RiskLevel, string> = {
    safe: "bg-secondary",
    "review-recommended": "bg-tertiary",
    advanced: "bg-primary",
    "high-risk": "bg-error",
};

export function RiskBadge({ risk }: { risk: RiskLevel }) {
    return (
        <span
            className={`inline-flex items-center gap-1.5 rounded-full border px-2 py-0.5 ${RISK_CLASSES[risk]}`}
        >
            <span className={`h-1.5 w-1.5 rounded-full ${RISK_DOT[risk]}`} />
            <span className="font-label-caps text-label-caps text-[10px]">{riskLabel(risk)}</span>
        </span>
    );
}
