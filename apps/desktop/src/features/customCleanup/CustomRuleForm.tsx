import { useState } from "react";
import { useTranslation } from "react-i18next";

import { Button } from "@/components/ui/button";
import { openDirectoryDialog } from "@/lib/dialogClient";
import type { CustomRule } from "@/lib/types";

interface CustomRuleFormProps {
    onPreview: (draft: CustomRule) => void;
    onSave: (draft: CustomRule) => void;
    isBusy: boolean;
}

/**
 * Formulaire de création d'une règle Custom Cleanup (V3, docs/11-roadmap-v3.md Phase 7). Extension/taille/
 * ancienneté se combinent toujours en ET côté domaine (`services::custom_rules::matches`) — ce formulaire
 * ne fait que collecter les valeurs, jamais de logique de correspondance dupliquée côté UI.
 */
export function CustomRuleForm({ onPreview, onSave, isBusy }: CustomRuleFormProps) {
    const { t } = useTranslation();
    const [name, setName] = useState("");
    const [extensionsInput, setExtensionsInput] = useState("");
    const [minSizeMb, setMinSizeMb] = useState("");
    const [minAgeDays, setMinAgeDays] = useState("");
    const [locations, setLocations] = useState<string[]>([]);

    function buildDraft(): CustomRule {
        return {
            id: crypto.randomUUID(),
            name: name.trim() || t("customCleanup.untitledRule"),
            extensions: extensionsInput
                .split(",")
                .map((value) => value.trim().replace(/^\./, ""))
                .filter((value) => value.length > 0),
            min_size_bytes: minSizeMb.trim() ? Math.round(Number(minSizeMb) * 1024 * 1024) : null,
            min_age_days: minAgeDays.trim() ? Math.round(Number(minAgeDays)) : null,
            locations,
        };
    }

    async function handleAddLocation() {
        const selection = await openDirectoryDialog();
        if (selection && !locations.includes(selection)) {
            setLocations((prev) => [...prev, selection]);
        }
    }

    const canSubmit = locations.length > 0;

    return (
        <section className="rounded-lg border border-outline-variant bg-surface-container-low p-6">
            <h3 className="font-label-caps text-label-caps mb-4 uppercase tracking-wider text-on-surface-variant">
                {t("customCleanup.newRule")}
            </h3>
            <div className="grid grid-cols-1 gap-4 md:grid-cols-2">
                <label className="flex flex-col gap-1">
                    <span className="font-body-md text-body-md text-on-surface-variant">
                        {t("customCleanup.ruleName")}
                    </span>
                    <input
                        value={name}
                        onChange={(event) => setName(event.target.value)}
                        placeholder={t("customCleanup.ruleNamePlaceholder")}
                        className="rounded border border-outline-variant bg-background px-3 py-2 text-on-surface"
                    />
                </label>
                <label className="flex flex-col gap-1">
                    <span className="font-body-md text-body-md text-on-surface-variant">
                        {t("customCleanup.extensions")}
                    </span>
                    <input
                        value={extensionsInput}
                        onChange={(event) => setExtensionsInput(event.target.value)}
                        placeholder="log, tmp, bak"
                        className="rounded border border-outline-variant bg-background px-3 py-2 text-on-surface"
                    />
                </label>
                <label className="flex flex-col gap-1">
                    <span className="font-body-md text-body-md text-on-surface-variant">
                        {t("customCleanup.minSizeMb")}
                    </span>
                    <input
                        type="number"
                        min="0"
                        value={minSizeMb}
                        onChange={(event) => setMinSizeMb(event.target.value)}
                        className="rounded border border-outline-variant bg-background px-3 py-2 text-on-surface"
                    />
                </label>
                <label className="flex flex-col gap-1">
                    <span className="font-body-md text-body-md text-on-surface-variant">
                        {t("customCleanup.minAgeDays")}
                    </span>
                    <input
                        type="number"
                        min="0"
                        value={minAgeDays}
                        onChange={(event) => setMinAgeDays(event.target.value)}
                        className="rounded border border-outline-variant bg-background px-3 py-2 text-on-surface"
                    />
                </label>
            </div>

            <div className="mt-4">
                <span className="font-body-md text-body-md text-on-surface-variant">
                    {t("customCleanup.locations")}
                </span>
                <ul className="mt-2 space-y-1">
                    {locations.map((location) => (
                        <li
                            key={location}
                            className="flex items-center justify-between rounded border border-outline-variant/50 px-3 py-1.5"
                        >
                            <span className="font-code-sm text-code-sm truncate text-on-surface-variant">
                                {location}
                            </span>
                            <button
                                type="button"
                                onClick={() =>
                                    setLocations((prev) =>
                                        prev.filter((value) => value !== location),
                                    )
                                }
                                aria-label={t("customCleanup.removeLocation")}
                                className="text-outline hover:text-error"
                            >
                                <span className="material-symbols-outlined text-[18px]">close</span>
                            </button>
                        </li>
                    ))}
                </ul>
                <Button
                    variant="secondary"
                    size="compact"
                    className="mt-2"
                    onClick={() => void handleAddLocation()}
                >
                    <span className="material-symbols-outlined text-[16px]">add</span>
                    {t("customCleanup.addLocation")}
                </Button>
            </div>

            {!canSubmit && (
                <p className="font-body-md text-body-md mt-4 text-tertiary">
                    {t("customCleanup.locationRequired")}
                </p>
            )}

            <div className="mt-6 flex gap-3">
                <Button
                    variant="secondary"
                    disabled={!canSubmit || isBusy}
                    onClick={() => onPreview(buildDraft())}
                >
                    {t("customCleanup.preview")}
                </Button>
                <Button disabled={!canSubmit || isBusy} onClick={() => onSave(buildDraft())}>
                    {t("customCleanup.saveRule")}
                </Button>
            </div>
        </section>
    );
}
