import { useEffect, useState } from "react";

import { cn } from "@/lib/utils";

const RADIUS = 52;
const CIRCUMFERENCE = 2 * Math.PI * RADIUS;

function toneFor(score: number): string {
    if (score >= 75) return "stroke-secondary";
    if (score >= 55) return "stroke-tertiary";
    return "stroke-error";
}

/**
 * Anneau de score sur 100. Le tracé part de zéro et se remplit une fois monté (transition CSS discrète,
 * neutralisée par `motion-reduce`).
 */
export function ScoreRing({
    score,
    size = 120,
    label,
}: {
    score: number | null;
    size?: number;
    label: string;
}) {
    const [drawn, setDrawn] = useState(0);
    useEffect(() => {
        const frame = requestAnimationFrame(() => setDrawn(score ?? 0));
        return () => cancelAnimationFrame(frame);
    }, [score]);

    return (
        <svg
            width={size}
            height={size}
            viewBox="0 0 120 120"
            role="img"
            aria-label={label}
            className="shrink-0"
        >
            <circle
                cx="60"
                cy="60"
                r={RADIUS}
                fill="none"
                strokeWidth="10"
                className="stroke-surface-variant"
            />
            {score !== null && (
                <circle
                    cx="60"
                    cy="60"
                    r={RADIUS}
                    fill="none"
                    strokeWidth="10"
                    strokeLinecap="round"
                    transform="rotate(-90 60 60)"
                    strokeDasharray={CIRCUMFERENCE}
                    strokeDashoffset={CIRCUMFERENCE * (1 - drawn / 100)}
                    className={cn(
                        toneFor(score),
                        "transition-[stroke-dashoffset] duration-1000 ease-out motion-reduce:transition-none",
                    )}
                />
            )}
            <text
                x="60"
                y="60"
                textAnchor="middle"
                dominantBaseline="central"
                className="fill-on-surface font-display-lg text-[34px] font-bold"
            >
                {score ?? "–"}
            </text>
        </svg>
    );
}
