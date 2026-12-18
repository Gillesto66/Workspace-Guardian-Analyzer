import { useCallback, useEffect, useState, type ReactNode } from "react";
import { Link } from "react-router-dom";
import { useTranslation } from "react-i18next";

import { Button } from "@/components/ui/button";
import { Meter, Rise } from "@/features/toolkit/components/SlideParts";
import { ScoreRing } from "@/features/toolkit/components/ScoreRing";
import {
    packMeta,
    STATUS_TONE,
    formatUptime,
    useMeasureText,
} from "@/features/toolkit/toolkitModel";
import { formatBytes } from "@/lib/formatters";
import type { HealthReport } from "@/lib/toolkitTypes";

const SLIDE_DURATION_MS = 7000;

/**
 * "Vérifier l'état de mon PC" en diaporama plein écran : cinq diapositives animées qui défilent seules
 * (7 s), pilotables au clavier (← → Espace Échap). Même déroulé que la présentation HTML exportée.
 */
export function HealthPresentation({
    report,
    onClose,
}: {
    report: HealthReport;
    onClose: () => void;
}) {
    const { t } = useTranslation();
    const measureText = useMeasureText();
    const [index, setIndex] = useState(0);
    const [paused, setPaused] = useState(false);
    const snapshot = report.snapshot;
    const issueCount = report.checks.filter(
        (check) => check.status === "warning" || check.status === "critical",
    ).length;

    const slides: { title: string; body: ReactNode }[] = [
        {
            title: t("toolkit.health.slides.cover"),
            body: (
                <div className="flex flex-wrap items-center gap-12">
                    <ScoreRing score={report.score} size={260} label={t("toolkit.health.score")} />
                    <div className="space-y-3">
                        <Rise index={0}>
                            <p className="font-display-lg text-display-lg text-on-surface">
                                {snapshot.hostname}
                            </p>
                        </Rise>
                        <Rise index={1}>
                            <p className="font-headline-lg text-headline-lg text-primary">
                                {t(`toolkit.health.grades.${report.grade}`)}
                            </p>
                        </Rise>
                        <Rise index={2}>
                            <p className="font-body-lg text-body-lg text-on-surface-variant">
                                {issueCount
                                    ? t("toolkit.health.issues", { count: issueCount })
                                    : t("toolkit.health.noIssues")}
                            </p>
                        </Rise>
                    </div>
                </div>
            ),
        },
        {
            title: t("toolkit.health.slides.system"),
            body: (
                <div className="grid grid-cols-1 gap-gutter md:grid-cols-2">
                    <Rise index={0}>
                        <Meter
                            label={`${t("toolkit.health.slides.cpu")} · ${t("toolkit.health.slides.cores", { count: snapshot.cpu_cores })}`}
                            value={snapshot.cpu_brand}
                            percent={snapshot.cpu_usage_percent}
                        />
                    </Rise>
                    <Rise index={1}>
                        <Meter
                            label={t("toolkit.health.slides.memory")}
                            value={`${formatBytes(snapshot.memory_used_bytes)} / ${formatBytes(snapshot.memory_total_bytes)}`}
                            percent={
                                (snapshot.memory_used_bytes /
                                    Math.max(snapshot.memory_total_bytes, 1)) *
                                100
                            }
                        />
                    </Rise>
                    <Rise index={2}>
                        <Meter
                            label={t("toolkit.health.slides.uptime")}
                            value={formatUptime(snapshot.uptime_seconds)}
                            percent={0}
                        />
                    </Rise>
                    <Rise index={3}>
                        <Meter label="Windows" value={snapshot.os_name} percent={0} />
                    </Rise>
                </div>
            ),
        },
        {
            title: t("toolkit.health.slides.storage"),
            body: (
                <div className="grid grid-cols-1 gap-gutter md:grid-cols-2">
                    {snapshot.disks.map((disk, position) => {
                        const used = disk.total_bytes - disk.available_bytes;
                        return (
                            <Rise key={disk.mount_point} index={position}>
                                <Meter
                                    label={`${disk.mount_point} ${disk.label}`}
                                    value={t("toolkit.health.slides.free", {
                                        percent: Math.round(
                                            (disk.available_bytes / Math.max(disk.total_bytes, 1)) *
                                                100,
                                        ),
                                    })}
                                    percent={(used / Math.max(disk.total_bytes, 1)) * 100}
                                />
                            </Rise>
                        );
                    })}
                </div>
            ),
        },
        {
            title: t("toolkit.health.slides.diagnostics"),
            body: (
                <ul className="space-y-2">
                    {report.checks.map((check, position) => (
                        <li key={check.id}>
                            <Rise index={position}>
                                <div className="card-level-1 flex items-center justify-between gap-4 rounded-xl px-5 py-3">
                                    <span className="font-body-lg text-body-lg text-on-surface">
                                        {t(`toolkit.health.checks.${check.id}`)}
                                    </span>
                                    <span className="flex items-center gap-4">
                                        <span className="font-code-sm text-on-surface-variant">
                                            {measureText(check.measure)}
                                        </span>
                                        <span
                                            className={`font-semibold ${STATUS_TONE[check.status]}`}
                                        >
                                            {t(`toolkit.health.status.${check.status}`)}
                                        </span>
                                    </span>
                                </div>
                            </Rise>
                        </li>
                    ))}
                </ul>
            ),
        },
        {
            title: t("toolkit.health.slides.recommendations"),
            body: report.recommendations.length ? (
                <ul className="space-y-3">
                    {report.recommendations.map((reco, position) => (
                        <li key={reco.pack}>
                            <Rise index={position}>
                                <div className="card-level-1 flex flex-wrap items-center gap-4 rounded-xl p-5">
                                    <span
                                        className={`material-symbols-outlined ${STATUS_TONE[reco.severity]}`}
                                    >
                                        {packMeta(reco.pack).icon}
                                    </span>
                                    <div className="min-w-0 flex-1">
                                        <p className="font-headline-md text-headline-md text-on-surface">
                                            {t(`toolkit.packs.${reco.pack}.title`)}
                                        </p>
                                        <p className="font-body-md text-sm text-on-surface-variant">
                                            {reco.checks
                                                .map((id) => t(`toolkit.health.checks.${id}`))
                                                .join(" · ")}
                                        </p>
                                    </div>
                                    <Button asChild>
                                        <Link to={packMeta(reco.pack).to} onClick={onClose}>
                                            {t("toolkit.health.fix")}
                                        </Link>
                                    </Button>
                                </div>
                            </Rise>
                        </li>
                    ))}
                </ul>
            ) : (
                <p className="font-headline-lg text-headline-lg text-secondary">
                    {t("toolkit.health.noIssues")}
                </p>
            ),
        },
    ];

    const go = useCallback(
        (next: number) => setIndex((next + slides.length) % slides.length),
        [slides.length],
    );

    useEffect(() => {
        if (paused || index === slides.length - 1) return;
        const timer = window.setTimeout(() => go(index + 1), SLIDE_DURATION_MS);
        return () => window.clearTimeout(timer);
    }, [index, paused, go, slides.length]);

    useEffect(() => {
        function onKey(event: KeyboardEvent) {
            if (event.key === "ArrowRight" || event.key === " ") go(index + 1);
            if (event.key === "ArrowLeft") go(index - 1);
            if (event.key === "Escape") onClose();
        }
        window.addEventListener("keydown", onKey);
        return () => window.removeEventListener("keydown", onKey);
    }, [index, go, onClose]);

    const slide = slides[index];
    return (
        <div
            role="dialog"
            aria-modal="true"
            aria-label={t("toolkit.health.slides.cover")}
            className="fixed inset-0 z-[200] flex flex-col bg-surface"
        >
            <div className="flex items-center justify-between px-10 pt-8">
                <p className="font-label-caps text-label-caps uppercase tracking-widest text-on-surface-variant">
                    Workspace Guardian · {t("toolkit.packs.check-health.title")}
                </p>
                <Button
                    variant="ghost"
                    size="compact"
                    onClick={onClose}
                    aria-label={t("toolkit.health.slides.close")}
                >
                    <span className="material-symbols-outlined">close</span>
                </Button>
            </div>
            <section
                key={index}
                className="toolkit-slide flex flex-1 flex-col justify-center px-[8vw] py-6"
            >
                <h2 className="font-display-lg text-display-lg mb-10 text-on-surface">
                    {slide.title}
                </h2>
                {slide.body}
            </section>
            <nav className="flex items-center gap-4 px-10 pb-8">
                <Button
                    variant="secondary"
                    size="compact"
                    onClick={() => go(index - 1)}
                    aria-label={t("toolkit.health.slides.previous")}
                >
                    <span className="material-symbols-outlined">arrow_back</span>
                </Button>
                <div className="flex flex-1 gap-1">
                    {slides.map((entry, position) => (
                        <button
                            key={entry.title}
                            type="button"
                            aria-label={entry.title}
                            onClick={() => go(position)}
                            className={`h-1.5 flex-1 rounded-full transition-colors duration-300 ${position <= index ? "bg-primary" : "bg-surface-variant"}`}
                        />
                    ))}
                </div>
                <span className="font-code-sm text-on-surface-variant">
                    {index + 1} / {slides.length}
                </span>
                <Button
                    variant="secondary"
                    size="compact"
                    onClick={() => setPaused((value) => !value)}
                    aria-label={
                        paused ? t("toolkit.health.slides.play") : t("toolkit.health.slides.pause")
                    }
                >
                    <span className="material-symbols-outlined">
                        {paused ? "play_arrow" : "pause"}
                    </span>
                </Button>
                <Button
                    size="compact"
                    onClick={() => go(index + 1)}
                    aria-label={t("toolkit.health.slides.next")}
                >
                    <span className="material-symbols-outlined">arrow_forward</span>
                </Button>
            </nav>
        </div>
    );
}
