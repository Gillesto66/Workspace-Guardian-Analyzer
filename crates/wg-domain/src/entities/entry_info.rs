use std::path::PathBuf;
use std::time::SystemTime;

use serde::{Deserialize, Serialize};

use crate::value_objects::FileSize;

/// Type d'une entrée de répertoire, tel que rapporté par l'infrastructure sans I/O supplémentaire côté
/// domaine (docs/05-moteur-regles.md §5 : "aucun I/O supplémentaire" pour le matching de règles).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum EntryKind {
    File,
    Directory,
    Symlink,
}

/// Entrée légère d'un répertoire, produite par `FileSystemPort::read_dir_shallow` (une seule passe
/// `readdir`, pas un `stat` par règle). `modified` accompagne `size` sans coût supplémentaire : les deux
/// proviennent du même appel `stat`/`metadata` côté infrastructure — nécessaire aux détecteurs
/// heuristiques par âge (ex. `old_log`, docs/05-moteur-regles.md §7).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EntryInfo {
    pub name: String,
    pub path: PathBuf,
    pub kind: EntryKind,
    pub size: FileSize,
    pub modified: SystemTime,
}

/// Métadonnées d'un chemin, retournées par `FileSystemPort::metadata`.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EntryMetadata {
    pub kind: EntryKind,
    pub size: FileSize,
    pub modified: SystemTime,
}
