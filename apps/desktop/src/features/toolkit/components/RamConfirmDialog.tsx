import { useTranslation } from "react-i18next";

import { Button } from "@/components/ui/button";
import { Dialog, DialogContent, DialogDescription, DialogTitle } from "@/components/ui/dialog";
import type { RamActionKind } from "@/lib/toolkitTypes";

export interface RamConfirmation {
    appId: string;
    name: string;
    kind: Exclude<RamActionKind, "sleep">;
}

export function RamConfirmDialog({
    confirmation,
    onCancel,
    onConfirm,
}: {
    confirmation: RamConfirmation | null;
    onCancel: () => void;
    onConfirm: (confirmation: RamConfirmation) => void;
}) {
    const { t } = useTranslation();
    if (!confirmation) return null;
    const { kind, name } = confirmation;

    return (
        <Dialog open onOpenChange={(open) => !open && onCancel()}>
            <DialogContent>
                <DialogTitle className="font-headline-md text-headline-md text-on-surface">
                    {t(`toolkit.ram.confirm.${kind}.title`, { name })}
                </DialogTitle>
                <DialogDescription className="font-body-md text-body-md mt-2 text-on-surface-variant">
                    {t(`toolkit.ram.confirm.${kind}.body`)}
                </DialogDescription>
                <div className="mt-6 flex justify-end gap-2">
                    <Button variant="secondary" onClick={onCancel}>
                        {t("toolkit.space.cancel")}
                    </Button>
                    <Button
                        variant={kind === "freeze" ? "primary" : "destructive"}
                        onClick={() => onConfirm(confirmation)}
                    >
                        {t(`toolkit.ram.actions.${kind}`)}
                    </Button>
                </div>
            </DialogContent>
        </Dialog>
    );
}
