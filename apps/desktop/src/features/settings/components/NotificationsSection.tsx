import { useTranslation } from "react-i18next";

import { Checkbox } from "@/components/ui/checkbox";
import { useNotificationsStore } from "@/stores/notificationsStore";

export function NotificationsSection() {
    const { t } = useTranslation();
    const { desktop, sound, setDesktop, setSound } = useNotificationsStore();

    return (
        <section className="rounded-lg border border-outline-variant bg-surface-container-low p-6">
            <h3 className="font-label-caps text-label-caps mb-1 uppercase tracking-wider text-on-surface-variant">
                {t("settings.notifications")}
            </h3>
            <p className="font-body-md text-body-md mb-4 text-on-surface-variant">
                {t("settings.notificationsSubtitle")}
            </p>
            <div className="flex flex-col gap-3">
                <label className="flex items-center gap-2">
                    <Checkbox
                        checked={desktop}
                        onCheckedChange={(checked) => setDesktop(checked === true)}
                    />
                    <span className="font-body-md text-body-md text-on-surface-variant">
                        {t("settings.notificationsDesktop")}
                    </span>
                </label>
                <label className="flex items-center gap-2">
                    <Checkbox
                        checked={sound}
                        onCheckedChange={(checked) => setSound(checked === true)}
                    />
                    <span className="font-body-md text-body-md text-on-surface-variant">
                        {t("settings.notificationsSound")}
                    </span>
                </label>
            </div>
        </section>
    );
}
