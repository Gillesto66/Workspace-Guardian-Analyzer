import { useTranslation } from "react-i18next";

import type { ScanEvent } from "@/lib/types";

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
    const { t } = useTranslation();

    function describeEvent(event: ScanEvent): {
        text: string;
        tone: "neutral" | "ok" | "warn" | "error";
    } {
        if ("Started" in event) {
            return {
                text: t("scanLog.started", { roots: event.Started.roots.join(", ") }),
                tone: "neutral",
            };
        }
        if ("DirectoryEntered" in event) {
            return {
                text: t("scanLog.entering", { path: event.DirectoryEntered.path }),
                tone: "neutral",
            };
        }
        if ("EcosystemDetected" in event) {
            return {
                text: t("scanLog.ecosystemDetected", {
                    ecosystemId: event.EcosystemDetected.ecosystem_id,
                    triggerFile: event.EcosystemDetected.trigger_file,
                }),
                tone: "ok",
            };
        }
        if ("CandidateFound" in event) {
            return {
                text: t("scanLog.candidateFound", { path: event.CandidateFound.path }),
                tone: "ok",
            };
        }
        if ("Warning" in event) {
            const warning = event.Warning;
            if ("PermissionDenied" in warning) {
                return {
                    text: t("scanLog.permissionDenied", { path: warning.PermissionDenied.path }),
                    tone: "warn",
                };
            }
            if ("SymlinkCycleDetected" in warning) {
                return {
                    text: t("scanLog.symlinkCycle", { path: warning.SymlinkCycleDetected.path }),
                    tone: "warn",
                };
            }
            if ("NetworkFilesystemDetected" in warning) {
                return {
                    text: t("scanLog.networkFilesystem", {
                        path: warning.NetworkFilesystemDetected.path,
                    }),
                    tone: "warn",
                };
            }
            if ("LockedFile" in warning) {
                return {
                    text: t("scanLog.lockedFile", { path: warning.LockedFile.path }),
                    tone: "warn",
                };
            }
            return {
                text: t("scanLog.ioWarning", {
                    path: warning.IoError.path,
                    message: warning.IoError.message,
                }),
                tone: "warn",
            };
        }
        if ("Failed" in event) {
            return { text: t("scanLog.scanFailed", { error: event.Failed.error }), tone: "error" };
        }
        if ("Cancelled" in event) {
            return { text: t("scanLog.scanCancelled"), tone: "warn" };
        }
        return { text: "", tone: "neutral" };
    }

    const visible = events
        .map((event) => describeEvent(event))
        .filter((entry) => entry.text.length > 0)
        .slice(-100);

    return (
        <div className="flex h-full flex-col gap-1.5 overflow-y-auto p-4">
            {visible.length === 0 ? (
                <p className="font-code-sm text-code-sm text-on-surface-variant">
                    {t("scanLog.waitingForActivity")}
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
