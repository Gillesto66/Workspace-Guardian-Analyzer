import { useEffect, useState } from "react";
import { useTranslation } from "react-i18next";

import { Button } from "@/components/ui/button";
import { useReportBrandingStore } from "@/stores/reportBrandingStore";

export function ReportTemplateSection() {
    const { t } = useTranslation();
    const { branding, load, save } = useReportBrandingStore();
    // Initialisé paresseusement depuis la valeur déjà connue du store (pas systématiquement vide) : sur
    // un remontage (le store Zustand, singleton de module, survit au démontage du composant), la donnée
    // peut déjà être à jour dès le premier rendu, avant même que la synchronisation ci-dessous ne
    // détecte le moindre changement.
    const [header, setHeader] = useState(() => branding.header_html ?? "");
    const [footer, setFooter] = useState(() => branding.footer_html ?? "");
    const [saved, setSaved] = useState(false);
    // Remet à zéro les brouillons locaux quand la donnée serveur change d'identité (chargement initial
    // asynchrone, ou sauvegarde) — ajusté pendant le rendu plutôt que dans un effet (pattern documenté par
    // React pour "adjusting state when a prop changes", évite le rendu en cascade que provoquerait un
    // `setState` synchrone dans le corps d'un effet, `react-hooks/set-state-in-effect`).
    const [syncedBranding, setSyncedBranding] = useState(branding);
    if (syncedBranding !== branding) {
        setSyncedBranding(branding);
        setHeader(branding.header_html ?? "");
        setFooter(branding.footer_html ?? "");
    }

    useEffect(() => {
        void load();
    }, [load]);

    async function handleSave() {
        await save({
            header_html: header.trim() ? header : null,
            footer_html: footer.trim() ? footer : null,
        });
        setSaved(true);
        window.setTimeout(() => setSaved(false), 2000);
    }

    return (
        <section className="rounded-lg border border-outline-variant bg-surface-container-low p-6">
            <h3 className="font-label-caps text-label-caps mb-1 uppercase tracking-wider text-on-surface-variant">
                {t("settings.reportTemplate")}
            </h3>
            <p className="font-body-md text-body-md mb-4 text-on-surface-variant">
                {t("settings.reportTemplateSubtitle")}
            </p>
            <div className="space-y-4">
                <div>
                    <label className="font-label-caps text-label-caps mb-1 block uppercase text-on-surface-variant">
                        {t("settings.reportTemplateHeader")}
                    </label>
                    <textarea
                        value={header}
                        onChange={(event) => setHeader(event.target.value)}
                        rows={3}
                        placeholder="<p>Rapport interne — Équipe Plateforme</p>"
                        className="font-code-sm text-code-sm w-full rounded border border-outline-variant bg-surface-container-low px-3 py-2 text-on-surface"
                    />
                </div>
                <div>
                    <label className="font-label-caps text-label-caps mb-1 block uppercase text-on-surface-variant">
                        {t("settings.reportTemplateFooter")}
                    </label>
                    <textarea
                        value={footer}
                        onChange={(event) => setFooter(event.target.value)}
                        rows={3}
                        placeholder="<p>Confidentiel — ne pas diffuser</p>"
                        className="font-code-sm text-code-sm w-full rounded border border-outline-variant bg-surface-container-low px-3 py-2 text-on-surface"
                    />
                </div>
                <div className="flex items-center gap-3">
                    <Button size="compact" onClick={() => void handleSave()}>
                        {t("settings.reportTemplateSave")}
                    </Button>
                    {saved && (
                        <span className="font-body-md text-body-md text-secondary">
                            {t("settings.reportTemplateSaved")}
                        </span>
                    )}
                </div>
            </div>
        </section>
    );
}
