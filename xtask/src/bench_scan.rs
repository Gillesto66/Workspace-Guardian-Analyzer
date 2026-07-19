//! `xtask bench-scan` (docs/06-roadmap.md Phase 1/7) : exécute un scan complet sur un ou plusieurs presets
//! synthétiques (`InMemoryFileSystem`, docs/07-tests-acceptation.md §4.2), mesure durée/débit/pic mémoire
//! best-effort, et compare chaque preset au dernier point enregistré dans l'historique
//! `perf/baselines/<os>.json`. Un preset sans historique préalable devient son premier point ; une
//! régression au-delà du seuil fait échouer la commande, sauf `--update-baseline` explicite.
//!
//! Note de portée sur `peak_memory_bytes` : cette mesure porte sur le **processus entier**, qui inclut
//! l'arbre synthétique lui-même matérialisé en `HashMap` par `InMemoryFileSystem` (proportionnel au
//! nombre d'entrées par construction, puisque c'est un double simulant un disque de plusieurs To sans
//! disque réel — docs/02-architecture.md §4.6). Elle ne mesure donc pas isolément l'empreinte du moteur
//! de scan/agrégation (qui, elle, reste bornée : `ScanAggregator` ne conserve que des scalaires et un
//! Top-N borné, voir `wg-domain::services::aggregation`) — voir `--dhat` et perf/README.md pour une mesure
//! honnête de cette empreinte-là, et la distinction entre les deux n'est pas qu'une nuance cosmétique :
//! un seuil de régression appliqué à `peak_memory_bytes` ne peut porter que sur CE preset comparé à
//! lui-même, jamais sur une revendication "mémoire plate quel que soit le nombre de fichiers".
//!
//! Historique append-only : chaque exécution ajoute un point (`recorded_at`), jamais n'écrase les
//! précédents — c'est la seule façon de faire grandir un historique de plusieurs exécutions significatives
//! au fil du développement (docs/06-roadmap.md Phase 7). Le premier baseline jamais écrit (Phase 1, preset
//! `large`, format objet unique) est conservé tel quel comme premier élément lors de la migration
//! automatique vers ce format — voir perf/README.md "Historique rétroactif" pour le disclosure honnête sur
//! ce que cet historique peut et ne peut pas prouver rétroactivement.

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, Instant};

use anyhow::{Context, Result};
use async_trait::async_trait;
use chrono::{DateTime, Utc};
use clap::Args as ClapArgs;
use serde::{Deserialize, Serialize};
use wg_domain::entities::{ScanOptions, ScanStats};
use wg_domain::events::ScanEvent;
use wg_domain::ports::{FileSystemPort, ScanEventSink};
use wg_domain::{CancellationToken, DomainError};
use wg_testkit::{fixture_presets, synthetic_tree};

/// Régression de durée tolérée avant échec (docs/07-tests-acceptation.md §4.3).
const REGRESSION_THRESHOLD: f64 = 0.10;

#[derive(ClapArgs)]
pub struct Args {
    /// Preset(s) à exécuter, séparés par des virgules (ex. `small,medium,large`). Un seul nom reste
    /// valide (comportement historique préservé).
    #[arg(long)]
    pub preset: String,

    /// Accepte le(s) résultat(s) courant(s) comme nouveau(x) point(s) d'historique, même en cas de
    /// régression. N'écrase jamais l'historique existant : ajoute toujours, ne remplace jamais
    /// (perf/README.md).
    #[arg(long, default_value_t = false)]
    pub update_baseline: bool,

    /// Latence artificielle par entrée visitée (readdir/stat simulés), pour valider la concurrence et la
    /// réactivité du moteur indépendamment de la vitesse d'un disque réel
    /// (docs/07-tests-acceptation.md §4.2) — pertinent à échelle `small`/`medium` uniquement ; à
    /// `large`/`xlarge`, quelques dizaines de ms par entrée représenteraient des heures d'exécution.
    #[arg(long)]
    pub network_latency_micros: Option<u64>,

