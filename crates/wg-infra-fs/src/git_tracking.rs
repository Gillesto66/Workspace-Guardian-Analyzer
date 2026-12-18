//! Adaptateur Git de `VersionControlPort` (docs/adr/0019) : `git ls-files` sur chaque dépôt concerné,
//! lu en flux. Le binaire Git est préféré à une lecture directe de `.git/index`, dont le format a
//! plusieurs versions (index scindé, clairsemé, préfixes compressés) qu'une erreur de lecture ferait
//! passer pour « non suivi ».

use std::collections::HashMap;
use std::io::{BufRead, BufReader};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

use async_trait::async_trait;
use rayon::prelude::*;

use wg_domain::errors::DomainError;
use wg_domain::ports::{TrackingStatus, VersionControlPort};

#[derive(Debug, Default, Clone, Copy)]
pub struct GitTrackingInspector;

#[async_trait]
impl VersionControlPort for GitTrackingInspector {
    async fn tracking_status(&self, paths: &[PathBuf]) -> Result<Vec<TrackingStatus>, DomainError> {
        let paths = paths.to_vec();
        tokio::task::spawn_blocking(move || inspect(&paths))
            .await
            .map_err(|error| DomainError::Unexpected(error.to_string()))
    }
}

/// Chemins demandés dans un dépôt : clé de chemin relative à la racine → indices dans la requête.
type RequestedPaths = HashMap<Vec<u8>, Vec<usize>>;

fn inspect(paths: &[PathBuf]) -> Vec<TrackingStatus> {
    let mut statuses = vec![TrackingStatus::NotTracked; paths.len()];
    let mut repositories: HashMap<PathBuf, RequestedPaths> = HashMap::new();
    let mut known_roots: HashMap<PathBuf, Option<PathBuf>> = HashMap::new();

    for (index, path) in paths.iter().enumerate() {
        let Ok(absolute) = std::path::absolute(path) else {
            statuses[index] = TrackingStatus::Unknown;
            continue;
        };
        // Le dépôt qui contient le candidat, et le candidat lui-même s'il est un dépôt à part entière
        // (`dist/` cloné depuis une branche de publication).
        let enclosing = absolute
            .parent()
            .and_then(|parent| enclosing_repository(parent, &mut known_roots));
        let nested = absolute.join(".git").exists().then(|| absolute.clone());
        for root in enclosing.into_iter().chain(nested) {
            let Some(key) = path_key(&absolute, &root) else {
                statuses[index] = TrackingStatus::Unknown;
                continue;
            };
            repositories
                .entry(root)
                .or_default()
                .entry(key)
                .or_default()
                .push(index);
        }
    }

    let findings: Vec<(usize, TrackingStatus)> = repositories
        .par_iter()
        .flat_map_iter(|(root, requested)| inspect_repository(root, requested))
        .collect();
    for (index, status) in findings {
        statuses[index] = combine(statuses[index], status);
    }
    statuses
}

fn combine(left: TrackingStatus, right: TrackingStatus) -> TrackingStatus {
    use TrackingStatus::{NotTracked, Tracked, Unknown};
    match (left, right) {
        (Tracked { files: first }, Tracked { files: second }) => Tracked {
            files: first.saturating_add(second),
        },
        (Tracked { files }, _) | (_, Tracked { files }) => Tracked { files },
        (Unknown, _) | (_, Unknown) => Unknown,
        (NotTracked, NotTracked) => NotTracked,
    }
}

/// Plus proche ancêtre portant une entrée `.git` (dossier, ou fichier pour un worktree/sous-module).
/// Chaque dossier traversé est mémorisé : des milliers de candidats voisins partagent leurs ancêtres.
fn enclosing_repository(
    directory: &Path,
    known_roots: &mut HashMap<PathBuf, Option<PathBuf>>,
) -> Option<PathBuf> {
    let mut visited = Vec::new();
    let mut found = None;
    for ancestor in directory.ancestors() {
        if let Some(known) = known_roots.get(ancestor) {
            found = known.clone();
            break;
        }
        visited.push(ancestor.to_path_buf());
        if ancestor.join(".git").exists() {
            found = Some(ancestor.to_path_buf());
            break;
        }
    }
    for ancestor in visited {
        known_roots.insert(ancestor, found.clone());
    }
    found
}

/// Chemin relatif au format de `git ls-files` (séparateur `/`). `None` si le nom n'est pas représentable
/// en UTF-8 : l'appelant le traite comme inconnu.
fn path_key(path: &Path, root: &Path) -> Option<Vec<u8>> {
    let relative = path.strip_prefix(root).ok()?.to_str()?;
    let normalized = if cfg!(windows) {
        relative.replace('\\', "/")
    } else {
        relative.to_string()
    };
    Some(fold_case(normalized.as_bytes()))
}

/// Windows et macOS ignorent la casse des chemins par défaut, l'index Git la conserve. Une
/// correspondance en trop ne fait que protéger davantage.
fn fold_case(path: &[u8]) -> Vec<u8> {
    if cfg!(any(windows, target_os = "macos")) {
        match std::str::from_utf8(path) {
            Ok(text) => text.to_lowercase().into_bytes(),
            Err(_) => path.to_ascii_lowercase(),
        }
    } else {
        path.to_vec()
    }
}

