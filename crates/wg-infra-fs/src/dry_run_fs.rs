//! `DryRunFileSystemDecorator` (docs/02-architecture.md §4.6, ADR 0005) : pattern Décorateur plutôt
//! qu'une branche `if dry_run` dispersée dans les Use Cases. Les lectures (`FileSystemPort`) sont
//! déléguées intégralement à l'adaptateur enveloppé — le rapport dry-run doit refléter l'état réel du
//! disque. `TrashPort` est implémenté par le décorateur lui-même : chaque suppression est journalisée
//! comme "aurait supprimé X" et retourne un succès simulé, sans jamais toucher le disque — il n'existe
//! donc, volontairement, aucun `TrashPort` réel à qui déléguer ici (l'intégration corbeille système,
//! `wg-infra-trash`, arrive en Phase 6 ; jusque-là, ce décorateur est la seule implémentation de
//! `TrashPort` du binaire, et elle ne peut par construction rien supprimer).

use std::path::{Path, PathBuf};
use std::sync::Arc;

use async_trait::async_trait;
use chrono::Utc;
use tracing::info;

use wg_domain::entities::{EntryInfo, EntryMetadata, ScanOptions};
use wg_domain::ports::{FileSystemPort, ScanEventSink, TrashPort, TrashReceipt};
use wg_domain::rules::RuleSet;
use wg_domain::{CancellationToken, DomainError};

pub struct DryRunFileSystemDecorator {
    inner: Arc<dyn FileSystemPort>,
}

impl DryRunFileSystemDecorator {
    pub fn new(inner: Arc<dyn FileSystemPort>) -> Self {
        Self { inner }
    }
}

#[async_trait]
impl FileSystemPort for DryRunFileSystemDecorator {
    async fn scan(
        &self,
        roots: &[PathBuf],
        rule_set: &RuleSet,
        options: &ScanOptions,
        cancellation: CancellationToken,
        events: Arc<dyn ScanEventSink>,
    ) -> Result<(), DomainError> {
        self.inner
            .scan(roots, rule_set, options, cancellation, events)
            .await
    }

    async fn read_dir_shallow(&self, path: &Path) -> Result<Vec<EntryInfo>, DomainError> {
        self.inner.read_dir_shallow(path).await
    }

    async fn metadata(&self, path: &Path) -> Result<EntryMetadata, DomainError> {
        self.inner.metadata(path).await
    }

    async fn read_sample(&self, path: &Path, max_bytes: usize) -> Result<Vec<u8>, DomainError> {
        self.inner.read_sample(path, max_bytes).await
    }
}

#[async_trait]
impl TrashPort for DryRunFileSystemDecorator {
    fn is_available_for(&self, _path: &Path) -> bool {
        true
    }

    async fn move_to_trash(&self, paths: &[PathBuf]) -> Result<TrashReceipt, DomainError> {
        for path in paths {
            info!(path = %path.display(), "dry-run : aurait déplacé vers la corbeille (aucune écriture réelle)");
        }
        Ok(TrashReceipt {
            moved_paths: paths.to_vec(),
            moved_at: Utc::now(),
        })
    }

    async fn delete_permanently(&self, paths: &[PathBuf]) -> Result<(), DomainError> {
        for path in paths {
            info!(path = %path.display(), "dry-run : aurait supprimé définitivement (aucune écriture réelle)");
        }
        Ok(())
    }
}