    /// Active le profilage mémoire `dhat` (docs/06-roadmap.md Phase 7). Nécessite un binaire compilé avec
    /// `--features dhat-heap` (l'allocateur global doit être choisi à la compilation) ; produit
    /// `dhat-heap.json` dans le répertoire courant, à inspecter via https://nnethercote.github.io/dh_view/.
    #[arg(long, default_value_t = false)]
    pub dhat: bool,

    /// Active la détection de doublons par contenu (Phase 11, docs/adr/0010) pour ce run, avec le seuil de
    /// taille minimal donné en Mio — désactivée par défaut, comme en production (`RuleSet::default()`).
    /// Permet de mesurer explicitement le coût CPU de cette détection par rapport à la baseline sans
    /// déduplication (perf/README.md), jamais un estimateur : comme `--dhat`, un run avec ce flag n'alimente
    /// jamais `perf/baselines/*.json` (la détection est un coût opt-in, pas une caractéristique du moteur
    /// que la baseline de régression doit surveiller).
    #[arg(long)]
    pub dedup_min_size_mb: Option<u64>,
}

#[derive(Debug, Serialize, Deserialize, Clone)]
struct BenchmarkResult {
    preset: String,
    entries_scanned: u64,
    duration_ms: f64,
    entries_per_second: f64,
    peak_memory_bytes: Option<u64>,
    recorded_at: DateTime<Utc>,
}

/// Format hérité de la Phase 1 (avant l'historique append-only de la Phase 7) : un unique objet, sans
/// horodatage. Conservé uniquement pour migrer `perf/baselines/windows-latest.json` sans jeter son seul
/// point de données réel.
#[derive(Debug, Deserialize)]
struct LegacySingleBaseline {
    preset: String,
    entries_scanned: u64,
    duration_ms: f64,
    entries_per_second: f64,
    peak_memory_bytes: Option<u64>,
}

pub fn run(args: Args) -> Result<()> {
    if args.dhat && !cfg!(feature = "dhat-heap") {
        anyhow::bail!(
            "--dhat nécessite un binaire compilé avec le profilage mémoire activé : \
             cargo run -p xtask --features dhat-heap -- bench-scan --preset <preset> --dhat"
        );
    }

    #[cfg(feature = "dhat-heap")]
    let _profiler = args.dhat.then(dhat::Profiler::new_heap);

    let preset_names: Vec<&str> = args
        .preset
        .split(',')
        .map(str::trim)
        .filter(|name| !name.is_empty())
        .collect();
    anyhow::ensure!(!preset_names.is_empty(), "aucun preset fourni");

    let baseline_path = baseline_path()?;
    let mut history = read_history(&baseline_path)?;

    for preset_name in preset_names {
        let preset = fixture_presets::by_name(preset_name)
            .with_context(|| format!("preset inconnu : '{preset_name}'"))?;
        let spec = preset.spec("root");

        let runtime = tokio::runtime::Runtime::new().context("création du runtime Tokio")?;
        let (stats, duration) = runtime.block_on(run_scan(
            &spec,
            args.network_latency_micros,
            args.dedup_min_size_mb,
        ))?;

        let entries_scanned = stats.files_scanned + stats.directories_scanned;
        let duration_ms = duration.as_secs_f64() * 1000.0;
        let entries_per_second = if duration.as_secs_f64() > 0.0 {
            entries_scanned as f64 / duration.as_secs_f64()
        } else {
            entries_scanned as f64
        };

        let result = BenchmarkResult {
            preset: preset.name.to_string(),
            entries_scanned,
            duration_ms,
            entries_per_second,
            peak_memory_bytes: peak_memory_bytes(),
            recorded_at: Utc::now(),
        };

        println!(
            "bench-scan : preset '{}' — {} entrées en {:.1} ms ({:.0} entrées/s){}",
            result.preset,
            result.entries_scanned,
            result.duration_ms,
            result.entries_per_second,
            result
                .peak_memory_bytes
                .map(|bytes| format!(", pic mémoire ~{:.1} Mo", bytes as f64 / (1024.0 * 1024.0)))
                .unwrap_or_else(|| ", pic mémoire non mesuré sur cet OS".to_string())
        );

        // Un run `--dhat` est instrumenté (chaque allocation est interceptée) et donc mesurablement plus
        // lent qu'un run normal : le comparer à l'historique de durée non-instrumenté produirait une fausse
        // régression, et l'y ajouter polluerait cet historique d'un point qui n'est pas comparable aux
        // autres. `--dhat` ne sert qu'à produire `dhat-heap.json`, jamais à alimenter perf/baselines/*.json.
        if !args.dhat && args.dedup_min_size_mb.is_none() {
            compare_and_append_one(&mut history, result, args.update_baseline)?;
            write_history(&baseline_path, &history)?;
        }
    }

    if args.dhat {
        println!("bench-scan : profil mémoire dhat écrit dans dhat-heap.json");
    }

    Ok(())
}

