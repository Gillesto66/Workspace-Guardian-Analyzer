/**
 * Statut du tutoriel de découverte (docs/09-roadmap-v2.md non concerné — nouveauté V3, Axe 3) — préférence
 * purement frontend (`localStorage`), même pattern que thème/langue/notifications (`app/notifications.ts`) :
 * jamais bloquant, jamais synchronisé côté backend.
 */

const STORAGE_KEY = "workspace-guardian.tutorial-completed";

export function loadTutorialCompleted(): boolean {
    return window.localStorage.getItem(STORAGE_KEY) === "true";
}

export function saveTutorialCompleted(completed: boolean): void {
    window.localStorage.setItem(STORAGE_KEY, String(completed));
}
