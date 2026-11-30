import { useState } from "react";
import { useTranslation } from "react-i18next";

import { AppsList, ServicesList, StartupList } from "@/features/toolkit/components/InventoryLists";
import { ToolkitHeader } from "@/features/toolkit/components/ToolkitParts";
import { cn } from "@/lib/utils";

const TABS = ["apps", "startup", "services"] as const;
type Tab = (typeof TABS)[number];

/** "Gérer mes applications" : désinstallation, programmes au démarrage, services optionnels. */
export function AppsPage() {
    const { t } = useTranslation();
    const [tab, setTab] = useState<Tab>("apps");

    return (
        <div className="space-y-6">
            <ToolkitHeader
                icon="apps"
                title={t("toolkit.packs.apps.title")}
                subtitle={t("toolkit.packs.apps.subtitle")}
            />
            <div
                role="tablist"
                className="inline-flex rounded-lg border border-outline-variant p-1"
            >
                {TABS.map((entry) => (
                    <button
                        key={entry}
                        type="button"
                        role="tab"
                        aria-selected={tab === entry}
                        onClick={() => setTab(entry)}
                        className={cn(
                            "rounded-md px-4 py-1.5 font-body-md text-body-md transition-colors duration-150",
                            tab === entry
                                ? "bg-primary text-on-primary"
                                : "text-on-surface-variant hover:text-on-surface",
                        )}
                    >
                        {t(`toolkit.apps.tabs.${entry}`)}
                    </button>
                ))}
            </div>
            {tab === "apps" && <AppsList />}
            {tab === "startup" && <StartupList />}
            {tab === "services" && <ServicesList />}
        </div>
    );
}
