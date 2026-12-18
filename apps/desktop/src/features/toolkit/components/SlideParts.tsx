import type { ReactNode } from "react";

/** Briques animées des diapositives de la présentation santé (classes `toolkit-*` de globals.css). */

export function Rise({ index, children }: { index: number; children: ReactNode }) {
    return (
        <div className="toolkit-rise" style={{ animationDelay: `${index * 110}ms` }}>
            {children}
        </div>
    );
}

export function Meter({
    label,
    value,
    percent,
}: {
    label: string;
    value: string;
    percent: number;
}) {
    return (
        <div className="card-level-1 rounded-xl p-5">
            <p className="font-body-md text-sm text-on-surface-variant">{label}</p>
            <p className="font-headline-md text-headline-md mt-1 text-on-surface">{value}</p>
            <div className="mt-3 h-2 overflow-hidden rounded-full bg-surface-variant">
                <div
                    className="toolkit-grow h-full rounded-full bg-primary"
                    style={{ width: `${Math.min(Math.max(percent, 0), 100)}%` }}
                />
            </div>
        </div>
    );
}
