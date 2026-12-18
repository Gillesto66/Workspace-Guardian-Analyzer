/**
 * Notifications de fin de scan (docs/09-roadmap-v2.md Phase 10) — préférence purement frontend
 * (`localStorage`, comme thème/langue/raccourcis) : jamais obligatoire, désactivées par défaut, cohérent
 * avec l'UX "calme" déjà exigée (doc 00) — jamais de bruit non sollicité par défaut.
 */

const STORAGE_KEY = "workspace-guardian.notifications";

export interface NotificationPreferences {
    desktop: boolean;
    sound: boolean;
}

const DEFAULT_PREFERENCES: NotificationPreferences = { desktop: false, sound: false };

export function loadNotificationPreferences(): NotificationPreferences {
    const stored = window.localStorage.getItem(STORAGE_KEY);
    if (!stored) {
        return DEFAULT_PREFERENCES;
    }
    try {
        return {
            ...DEFAULT_PREFERENCES,
            ...(JSON.parse(stored) as Partial<NotificationPreferences>),
        };
    } catch {
        return DEFAULT_PREFERENCES;
    }
}

export function saveNotificationPreferences(preferences: NotificationPreferences): void {
    window.localStorage.setItem(STORAGE_KEY, JSON.stringify(preferences));
}

/** Bip bref synthétisé (Web Audio API) — pas d'asset audio à embarquer/maintenir. */
function playCompletionSound(): void {
    const context = new AudioContext();
    const oscillator = context.createOscillator();
    const gain = context.createGain();
    oscillator.connect(gain);
    gain.connect(context.destination);
    oscillator.frequency.value = 880;
    gain.gain.setValueAtTime(0.2, context.currentTime);
    gain.gain.exponentialRampToValueAtTime(0.001, context.currentTime + 0.3);
    oscillator.start();
    oscillator.stop(context.currentTime + 0.3);
    oscillator.onended = () => void context.close();
}

async function sendDesktopNotification(title: string, body: string): Promise<void> {
    const { isPermissionGranted, requestPermission, sendNotification } =
        await import("@tauri-apps/plugin-notification");
    let granted = await isPermissionGranted();
    if (!granted) {
        granted = (await requestPermission()) === "granted";
    }
    if (granted) {
        sendNotification({ title, body });
    }
}

/**
 * Déclenchée à la fin d'un scan (docs/09-roadmap-v2.md Phase 10) — jamais bloquante, jamais fatale : une
 * notification est un agrément, pas une opération dont l'échec doit perturber le reste de l'application
 * (permission refusée, plugin indisponible en mode E2E/navigateur — `window.__E2E_MOCKS__` — ou tout
 * autre environnement sans runtime Tauri réel).
 */
export async function notifyScanCompleted(title: string, body: string): Promise<void> {
    if (window.__E2E_MOCKS__) {
        return;
    }
    const preferences = loadNotificationPreferences();
    try {
        if (preferences.desktop) {
            await sendDesktopNotification(title, body);
        }
        if (preferences.sound) {
            playCompletionSound();
        }
    } catch (error) {
        console.warn("notification de fin de scan ignorée :", error);
    }
}

/**
 * Plan RAM à valider. Indépendante de la préférence « fin de scan » : activer la surveillance, désactivée par
 * défaut, est déjà la demande explicite d'être prévenu.
 */
export async function notifyRamPlan(title: string, body: string): Promise<void> {
    if (window.__E2E_MOCKS__) {
        return;
    }
    try {
        await sendDesktopNotification(title, body);
    } catch (error) {
        console.warn("notification RAM ignorée :", error);
    }
}
