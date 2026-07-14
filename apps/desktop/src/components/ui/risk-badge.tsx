import type { RiskLevel } from "@/lib/types";

const RISK_LABEL: Record<RiskLevel, string> = {
    safe: "Safe",
    caution: "Caution",
    manual: "Manual",
};

const RISK_CLASSES: Record<RiskLevel, string> = {
    safe: "bg-secondary-container/20 border-secondary/30 text-secondary",
    caution: "bg-tertiary-container/20 border-tertiary/30 text-tertiary",
    manual: "bg-error-container/20 border-error/30 text-error",
};

const RISK_DOT: Record<RiskLevel, string> = {
    safe: "bg-secondary",
    caution: "bg-tertiary",
    manual: "bg-error",
};

export function RiskBadge({ risk }: { risk: RiskLevel }) {
    return (
        <span
            className={`inline-flex items-center gap-1.5 rounded-full border px-2 py-0.5 ${RISK_CLASSES[risk]}`}
        >
            <span className={`h-1.5 w-1.5 rounded-full ${RISK_DOT[risk]}`} />
            <span className="font-label-caps text-label-caps text-[10px]">{RISK_LABEL[risk]}</span>
        </span>
    );
}
