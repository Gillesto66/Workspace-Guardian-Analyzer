import { create } from "zustand";

import {
    loadNotificationPreferences,
    saveNotificationPreferences,
    type NotificationPreferences,
} from "@/app/notifications";

interface NotificationsState extends NotificationPreferences {
    setDesktop: (desktop: boolean) => void;
    setSound: (sound: boolean) => void;
}

/** Cache client des préférences de notification (`localStorage`, voir `app/notifications.ts`). */
export const useNotificationsStore = create<NotificationsState>((set, get) => ({
    ...loadNotificationPreferences(),
    setDesktop: (desktop) => {
        const next = { desktop, sound: get().sound };
        saveNotificationPreferences(next);
        set(next);
    },
    setSound: (sound) => {
        const next = { desktop: get().desktop, sound };
        saveNotificationPreferences(next);
        set(next);
    },
}));