fn inspect_repository(root: &Path, requested: &RequestedPaths) -> Vec<(usize, TrackingStatus)> {
    let counts = match count_tracked_files(root, requested) {
        Ok(counts) => Some(counts),
        Err(error) => {
            tracing::warn!(repository = %root.display(), %error, "fichiers suivis illisibles");
            None
        }
    };
    let mut findings = Vec::new();
    for (key, indices) in requested {
        let status = match &counts {
            None => TrackingStatus::Unknown,
            Some(counts) => match counts.get(key.as_slice()) {
                Some(&files) => TrackingStatus::Tracked { files },
                None => TrackingStatus::NotTracked,
            },
        };
        findings.extend(indices.iter().map(|&index| (index, status)));
    }
    findings
}

fn count_tracked_files<'a>(
    root: &Path,
    requested: &'a RequestedPaths,
) -> std::io::Result<HashMap<&'a [u8], u64>> {
    let mut child = git_command(root)
        .args(["ls-files", "-z", "--cached"])
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()?;

    let mut counts: HashMap<&[u8], u64> = HashMap::new();
    if let Some(output) = child.stdout.take() {
        let mut reader = BufReader::with_capacity(64 * 1024, output);
        let mut entry = Vec::new();
        loop {
            entry.clear();
            if reader.read_until(0, &mut entry)? == 0 {
                break;
            }
            if entry.last() == Some(&0) {
                entry.pop();
            }
            let tracked = fold_case(&entry);
            for prefix in path_prefixes(&tracked) {
                if let Some((key, _)) = requested.get_key_value(prefix) {
                    *counts.entry(key.as_slice()).or_default() += 1;
                }
            }
        }
    }

    let status = child.wait()?;
    if status.success() {
        Ok(counts)
    } else {
        Err(std::io::Error::other(format!(
            "git ls-files a échoué ({status})"
        )))
    }
}

/// `a/b/c` → chaîne vide, `a`, `a/b`, `a/b/c` : la racine, chaque dossier parent, puis le fichier.
fn path_prefixes(path: &[u8]) -> impl Iterator<Item = &[u8]> {
    let parents = path
        .iter()
        .enumerate()
        .filter(|(_, byte)| **byte == b'/')
        .map(move |(position, _)| &path[..position]);
    std::iter::once(&path[..0])
        .chain(parents)
        .chain(std::iter::once(path))
}

/// `core.fsmonitor` peut désigner un programme lancé par Git : neutralisé, un dépôt analysé ne doit rien
/// pouvoir exécuter. Les variables `GIT_*` héritées (hook, rebase) désigneraient un autre dépôt.
fn git_command(root: &Path) -> Command {
    let mut command = Command::new("git");
    command
        .args(["-c", "core.fsmonitor=false", "-C"])
        .arg(root)
        .env_remove("GIT_DIR")
        .env_remove("GIT_WORK_TREE")
        .env_remove("GIT_INDEX_FILE");
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        command.creation_flags(CREATE_NO_WINDOW);
    }
    command
}

#[cfg(test)]
mod tests {
    use super::*;

    fn git(root: &Path, arguments: &[&str]) {
        let status = git_command(root)
            .args(["-c", "core.autocrlf=false", "-c", "core.excludesFile="])
            .args(arguments)
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status()
            .expect("git must be installed to run this test");
        assert!(status.success(), "git {arguments:?}");
    }

    fn write(root: &Path, relative: &str) {
        let path = root.join(relative);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, b"x").unwrap();
    }

    #[test]
    fn distinguishes_tracked_and_untracked_directories_of_the_same_repository() {
        let repository = tempfile::tempdir().unwrap();
        let root = repository.path();
        git(root, &["init", "-q"]);
        write(root, "api/node_modules/a/index.js");
        write(root, "api/node_modules/b.js");
        git(root, &["add", "-f", "."]);
        write(root, "web/node_modules/a.js");
        write(root, "api/node_modules_old/a.js");

        let statuses = inspect(&[
            root.join("api/node_modules"),
            root.join("web/node_modules"),
            root.join("api/node_modules_old"),
            root.join("api/node_modules/b.js"),
        ]);
        assert_eq!(
            statuses,
            vec![
                TrackingStatus::Tracked { files: 2 },
                TrackingStatus::NotTracked,
                TrackingStatus::NotTracked,
                TrackingStatus::Tracked { files: 1 },
            ]
        );
    }

    #[test]
    fn a_candidate_that_is_itself_a_repository_is_tracked() {
        let workspace = tempfile::tempdir().unwrap();
        let dist = workspace.path().join("dist");
        write(&dist, "index.html");
        git(&dist, &["init", "-q"]);
        git(&dist, &["add", "."]);
        assert_eq!(inspect(&[dist]), vec![TrackingStatus::Tracked { files: 1 }]);
    }

    #[test]
    fn an_unreadable_repository_is_unknown_never_untracked() {
        let workspace = tempfile::tempdir().unwrap();
        write(workspace.path(), ".git");
        write(workspace.path(), "node_modules/a.js");
        assert_eq!(
            inspect(&[workspace.path().join("node_modules")]),
            vec![TrackingStatus::Unknown]
        );
    }

    #[test]
    fn prefixes_cover_the_root_every_parent_and_the_file() {
        let prefixes: Vec<&[u8]> = path_prefixes(b"a/b/c").collect();
        assert_eq!(prefixes, vec![&b""[..], b"a", b"a/b", b"a/b/c"]);
    }
}