async fn run_scan(
    spec: &synthetic_tree::SyntheticTreeSpec,
    network_latency_micros: Option<u64>,
    dedup_min_size_mb: Option<u64>,
) -> Result<(ScanStats, std::time::Duration)> {
    let mut fs = synthetic_tree::build_in_memory(spec);
    if let Some(micros) = network_latency_micros {
        fs = fs.with_latency(Duration::from_micros(micros));
    }
    let stats_holder: Arc<std::sync::Mutex<ScanStats>> =
        Arc::new(std::sync::Mutex::new(ScanStats::default()));

    // Baseline inchangée (`RuleSet::default()`, déduplication désactivée) sauf activation explicite via
    // `--dedup-min-size-mb` — jamais un run par défaut n'active silencieusement ce coût supplémentaire
    // (docs/adr/0010).
    let mut rule_set = wg_domain::rules::RuleSet::default();
    if let Some(min_size_mb) = dedup_min_size_mb {
        rule_set.heuristics.duplicate_detection = wg_domain::rules::DuplicateDetectionConfig {
            enabled: true,
            min_size_bytes: wg_domain::value_objects::FileSize::bytes(min_size_mb * 1024 * 1024),
        };
    }

    let started = Instant::now();
    fs.scan(
        std::slice::from_ref(&spec.root),
        &rule_set,
        &ScanOptions::default(),
        CancellationToken::new(),
        Arc::new(StatsSink(stats_holder.clone())),
    )
    .await
    .map_err(|error| anyhow::anyhow!("échec du scan de benchmark : {error}"))?;
    let duration = started.elapsed();

    let stats = stats_holder
        .lock()
        .expect("mutex de stats empoisonné")
        .clone();
    Ok((stats, duration))
}

struct StatsSink(Arc<std::sync::Mutex<ScanStats>>);

#[async_trait]
impl ScanEventSink for StatsSink {
    async fn send(&self, event: ScanEvent) -> Result<(), DomainError> {
        if let ScanEvent::Completed(stats) = event {
            *self.0.lock().expect("mutex de stats empoisonné") = stats;
        }
        Ok(())
    }
}

