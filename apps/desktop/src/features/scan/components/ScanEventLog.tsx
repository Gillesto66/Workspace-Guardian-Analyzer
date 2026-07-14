import type { ScanEvent } from "@/lib/types";

function describeEvent(event: ScanEvent): {
    text: string;
    tone: "neutral" | "ok" | "warn" | "error";
} {
    if ("Started" in event) {
        return { text: `Started scanning ${event.Started.roots.join(", ")}`, tone: "neutral" };
    }
    if ("DirectoryEntered" in event) {
        return { text: `Entering: ${event.DirectoryEntered.path}`, tone: "neutral" };
    }
    if ("EcosystemDetected" in event) {
        return {
            text: `Ecosystem detected: ${event.EcosystemDetected.ecosystem_id} (${event.EcosystemDetected.trigger_file})`,
            tone: "ok",
        };
    }
    if ("CandidateFound" in event) {
        return { text: `Candidate found: ${event.CandidateFound.path}`, tone: "ok" };
    }
    if ("Warning" in event) {
        const warning = event.Warning;
        if ("PermissionDenied" in warning) {
            return { text: `Permission denied: ${warning.PermissionDenied.path}`, tone: "warn" };
        }
        if ("SymlinkCycleDetected" in warning) {
            return { text: `Symlink cycle: ${warning.SymlinkCycleDetected.path}`, tone: "warn" };
        }
        if ("NetworkFilesystemDetected" in warning) {
            return {
                text: `Network filesystem: ${warning.NetworkFilesystemDetected.path}`,
                tone: "warn",
            };
        }
        if ("LockedFile" in warning) {
            return { text: `Locked file: ${warning.LockedFile.path}`, tone: "warn" };
        }
        return {
            text: `I/O warning: ${warning.IoError.path} (${warning.IoError.message})`,
            tone: "warn",
        };
    }
    if ("Failed" in event) {
        return { text: `Scan failed: ${event.Failed.error}`, tone: "error" };
    }
    if ("Cancelled" in event) {
        return { text: "Scan cancelled", tone: "warn" };
    }
    return { text: "", tone: "neutral" };
}

const TONE_CLASS: Record<string, string> = {
    neutral: "text-on-surface-variant",
    ok: "text-secondary",
    warn: "text-tertiary",
    error: "text-error",
};

interface ScanEventLogProps {
    events: ScanEvent[];
}

export function ScanEventLog({ events }: ScanEventLogProps) {
    const visible = events
        .map((event) => describeEvent(event))
        .filter((entry) => entry.text.length > 0)
        .slice(-100);

    return (
        <div className="flex h-full flex-col gap-1.5 overflow-y-auto p-4">
            {visible.length === 0 ? (
                <p className="font-code-sm text-code-sm text-on-surface-variant">
                    Waiting for activity…
                </p>
            ) : (
                visible.map((entry, index) => (
                    <div
                        key={index}
                        className={`font-code-sm text-code-sm ${TONE_CLASS[entry.tone]}`}
                    >
                        {entry.text}
                    </div>
                ))
            )}
        </div>
    );
}
