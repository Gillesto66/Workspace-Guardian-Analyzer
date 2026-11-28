//! Adaptateur `SpaceReclaimPort`. Le catalogue des cibles est construit ici (caches de développement,
//! communs à tous les OS) et complété par `platform` (fichiers temporaires, caches Windows, corbeille).
//!
//! Suppression définitive et non mise en corbeille : ces fichiers sont par nature jetables
//! (temporaires, caches) et les envoyer dans la corbeille ne libérerait aucun espace — exactement le
//! comportement de l'outil Windows « Nettoyage de disque ». Les fichiers verrouillés sont laissés en place
//! et comptés, jamais forcés.

use std::path::{Path, PathBuf};

use async_trait::async_trait;
use directories::BaseDirs;
use wg_domain::errors::DomainError;
use wg_domain::ports::SpaceReclaimPort;
use wg_domain::toolkit::space::{
    is_safe_reclaim_root, SpaceCategory, SpaceReclaimOutcome, SpaceTarget,
};
use wg_domain::value_objects::RiskLevel;

use crate::directory_size::measure_tree;
use crate::platform;

/// Ce qui est supprimé à l'intérieur d'une racine : tout son contenu, ou seulement les fichiers de
/// premier niveau dont le nom commence par l'un des préfixes (caches de miniatures de l'Explorateur, qui
/// cohabitent avec d'autres fichiers à conserver).
#[derive(Debug, Clone, Copy)]
pub enum Content {
    Everything,
    FilesWithPrefixes(&'static [&'static str]),
}

#[derive(Debug, Clone)]
pub enum TargetKind {
    Folders {
        roots: Vec<PathBuf>,
        content: Content,
    },
    RecycleBin,
}

#[derive(Debug, Clone)]
pub struct TargetSpec {
    pub id: &'static str,
    pub category: SpaceCategory,
    pub label: &'static str,
    pub description: &'static str,
    pub requires_admin: bool,
    pub risk: RiskLevel,
    pub kind: TargetKind,
    /// Service Windows arrêté pendant le vidage puis relancé (Windows Update garde son cache ouvert).
    pub paused_service: Option<&'static str>,
}

impl TargetSpec {
    pub fn folders(
        id: &'static str,
        category: SpaceCategory,
        label: &'static str,
        description: &'static str,
        roots: Vec<PathBuf>,
    ) -> Self {
        Self {
            id,
            category,
            label,
            description,
            requires_admin: false,
            risk: RiskLevel::Safe,
            kind: TargetKind::Folders {
                roots,
                content: Content::Everything,
            },
            paused_service: None,
        }
    }

    pub fn admin(mut self) -> Self {
        self.requires_admin = true;
        self
    }

    pub fn review(mut self) -> Self {
        self.risk = RiskLevel::ReviewRecommended;
        self
    }

    pub fn only_files_with_prefixes(mut self, prefixes: &'static [&'static str]) -> Self {
        if let TargetKind::Folders { content, .. } = &mut self.kind {
            *content = Content::FilesWithPrefixes(prefixes);
        }
        self
    }

    pub fn pausing(mut self, service: &'static str) -> Self {
        self.paused_service = Some(service);
        self
    }

    pub fn roots(&self) -> &[PathBuf] {
        match &self.kind {
            TargetKind::Folders { roots, .. } => roots,
            TargetKind::RecycleBin => &[],
        }
    }
}

