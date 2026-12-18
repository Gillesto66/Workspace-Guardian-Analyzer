import { Link } from "react-router-dom";
import { useTranslation } from "react-i18next";

import { JournalList } from "@/features/toolkit/components/JournalList";
import { PcStatusStrip } from "@/features/toolkit/components/PcStatusStrip";
import { PACKS } from "@/features/toolkit/toolkitModel";

/**
 * "Mon PC" : les packs d'actions nommés par l'intention de l'utilisateur. Une carte = une intention ;
 * le détail technique (registre, commandes, chemins) n'apparaît que dans "Voir les détails" des vues de
 * pack.
 */
export function ToolkitPage() {
    const { t } = useTranslation();
    return (
        <div className="space-y-8">
            <header>
                <h2 className="font-headline-lg text-headline-lg text-on-surface">
                    {t("toolkit.title")}
                </h2>
                <p className="font-body-md text-body-md mt-1 max-w-3xl text-on-surface-variant">
                    {t("toolkit.subtitle")}
                </p>
            </header>

            <PcStatusStrip />

            <div className="grid grid-cols-1 gap-gutter md:grid-cols-2 xl:grid-cols-3">
                {PACKS.map((meta) => (
                    <Link
                        key={meta.pack}
                        to={meta.to}
                        data-testid={`pack-${meta.pack}`}
                        className="card-level-1 card-level-1-hover group flex items-center gap-4 rounded-xl p-5 transition-colors duration-150 focus-visible:outline-2 focus-visible:outline-primary"
                    >
                        <div className="flex h-12 w-12 shrink-0 items-center justify-center rounded-lg bg-primary/10 text-primary">
                            <span className="material-symbols-outlined">{meta.icon}</span>
                        </div>
                        <div className="min-w-0 flex-1">
                            <h3 className="font-headline-md text-[17px] font-semibold text-on-surface">
                                {t(`toolkit.packs.${meta.pack}.title`)}
                            </h3>
                            <p className="font-body-md truncate text-sm text-on-surface-variant">
                                {t(`toolkit.packs.${meta.pack}.subtitle`)}
                            </p>
                        </div>
                        <span className="material-symbols-outlined text-on-surface-variant transition-transform duration-150 group-hover:translate-x-1 group-hover:text-primary">
                            chevron_right
                        </span>
                    </Link>
                ))}
            </div>

            <JournalList />
        </div>
    );
}
