//! Pont d'événements Tauri (docs/02-architecture.md §6) : traduit le flux `ScanEvent` du moteur en
//! événements Tauri `scan://progress/{scan_handle}`, avec coalescing sur une fenêtre de ~150 ms pour ne
//! jamais inonder le pont IPC lors du scan de millions de fichiers. Le coalescing est piloté par le débit
//! d'arrivée des événements (pas un minuteur indépendant) : chaque `send()` vérifie le temps écoulé depuis
//! le dernier flush, sans tâche d'arrière-plan à faire vivre/arrêter. Les événements terminaux
//! (`Completed`/`Cancelled`/`Failed`) forcent toujours un flush immédiat.

use std::sync::Mutex;
use std::time::{Duration, Instant};

use async_trait::async_trait;
use tauri::{AppHandle, Emitter};

use wg_domain::errors::DomainError;
use wg_domain::events::ScanEvent;
use wg_domain::ports::ScanEventSink;

const COALESCE_WINDOW: Duration = Duration::from_millis(150);

pub struct TauriScanEventBridge {
    app: AppHandle,
    scan_handle: String,
    buffer: Mutex<Vec<ScanEvent>>,
    last_flush: Mutex<Instant>,
}

impl TauriScanEventBridge {
    pub fn new(app: AppHandle, scan_handle: String) -> Self {
        Self {
            app,
            scan_handle,
            buffer: Mutex::new(Vec::new()),
            last_flush: Mutex::new(Instant::now()),
        }
    }

    fn flush(&self) {
        let events: Vec<ScanEvent> = {
            let mut buffer = self.buffer.lock().unwrap();
            if buffer.is_empty() {
                return;
            }
            std::mem::take(&mut *buffer)
        };

        let channel = format!("scan://progress/{}", self.scan_handle);
        if let Err(error) = self.app.emit(&channel, &events) {
            tracing::warn!(%error, channel, "émission d'événements de scan échouée");
        }
        *self.last_flush.lock().unwrap() = Instant::now();
    }
}

#[async_trait]
impl ScanEventSink for TauriScanEventBridge {
    async fn send(&self, event: ScanEvent) -> Result<(), DomainError> {
        let is_terminal = matches!(
            event,
            ScanEvent::Completed(_) | ScanEvent::Cancelled { .. } | ScanEvent::Failed { .. }
        );

        self.buffer.lock().unwrap().push(event);

        let window_elapsed = self.last_flush.lock().unwrap().elapsed() >= COALESCE_WINDOW;
        if is_terminal || window_elapsed {
            self.flush();
        }

        Ok(())
    }
}
