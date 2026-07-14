/**
 * Formatage tailles/dates (docs/03-arborescence.md `lib/formatters.ts`). `formatBytes` reproduit
 * exactement les seuils de `FileSize::human_readable` (crates/wg-domain/src/value_objects/file_size.rs)
 * pour que l'UI affiche les mêmes valeurs que les rapports/CLI.
 */

const UNITS = ["o", "Ko", "Mo", "Go", "To"] as const;
const STEP = 1024;

export function formatBytes(bytes: number): string {
    let value = bytes;
    let unitIndex = 0;

    while (value >= STEP && unitIndex < UNITS.length - 1) {
        value /= STEP;
        unitIndex += 1;
    }

    if (unitIndex === 0) {
        return `${bytes} ${UNITS[unitIndex]}`;
    }
    return `${value.toFixed(2)} ${UNITS[unitIndex]}`;
}

export function formatDate(iso: string): string {
    return new Date(iso).toLocaleString();
}

export function formatDuration(secs: number): string {
    const minutes = Math.floor(secs / 60);
    const seconds = Math.floor(secs % 60);
    if (minutes === 0) {
        return `${seconds}s`;
    }
    return `${minutes}m${seconds.toString().padStart(2, "0")}s`;
}

export function systemTimeToDate(time: { secs_since_epoch: number }): Date {
    return new Date(time.secs_since_epoch * 1000);
}
