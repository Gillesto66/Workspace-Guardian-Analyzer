import { useQuery } from "@tanstack/react-query";

import { listHistory } from "@/lib/tauriClient";

import { HistoryEntryRow } from "./HistoryEntryRow";

export function HistoryPage() {
    const { data, isLoading, error } = useQuery({
        queryKey: ["history"],
        queryFn: () => listHistory(),
    });

    return (
        <div className="space-y-gutter">
            <div>
                <h2 className="font-headline-lg text-headline-lg text-on-surface">
                    Cleanup History
                </h2>
                <p className="font-body-md text-body-md mt-1 text-on-surface-variant">
                    Every cleanup executed, real or simulated, with before/after reclaimed space.
                </p>
            </div>

            {isLoading && (
                <p className="font-body-md text-body-md text-on-surface-variant">
                    Loading history…
                </p>
            )}
            {error && <p className="text-error">{String(error)}</p>}

            {data && data.length === 0 && (
                <div className="rounded-xl border border-dashed border-outline-variant p-16 text-center">
                    <p className="font-body-md text-body-md text-on-surface-variant">
                        No cleanups recorded yet.
                    </p>
                </div>
            )}

            {data && data.length > 0 && (
                <div className="overflow-hidden rounded-lg border border-outline-variant bg-surface-container-low">
                    <div className="grid grid-cols-12 gap-4 border-b border-outline-variant bg-surface-container px-4 py-3">
                        <div className="font-label-caps text-label-caps col-span-3 uppercase text-on-surface-variant">
                            Date
                        </div>
                        <div className="font-label-caps text-label-caps col-span-3 uppercase text-on-surface-variant">
                            Mode
                        </div>
                        <div className="font-label-caps text-label-caps col-span-3 uppercase text-on-surface-variant">
                            Items
                        </div>
                        <div className="font-label-caps text-label-caps col-span-3 text-right uppercase text-on-surface-variant">
                            Reclaimed
                        </div>
                    </div>
                    <div className="divide-y divide-outline-variant/30">
                        {data.map((entry) => (
                            <HistoryEntryRow key={entry.id} entry={entry} />
                        ))}
                    </div>
                </div>
            )}
        </div>
    );
}