/// Caches de gestionnaires de paquets : retéléchargés automatiquement au prochain build, mais ce
/// retéléchargement coûte du temps et de la bande passante — jamais pré-sélectionnés.
fn developer_caches() -> Vec<TargetSpec> {
    let Some(base) = BaseDirs::new() else {
        return Vec::new();
    };
    let home = base.home_dir();
    let cache = base.cache_dir();
    let local = base.data_local_dir();
    let npm = if cfg!(windows) {
        local.join("npm-cache")
    } else {
        home.join(".npm").join("_cacache")
    };
    let dev = |id, label, description, roots: Vec<PathBuf>| {
        TargetSpec::folders(id, SpaceCategory::DeveloperCache, label, description, roots).review()
    };
    vec![
        dev(
            "npm-cache",
            "Cache npm",
            "Paquets npm téléchargés. Retéléchargés au prochain « npm install ».",
            vec![npm],
        ),
        dev(
            "yarn-cache",
            "Cache Yarn",
            "Paquets Yarn téléchargés.",
            vec![local.join("Yarn").join("Cache"), cache.join("yarn")],
        ),
        dev(
            "pnpm-store",
            "Magasin pnpm",
            "Magasin de paquets partagé de pnpm.",
            vec![
                local.join("pnpm").join("store"),
                home.join(".local/share/pnpm/store"),
            ],
        ),
        dev(
            "gradle-cache",
            "Cache Gradle",
            "Dépendances et distributions Gradle téléchargées.",
            vec![home.join(".gradle").join("caches")],
        ),
        dev(
            "maven-repository",
            "Dépôt Maven local",
            "Dépendances Maven téléchargées (~/.m2/repository).",
            vec![home.join(".m2").join("repository")],
        ),
        dev(
            "nuget-cache",
            "Cache NuGet",
            "Paquets .NET restaurés par « dotnet restore ».",
            vec![
                home.join(".nuget").join("packages"),
                local.join("NuGet").join("v3-cache"),
            ],
        ),
        dev(
            "pip-cache",
            "Cache pip",
            "Paquets Python téléchargés.",
            vec![local.join("pip").join("Cache"), cache.join("pip")],
        ),
        dev(
            "cargo-cache",
            "Cache Cargo",
            "Archives et sources des crates téléchargées (~/.cargo/registry).",
            vec![
                home.join(".cargo/registry/cache"),
                home.join(".cargo/registry/src"),
            ],
        ),
        dev(
            "go-build-cache",
            "Cache de compilation Go",
            "Objets compilés par « go build ».",
            vec![local.join("go-build"), cache.join("go-build")],
        ),
        dev(
            "playwright-browsers",
            "Navigateurs Playwright",
            "Navigateurs de test téléchargés par Playwright.",
            vec![local.join("ms-playwright"), cache.join("ms-playwright")],
        ),
    ]
}