/// Compare le résultat courant au dernier point d'historique du même preset (s'il existe) puis l'ajoute —
/// ne remplace ni ne supprime jamais une entrée existante, seule façon honnête de faire grandir un
/// historique de plusieurs exécutions significatives (docs/06-roadmap.md Phase 7).
fn compare_and_append_one(
    history: &mut Vec<BenchmarkResult>,
    result: BenchmarkResult,
    force_update: bool,
) -> Result<()> {
    let previous = history
        .iter()
        .rev()
        .find(|entry| entry.preset == result.preset)
        .cloned();

    let Some(previous) = previous else {
        println!(
            "bench-scan : aucun point d'historique existant pour '{}' — premier point enregistré",
            result.preset
        );
        history.push(result);
        return Ok(());
    };

    let regression = (result.duration_ms - previous.duration_ms) / previous.duration_ms;
    println!(
        "bench-scan : dernier point '{}' {:.1} ms, actuel {:.1} ms ({:+.1} %)",
        result.preset,
        previous.duration_ms,
        result.duration_ms,
        regression * 100.0
    );

    if force_update {
        println!(
            "bench-scan : nouveau point d'historique accepté explicitement (--update-baseline)."
        );
        history.push(result);
        return Ok(());
    }

    if regression > REGRESSION_THRESHOLD {
        anyhow::bail!(
            "bench-scan : régression de {:.1} % au-delà du seuil de {:.0} % pour '{}' — voir \
             perf/README.md pour ajouter un nouveau point d'historique assumé via une PR dédiée si la \
             régression est volontaire",
            regression * 100.0,
            REGRESSION_THRESHOLD * 100.0,
            result.preset
        );
    }

    history.push(result);
    Ok(())
}

fn read_history(path: &Path) -> Result<Vec<BenchmarkResult>> {
    if !path.exists() {
        return Ok(Vec::new());
    }
    let contents =
        std::fs::read_to_string(path).with_context(|| format!("lecture de {}", path.display()))?;

    if let Ok(history) = serde_json::from_str::<Vec<BenchmarkResult>>(&contents) {
        return Ok(history);
    }

    let legacy: LegacySingleBaseline = serde_json::from_str(&contents).with_context(|| {
        format!(
            "parsing de {} (ni historique append-only, ni ancien format à objet unique)",
            path.display()
        )
    })?;

    println!(
        "bench-scan : migration de {} vers le format d'historique append-only (le point existant est \
         conservé comme premier élément, jamais jeté)",
        path.display()
    );

    Ok(vec![BenchmarkResult {
        preset: legacy.preset,
        entries_scanned: legacy.entries_scanned,
        duration_ms: legacy.duration_ms,
        entries_per_second: legacy.entries_per_second,
        peak_memory_bytes: legacy.peak_memory_bytes,
        // Date non connue pour ce point antérieur à la Phase 7 (l'ancien format ne la portait pas) —
        // horodaté au moment de la migration plutôt qu'inventé, voir perf/README.md "Historique
        // rétroactif" pour la portée exacte de ce que cet historique peut prouver.
        recorded_at: Utc::now(),
    }])
}

fn write_history(path: &Path, history: &[BenchmarkResult]) -> Result<()> {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)?;
    }
    let json = serde_json::to_string_pretty(history)?;
    std::fs::write(path, json).with_context(|| format!("écriture de {}", path.display()))
}

fn baseline_path() -> Result<PathBuf> {
    let workspace_root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .map(Path::to_path_buf)
        .context("xtask devrait avoir un répertoire parent (racine du workspace)")?;

    let os_name = if cfg!(target_os = "windows") {
        "windows-latest"
    } else if cfg!(target_os = "macos") {
        "macos-latest"
    } else {
        "ubuntu-latest"
    };

    Ok(workspace_root
        .join("perf")
        .join("baselines")
        .join(format!("{os_name}.json")))
}

#[cfg(target_os = "windows")]
fn peak_memory_bytes() -> Option<u64> {
    use windows_sys::Win32::System::ProcessStatus::{
        GetProcessMemoryInfo, PROCESS_MEMORY_COUNTERS,
    };
    use windows_sys::Win32::System::Threading::GetCurrentProcess;

    unsafe {
        let mut counters: PROCESS_MEMORY_COUNTERS = std::mem::zeroed();
        let size = std::mem::size_of::<PROCESS_MEMORY_COUNTERS>() as u32;
        if GetProcessMemoryInfo(GetCurrentProcess(), &mut counters, size) != 0 {
            Some(counters.PeakWorkingSetSize as u64)
        } else {
            None
        }
    }
}

