use std::path::{Path, PathBuf};
use std::sync::Arc;

use async_trait::async_trait;

use crate::cancellation::CancellationToken;
use crate::entities::{EntryInfo, EntryMetadata, ScanOptions};
use crate::errors::DomainError;
use crate::events::ScanEvent;
use crate::rules::RuleSet;

/// Puits d'événements de scan. Abstraction domaine d'un canal borné (`mpsc` côté infrastructure) —
/// backpressure intentionnelle : si le consommateur prend du retard, `send` attend plutôt que
/// d'accumuler indéfiniment en mémoire (docs/04-modele-donnees.md §6).
#[async_trait]
pub trait ScanEventSink: Send + Sync {
    async fn send(&self, event: ScanEvent) -> Result<(), DomainError>;
}

/// L'intégralité de la surface par laquelle Workspace Guardian lit un système de fichiers
/// (docs/04-modele-donnees.md §7). Trois adaptateurs interchangeables : `RealFileSystem`,
/// `InMemoryFileSystem`, `DryRunFileSystemDecorator` — voir docs/02-architecture.md §4.6.
#[async_trait]
pub trait FileSystemPort: Send + Sync {
    /// Lance un scan complet des `roots` données, produit un flux de `ScanEvent` jusqu'à
    /// `Completed`/`Cancelled`/`Failed`. `rule_set` pilote la détection contextuelle par écosystème
    /// (Phase 2, docs/05-moteur-regles.md) — un `RuleSet` vide (`RuleSet::default()`) désactive toute
    /// détection et retombe sur le comportement brut de la Phase 1 (agrégats de taille par dossier de
    /// premier niveau, sans classification).
    ///
    /// Note d'implémentation : le pseudo-code de docs/04-modele-donnees.md §7 omet le paramètre
    /// `roots` — oubli de la version illustrative (le document s'auto-qualifie de "pas un livrable
    /// final"). Il est indispensable : `ScanEvent::Started` transporte justement `roots`.
    async fn scan(
        &self,
        roots: &[PathBuf],
        rule_set: &RuleSet,
        options: &ScanOptions,
        cancellation: CancellationToken,
        events: Arc<dyn ScanEventSink>,
    ) -> Result<(), DomainError>;

    /// Lecture ciblée pour l'expansion à la demande de l'arbre côté UI (pas de scan complet).
    async fn read_dir_shallow(&self, path: &Path) -> Result<Vec<EntryInfo>, DomainError>;

    async fn metadata(&self, path: &Path) -> Result<EntryMetadata, DomainError>;

    /// Échantillon d'octets en tête de fichier, utilisé par les détecteurs heuristiques (Phase 3) — le
    /// domaine ne lit jamais un fichier lui-même.
    async fn read_sample(&self, path: &Path, max_bytes: usize) -> Result<Vec<u8>, DomainError>;
}