pub fn catalog(include_developer_caches: bool) -> Vec<TargetSpec> {
    let mut targets = platform::space_targets();
    if include_developer_caches {
        targets.extend(developer_caches());
    }
    for target in &mut targets {
        if let TargetKind::Folders { roots, .. } = &mut target.kind {
            roots.sort();
            roots.dedup();
            roots.retain(|root| is_safe_reclaim_root(root));
        }
    }
    targets
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Totals {
    pub bytes: u64,
    pub files: u64,
}

fn prefixed_files(root: &Path, prefixes: &[&str]) -> impl Iterator<Item = (PathBuf, u64)> {
    std::fs::read_dir(root)
        .into_iter()
        .flatten()
        .filter_map(Result::ok)
        .filter(|entry| {
            let name = entry.file_name();
            let name = name.to_string_lossy();
            prefixes.iter().any(|prefix| name.starts_with(prefix))
        })
        .filter_map(|entry| {
            let metadata = entry.metadata().ok()?;
            metadata.is_file().then(|| (entry.path(), metadata.len()))
        })
        .collect::<Vec<_>>()
        .into_iter()
}

pub fn measure(spec: &TargetSpec) -> Totals {
    match &spec.kind {
        TargetKind::RecycleBin => platform::recycle_bin_totals().unwrap_or_default(),
        TargetKind::Folders { roots, content } => {
            roots.iter().fold(Totals::default(), |acc, root| {
                let totals =
                    match content {
                        Content::Everything => {
                            let tree = measure_tree(root);
                            Totals {
                                bytes: tree.bytes,
                                files: tree.files,
                            }
                        }
                        Content::FilesWithPrefixes(prefixes) => prefixed_files(root, prefixes)
                            .fold(Totals::default(), |sum, (_, size)| Totals {
                                bytes: sum.bytes + size,
                                files: sum.files + 1,
                            }),
                    };
                Totals {
                    bytes: acc.bytes + totals.bytes,
                    files: acc.files + totals.files,
                }
            })
        }
    }
}

fn to_target(spec: &TargetSpec) -> SpaceTarget {
    let totals = measure(spec);
    SpaceTarget {
        id: spec.id.to_string(),
        category: spec.category,
        label: spec.label.to_string(),
        description: spec.description.to_string(),
        paths: spec.roots().to_vec(),
        size_bytes: totals.bytes,
        file_count: totals.files,
        requires_admin: spec.requires_admin,
        risk: spec.risk,
    }
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct PurgeStats {
    pub freed: u64,
    pub deleted: u64,
    pub skipped: u64,
}

fn remove_file_tolerant(path: &Path) -> std::io::Result<()> {
    match std::fs::remove_file(path) {
        Err(error) if error.kind() == std::io::ErrorKind::PermissionDenied => {
            // Fichier en lecture seule (fréquent dans les caches npm/NuGet) : on lève l'attribut une fois.
            let mut permissions = std::fs::metadata(path)?.permissions();
            #[allow(clippy::permissions_set_readonly_false)]
            permissions.set_readonly(false);
            std::fs::set_permissions(path, permissions)?;
            std::fs::remove_file(path)
        }
        other => other,
    }
}

/// Supprime `path` sans jamais suivre un lien symbolique ou une jonction : le lien est retiré, sa cible
/// reste intacte.
fn purge_path(path: &Path, stats: &mut PurgeStats) {
    let Ok(metadata) = std::fs::symlink_metadata(path) else {
        stats.skipped += 1;
        return;
    };
    if metadata.file_type().is_symlink() || is_junction(&metadata) {
        let removed = std::fs::remove_dir(path).or_else(|_| std::fs::remove_file(path));
        if removed.is_err() {
            stats.skipped += 1;
        }
        return;
    }
    if metadata.is_dir() {
        if let Ok(children) = std::fs::read_dir(path) {
            for child in children.filter_map(Result::ok) {
                purge_path(&child.path(), stats);
            }
        }
        let _ = std::fs::remove_dir(path);
        return;
    }
    match remove_file_tolerant(path) {
        Ok(()) => {
            stats.freed += metadata.len();
            stats.deleted += 1;
        }
        Err(_) => stats.skipped += 1,
    }
}

#[cfg(windows)]
fn is_junction(metadata: &std::fs::Metadata) -> bool {
    use std::os::windows::fs::MetadataExt;
    const FILE_ATTRIBUTE_REPARSE_POINT: u32 = 0x400;
    metadata.file_attributes() & FILE_ATTRIBUTE_REPARSE_POINT != 0
}

#[cfg(not(windows))]
fn is_junction(_metadata: &std::fs::Metadata) -> bool {
    false
}

/// Vide le contenu de `root` (jamais `root` lui-même, que des programmes s'attendent à trouver).
pub fn purge_contents(root: &Path, content: Content) -> PurgeStats {
    let mut stats = PurgeStats::default();
    if !is_safe_reclaim_root(root) {
        return stats;
    }
    match content {
        Content::Everything => {
            if let Ok(children) = std::fs::read_dir(root) {
                for child in children.filter_map(Result::ok) {
                    purge_path(&child.path(), &mut stats);
                }
            }
        }
        Content::FilesWithPrefixes(prefixes) => {
            for (path, size) in prefixed_files(root, prefixes) {
                match remove_file_tolerant(&path) {
                    Ok(()) => {
                        stats.freed += size;
                        stats.deleted += 1;
                    }
                    Err(_) => stats.skipped += 1,
                }
            }
        }
    }
    stats
}

fn reclaim_in_process(spec: &TargetSpec) -> SpaceReclaimOutcome {
    if let TargetKind::RecycleBin = spec.kind {
        let before = measure(spec);
        return match platform::empty_recycle_bin() {
            Ok(()) => outcome(spec, before.bytes, before.files, 0, true, None),
            Err(error) => outcome(spec, 0, 0, before.files, false, Some(error.to_string())),
        };
    }
    let TargetKind::Folders { roots, content } = &spec.kind else {
        return outcome(spec, 0, 0, 0, false, None);
    };
    let stats = roots.iter().fold(PurgeStats::default(), |acc, root| {
        let stats = purge_contents(root, *content);
        PurgeStats {
            freed: acc.freed + stats.freed,
            deleted: acc.deleted + stats.deleted,
            skipped: acc.skipped + stats.skipped,
        }
    });
    outcome(spec, stats.freed, stats.deleted, stats.skipped, true, None)
}

fn outcome(
    spec: &TargetSpec,
    freed_bytes: u64,
    deleted_files: u64,
    skipped_files: u64,
    success: bool,
    message: Option<String>,
) -> SpaceReclaimOutcome {
    SpaceReclaimOutcome {
        target_id: spec.id.to_string(),
        freed_bytes,
        deleted_files,
        skipped_files,
        success,
        message,
    }
}

/// Cibles administrateur : mesure avant, un seul lot élevé, mesure après.
fn reclaim_elevated(specs: &[&TargetSpec]) -> Vec<SpaceReclaimOutcome> {
    let before: Vec<Totals> = specs.iter().map(|spec| measure(spec)).collect();
    match platform::purge_elevated(specs) {
        Ok(()) => specs
            .iter()
            .zip(before)
            .map(|(spec, before)| {
                let after = measure(spec);
                outcome(
                    spec,
                    before.bytes.saturating_sub(after.bytes),
                    before.files.saturating_sub(after.files),
                    after.files,
                    true,
                    None,
                )
            })
            .collect(),
        Err(error) => specs
            .iter()
            .map(|spec| outcome(spec, 0, 0, 0, false, Some(error.to_string())))
            .collect(),
    }
}

pub fn reclaim(target_ids: &[String]) -> Result<Vec<SpaceReclaimOutcome>, DomainError> {
    let all = catalog(true);
    let mut specs = Vec::with_capacity(target_ids.len());
    for id in target_ids {
        let spec = all
            .iter()
            .find(|spec| spec.id == id)
            .ok_or_else(|| DomainError::UnknownItem { id: id.clone() })?;
        specs.push(spec);
    }

    let (admin, user): (Vec<&TargetSpec>, Vec<&TargetSpec>) =
        specs.into_iter().partition(|spec| spec.requires_admin);
    let mut outcomes: Vec<SpaceReclaimOutcome> = user.into_iter().map(reclaim_in_process).collect();
    if !admin.is_empty() {
        outcomes.extend(reclaim_elevated(&admin));
    }
    Ok(outcomes)
}

pub struct NativeSpaceReclaimer;

#[async_trait]
impl SpaceReclaimPort for NativeSpaceReclaimer {
    async fn measure(
        &self,
        include_developer_caches: bool,
    ) -> Result<Vec<SpaceTarget>, DomainError> {
        tokio::task::spawn_blocking(move || {
            catalog(include_developer_caches)
                .iter()
                .map(to_target)
                .collect()
        })
        .await
        .map_err(|error| DomainError::Unexpected(error.to_string()))
    }

    async fn reclaim(
        &self,
        target_ids: &[String],
    ) -> Result<Vec<SpaceReclaimOutcome>, DomainError> {
        let target_ids = target_ids.to_vec();
        tokio::task::spawn_blocking(move || reclaim(&target_ids))
            .await
            .map_err(|error| DomainError::Unexpected(error.to_string()))?
    }
}

#[cfg(test)]
mod tests {
    use std::fs;

    use super::*;

    fn deep_temp() -> tempfile::TempDir {
        tempfile::tempdir().unwrap()
    }

    #[test]
    fn purge_empties_the_root_but_keeps_it() {
        let dir = deep_temp();
        let root = dir.path().join("cache");
        fs::create_dir_all(root.join("a/b")).unwrap();
        fs::write(root.join("a/b/f.bin"), vec![0_u8; 100]).unwrap();
        fs::write(root.join("g.bin"), vec![0_u8; 50]).unwrap();

        let stats = purge_contents(&root, Content::Everything);

        assert_eq!(stats.freed, 150);
        assert_eq!(stats.deleted, 2);
        assert!(root.exists());
        assert_eq!(fs::read_dir(&root).unwrap().count(), 0);
    }

    #[test]
    fn read_only_files_are_deleted() {
        let dir = deep_temp();
        let root = dir.path().join("cache");
        fs::create_dir_all(&root).unwrap();
        let file = root.join("ro.bin");
        fs::write(&file, b"x").unwrap();
        let mut permissions = fs::metadata(&file).unwrap().permissions();
        permissions.set_readonly(true);
        fs::set_permissions(&file, permissions).unwrap();

        assert_eq!(purge_contents(&root, Content::Everything).deleted, 1);
        assert!(!file.exists());
    }

    #[test]
    fn prefix_mode_only_touches_matching_top_level_files() {
        let dir = deep_temp();
        let root = dir.path().join("explorer");
        fs::create_dir_all(root.join("thumbcache_dir")).unwrap();
        fs::write(root.join("thumbcache_256.db"), vec![0_u8; 10]).unwrap();
        fs::write(root.join("keep.db"), vec![0_u8; 10]).unwrap();

        let stats = purge_contents(&root, Content::FilesWithPrefixes(&["thumbcache_"]));

        assert_eq!(stats.deleted, 1);
        assert!(root.join("keep.db").exists());
        assert!(root.join("thumbcache_dir").exists());
    }

    #[test]
    fn shallow_roots_are_never_purged() {
        let stats = purge_contents(Path::new("/"), Content::Everything);
        assert_eq!(stats, PurgeStats::default());
    }

    #[test]
    fn unknown_targets_are_refused_before_anything_is_deleted() {
        assert!(matches!(
            reclaim(&["../../Windows".to_string()]),
            Err(DomainError::UnknownItem { .. })
        ));
    }

    #[test]
    fn catalog_ids_are_unique() {
        let targets = catalog(true);
        let mut ids: Vec<&str> = targets.iter().map(|target| target.id).collect();
        ids.sort_unstable();
        let total = ids.len();
        ids.dedup();
        assert_eq!(total, ids.len());
    }
}