#[cfg(target_os = "linux")]
fn peak_memory_bytes() -> Option<u64> {
    let status = std::fs::read_to_string("/proc/self/status").ok()?;
    status.lines().find_map(|line| {
        let rest = line.strip_prefix("VmHWM:")?;
        let kilobytes: u64 = rest.trim().trim_end_matches(" kB").trim().parse().ok()?;
        Some(kilobytes * 1024)
    })
}

#[cfg(not(any(target_os = "windows", target_os = "linux")))]
fn peak_memory_bytes() -> Option<u64> {
    // macOS : nécessiterait `task_info`/`libc` supplémentaire — non implémenté, best-effort documenté
    // (docs/07-tests-acceptation.md §4.3 : profilage mémoire complet différé à la Phase 7, voir --dhat
    // pour une mesure portable de l'empreinte allouée qui, elle, fonctionne sur les 3 OS).
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample(preset: &str, duration_ms: f64) -> BenchmarkResult {
        BenchmarkResult {
            preset: preset.to_string(),
            entries_scanned: 1000,
            duration_ms,
            entries_per_second: 1000.0 / (duration_ms / 1000.0),
            peak_memory_bytes: Some(1024),
            recorded_at: Utc::now(),
        }
    }

    #[test]
    fn a_preset_with_no_prior_history_becomes_its_first_point() {
        let mut history = Vec::new();
        compare_and_append_one(&mut history, sample("small", 100.0), false)
            .expect("first point must always be accepted");
        assert_eq!(history.len(), 1);
    }

    #[test]
    fn appending_never_overwrites_earlier_points() {
        let mut history = vec![sample("small", 100.0)];
        compare_and_append_one(&mut history, sample("small", 101.0), false)
            .expect("a non-regressing point must be accepted");
        assert_eq!(
            history.len(),
            2,
            "history must grow, never shrink or overwrite"
        );
    }

    #[test]
    fn a_regression_beyond_the_threshold_is_rejected_without_being_recorded() {
        let mut history = vec![sample("small", 100.0)];
        let result = compare_and_append_one(&mut history, sample("small", 200.0), false);
        assert!(result.is_err());
        assert_eq!(
            history.len(),
            1,
            "a rejected regression must not be appended"
        );
    }

    #[test]
    fn force_update_accepts_a_regression_and_records_it() {
        let mut history = vec![sample("small", 100.0)];
        compare_and_append_one(&mut history, sample("small", 200.0), true)
            .expect("--update-baseline must accept even a regression");
        assert_eq!(history.len(), 2);
    }

    #[test]
    fn comparison_only_considers_the_most_recent_point_of_the_same_preset() {
        let mut history = vec![sample("small", 500.0), sample("small", 100.0)];
        // Comparé au dernier point (100 ms), pas au premier (500 ms) : une légère hausse à 105 ms est
        // sous le seuil de régression, alors qu'elle serait acceptée à tort si comparée au tout premier.
        compare_and_append_one(&mut history, sample("small", 105.0), false)
            .expect("comparison must use the last matching entry, not the first");
        assert_eq!(history.len(), 3);
    }

    #[test]
    fn legacy_single_object_format_migrates_into_a_one_element_history() {
        let legacy_json = r#"{
            "preset": "large",
            "entries_scanned": 988591,
            "duration_ms": 3194.6783,
            "entries_per_second": 309449.3113751078,
            "peak_memory_bytes": 833961984
        }"#;
        let dir = tempfile::tempdir().expect("tempdir");
        let path = dir.path().join("windows-latest.json");
        std::fs::write(&path, legacy_json).expect("write legacy fixture");

        let history = read_history(&path).expect("legacy format must migrate without error");
        assert_eq!(history.len(), 1);
        assert_eq!(history[0].preset, "large");
        assert_eq!(history[0].entries_scanned, 988591);
    }
}
