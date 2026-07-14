/**
 * Wrapper typé autour de `@tauri-apps/plugin-dialog` (même principe que `tauriClient.ts`) : détourne vers
 * `window.__E2E_MOCKS__` quand présent, pour que les tests Playwright (docs/adr/0007) puissent simuler un
 * choix de dossier/fichier sans boîte de dialogue native (hors de portée du DOM piloté par Playwright).
 */

import { open, save } from "@tauri-apps/plugin-dialog";

export async function openDirectoryDialog(): Promise<string | null> {
    if (window.__E2E_MOCKS__) {
        const result = await window.__E2E_MOCKS__.invoke("__dialog_open_directory__");
        return (result as string | null) ?? null;
    }
    const selection = await open({ directory: true, multiple: false });
    return typeof selection === "string" ? selection : null;
}

export async function saveFileDialog(defaultPath: string): Promise<string | null> {
    if (window.__E2E_MOCKS__) {
        const result = await window.__E2E_MOCKS__.invoke("__dialog_save__", { defaultPath });
        return (result as string | null) ?? null;
    }
    return save({ defaultPath });
}
