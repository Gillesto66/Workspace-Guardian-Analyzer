import { render, screen } from "@testing-library/react";
import { describe, expect, it } from "vitest";

import { RiskBadge } from "@/components/ui/risk-badge";

describe("RiskBadge", () => {
    it("renders the label matching the risk level", () => {
        render(<RiskBadge risk="caution" />);
        expect(screen.getByText("Caution")).toBeInTheDocument();
    });

    it("renders each risk level with a distinct label", () => {
        const { rerender } = render(<RiskBadge risk="safe" />);
        expect(screen.getByText("Safe")).toBeInTheDocument();

        rerender(<RiskBadge risk="manual" />);
        expect(screen.getByText("Manual")).toBeInTheDocument();
    });
});
