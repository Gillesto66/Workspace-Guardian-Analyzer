import { useEffect, useState } from "react";
import { useTranslation } from "react-i18next";

import { Button } from "@/components/ui/button";
import { Checkbox } from "@/components/ui/checkbox";
import { openDirectoryDialog } from "@/lib/dialogClient";
import { useScanProfilesStore } from "@/stores/scanProfilesStore";

export function ScanProfilesSection() {
    const { t } = useTranslation();
    const { profiles, load, save, remove } = useScanProfilesStore();
    const [name, setName] = useState("");
    const [root, setRoot] = useState<string | null>(null);
    const [followSymlinks, setFollowSymlinks] = useState(false);
    const [dryRun, setDryRun] = useState(false);

    useEffect(() => {
        void load();
    }, [load]);

    async function handlePickRoot() {
        const selection = await openDirectoryDialog();
        if (selection) {
            setRoot(selection);
        }
    }

    async function handleSave() {
        if (!name.trim() || !root) return;
        await save({
            name: name.trim(),
            roots: [root],
            options: {
                follow_symlinks: followSymlinks,
                respect_gitignore: false,
                include_network_paths: false,
                max_parallelism: null,
                permanent_exclusions: [],
                dry_run: dryRun,
            },
        });
        setName("");
        setRoot(null);
        setFollowSymlinks(false);
        setDryRun(false);
    }

    return (
        <section className="rounded-lg border border-outline-variant bg-surface-container-low p-6">
            <h3 className="font-label-caps text-label-caps mb-4 uppercase tracking-wider text-on-surface-variant">
                {t("settings.scanProfiles")}
            </h3>

            {profiles.length === 0 ? (
                <p className="font-body-md text-body-md mb-4 text-on-surface-variant">
                    {t("settings.scanProfilesEmpty")}
                </p>
            ) : (
                <ul className="mb-4 space-y-2">
                    {profiles.map((profile) => (
                        <li
                            key={profile.name}
                            className="flex items-center justify-between rounded border border-outline-variant/50 px-3 py-2"
                        >
                            <div className="flex flex-col">
                                <span className="font-body-md text-body-md text-on-surface">
                                    {profile.name}
                                </span>
                                <span className="font-code-sm text-code-sm truncate text-on-surface-variant">
                                    {profile.roots.join(", ")}
                                </span>
                            </div>
                            <button
                                type="button"
                                onClick={() => void remove(profile.name)}
                                aria-label={t("settings.scanProfilesDelete")}
                                className="text-outline hover:text-error"
                            >
                                <span className="material-symbols-outlined text-[18px]">close</span>
                            </button>
                        </li>
                    ))}
                </ul>
            )}

            <div className="space-y-3 border-t border-outline-variant/30 pt-4">
                <input
                    type="text"
                    value={name}
                    onChange={(event) => setName(event.target.value)}
                    placeholder={t("settings.scanProfilesNamePlaceholder")}
                    className="font-body-md text-body-md w-full rounded border border-outline-variant bg-surface-container-low px-3 py-2 text-on-surface"
                />
                <div className="flex items-center gap-3">
                    <Button
                        size="compact"
                        variant="secondary"
                        onClick={() => void handlePickRoot()}
                    >
                        <span className="material-symbols-outlined text-[16px]">folder_open</span>
                        {t("settings.scanProfilesPickRoot")}
                    </Button>
                    {root && (
                        <span className="font-code-sm text-code-sm truncate text-on-surface-variant">
                            {root}
                        </span>
                    )}
                </div>
                <div className="flex items-center gap-6">
                    <label className="flex items-center gap-2">
                        <Checkbox
                            checked={followSymlinks}
                            onCheckedChange={(checked) => setFollowSymlinks(checked === true)}
                        />
                        <span className="font-body-md text-body-md text-on-surface-variant">
                            {t("scan.followSymlinks")}
                        </span>
                    </label>
                    <label className="flex items-center gap-2">
                        <Checkbox
                            checked={dryRun}
                            onCheckedChange={(checked) => setDryRun(checked === true)}
                        />
                        <span className="font-body-md text-body-md text-on-surface-variant">
                            {t("scan.dryRun")}
                        </span>
                    </label>
                </div>
                <Button
                    size="compact"
                    disabled={!name.trim() || !root}
                    onClick={() => void handleSave()}
                >
                    {t("settings.scanProfilesSave")}
                </Button>
            </div>
        </section>
    );
}
