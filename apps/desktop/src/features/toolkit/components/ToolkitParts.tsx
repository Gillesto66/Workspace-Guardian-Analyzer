import { useState, type ReactNode } from "react";
import { Link } from "react-router-dom";
import { useTranslation } from "react-i18next";

import { cn } from "@/lib/utils";

/** En-tête commun des vues de pack : retour vers "Mon PC", titre, sous-titre, action principale. */
export function ToolkitHeader({
    title,
    subtitle,
    icon,
    action,
}: {
    title: string;
    subtitle: string;
    icon: string;
    action?: ReactNode;
}) {
    const { t } = useTranslation();
    return (
        <header className="space-y-4">
            <Link
                to="/toolkit"
                className="inline-flex items-center gap-1 font-body-md text-body-md text-on-surface-variant transition-colors duration-150 hover:text-primary"
            >
                <span className="material-symbols-outlined text-[18px]">arrow_back</span>
                {t("toolkit.common.back")}
            </Link>
            <div className="flex flex-wrap items-start justify-between gap-4">
                <div className="flex items-start gap-4">
                    <div className="flex h-12 w-12 shrink-0 items-center justify-center rounded-lg border border-primary/20 bg-primary/10">
                        <span className="material-symbols-outlined text-primary">{icon}</span>
                    </div>
                    <div>
                        <h2 className="font-headline-lg text-headline-lg text-on-surface">
                            {title}
                        </h2>
                        <p className="font-body-md text-body-md mt-1 max-w-2xl text-on-surface-variant">
                            {subtitle}
                        </p>
                    </div>
                </div>
                {action}
            </div>
        </header>
    );
}

/** "Voir les détails" : l'interface reste épurée, le détail technique reste à un clic. */
export function DetailsToggle({ children, label }: { children: ReactNode; label?: string }) {
    const { t } = useTranslation();
    const [open, setOpen] = useState(false);
    return (
        <div>
            <button
                type="button"
                aria-expanded={open}
                onClick={() => setOpen((value) => !value)}
                className="inline-flex items-center gap-1 font-body-md text-sm text-primary hover:underline"
            >
                <span
                    className={cn(
                        "material-symbols-outlined text-[16px] transition-transform duration-150",
                        open && "rotate-180",
                    )}
                >
                    expand_more
                </span>
                {label ?? (open ? t("toolkit.common.hideDetails") : t("toolkit.common.details"))}
            </button>
            {open && (
                <div className="font-body-md mt-2 space-y-1 text-sm text-on-surface-variant">
                    {children}
                </div>
            )}
        </div>
    );
}

export function Tag({ children, tone = "neutral" }: { children: ReactNode; tone?: Tone }) {
    return (
        <span
            className={cn(
                "inline-flex items-center rounded-full border px-2 py-0.5 font-label-caps text-[11px] uppercase tracking-wide",
                TONES[tone],
            )}
        >
            {children}
        </span>
    );
}

type Tone = "neutral" | "primary" | "warning";

const TONES: Record<Tone, string> = {
    neutral: "border-outline-variant text-on-surface-variant",
    primary: "border-primary/40 text-primary",
    warning: "border-tertiary/50 text-tertiary",
};

/** Marqueurs d'une action : administrateur, redémarrage, recommandé. */
export function ActionTags({
    admin,
    restart,
    recommended,
}: {
    admin: boolean;
    restart: boolean;
    recommended?: boolean;
}) {
    const { t } = useTranslation();
    return (
        <span className="flex flex-wrap gap-1">
            {recommended && <Tag tone="primary">{t("toolkit.common.recommended")}</Tag>}
            {admin && <Tag tone="warning">{t("toolkit.common.admin")}</Tag>}
            {restart && <Tag>{t("toolkit.common.restart")}</Tag>}
        </span>
    );
}

export function ErrorNote({ error }: { error: unknown }) {
    const { t } = useTranslation();
    if (!error) return null;
    return (
        <p
            role="alert"
            className="font-body-md rounded-lg border border-error/40 bg-error/5 p-3 text-sm text-error"
        >
            {t("toolkit.common.error", { message: String(error) })}
        </p>
    );
}

export function Card({ children, className }: { children: ReactNode; className?: string }) {
    return <div className={cn("card-level-1 rounded-xl p-5", className)}>{children}</div>;
}
