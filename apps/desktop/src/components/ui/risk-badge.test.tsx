import { render, screen } from "@testing-library/react";
import { describe, expect, it } from "vitest";

import { RiskBadge } from "@/components/ui/risk-badge";

describe("RiskBadge", () => {
    it("renders the label matching the risk level", () => {
        render(<RiskBadge risk="review-recommended" />);
        expect(screen.getByText("Review Recommended")).toBeInTheDocument();
    });

    it("renders each risk level with a distinct label", () => {
        const { rerender } = render(<RiskBadge risk="safe" />);
        expect(screen.getByText("Safe")).toBeInTheDocument();

        rerender(<RiskBadge risk="advanced" />);
        expect(screen.getByText("Advanced")).toBeInTheDocument();

        rerender(<RiskBadge risk="high-risk" />);
        expect(screen.getByText("High Risk")).toBeInTheDocument();
    });
});
