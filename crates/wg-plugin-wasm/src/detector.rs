//! `WasmPluginDetector` : implémentation `PluginDetectorPort` (docs/adr/0009) — Tier 2 du moteur de
//! règles. Un module WASM par plugin, compilé une fois au chargement (`wasmtime::Module`, immuable,
//! partageable entre threads), instancié à neuf pour chaque appel `detect` : aucun état ne survit d'un
//! dossier visité au suivant, aucun partage entre threads Rayon.
//!
//! Sandbox : le `Linker` ne fournit jamais aucune fonction hôte — un module invité qui importe quoi que ce
//! soit (fichier, réseau, horloge...) échoue à l'instanciation avec une erreur claire, jamais un accès
//! réel. Un trap (boucle infinie via fuel épuisé, accès mémoire hors bornes, `unreachable`) est une valeur
//! `Result::Err` normale côté hôte — wasmtime ne laisse jamais un module invité paniquer le process hôte,
//! c'est la garantie de base de ce choix de runtime.

use std::collections::HashSet;
use std::path::Path;
use std::sync::RwLock;

use wasmtime::{Config, Engine, Linker, Memory, Module, Store, StoreLimits, StoreLimitsBuilder};

use wg_domain::entities::EntryInfo;
use wg_domain::errors::DomainError;
use wg_domain::ports::{PluginDescriptor, PluginDetectorPort, PluginEcosystemMatch};
use wg_domain::services::rules_engine::touches_denylisted_component;

use crate::abi::{unpack_ptr_len, GuestMatch};
use crate::manifest;

/// Fuel maximal accordé à un seul appel `detect` : borne l'exécution d'un module buggé/malveillant (ex.
/// boucle infinie) sans jamais affecter le reste du scan. Généreux pour une détection réelle (quelques
/// milliers d'instructions), mais toujours fini (docs/adr/0009).
const FUEL_PER_CALL: u64 = 10_000_000;

/// Mémoire linéaire maximale accordée à une instance : un plugin de détection n'a besoin que d'un espace
/// de travail modeste (JSON d'entrée/sortie), jamais de gigaoctets.
const MAX_MEMORY_BYTES: usize = 64 * 1024 * 1024;

struct LoadedPlugin {
    descriptor: PluginDescriptor,
    module: Module,
}

/// État hôte du `Store` : uniquement les limites de ressources, jamais de fonction rappelable par le
/// module invité (`Linker` reste vide — voir le commentaire de module).
struct HostState {
    limits: StoreLimits,
}

pub struct WasmPluginDetector {
    engine: Engine,
    plugins: Vec<LoadedPlugin>,
    /// Identifiants activés explicitement par l'utilisateur (`AppConfig.enabled_plugins`, docs/adr/0009) —
    /// vide par défaut, Tier 2 totalement inerte tant que rien n'est activé. Mutable en mémoire
    /// (`set_enabled`) pour que l'activation depuis les Réglages prenne effet immédiatement, sans
    /// redémarrer l'application ni recompiler les modules déjà chargés.
    enabled: RwLock<HashSet<String>>,
}

impl WasmPluginDetector {
    /// Charge chaque `<nom>.wasm` d'un répertoire ayant un manifeste `<nom>.json` compagnon valide. Un
    /// plugin individuellement invalide (manifeste manquant/malformé, module WASM malformé, exports requis
    /// absents) est ignoré avec un avertissement — il ne bloque jamais le chargement des autres, même
    /// principe de tolérance que `wg-infra-rules::yaml_loader` pour les règles utilisateur. Un répertoire
    /// absent signifie "aucun plugin", jamais une erreur.
    pub fn load_from_dir(
        dir: &Path,
        enabled_ids: impl IntoIterator<Item = String>,
    ) -> Result<Self, DomainError> {
        let engine = build_sandboxed_engine()?;
        let mut plugins = Vec::new();

        if dir.is_dir() {
            let read_dir = std::fs::read_dir(dir).map_err(|error| DomainError::Io {
                path: dir.to_path_buf(),
                message: error.to_string(),
            })?;

            for entry in read_dir.filter_map(|entry| entry.ok()) {
                let path = entry.path();
                if path.extension().and_then(|ext| ext.to_str()) != Some("wasm") {
                    continue;
                }

                match load_one_plugin(&engine, &path) {
                    Ok(plugin) => plugins.push(plugin),
                    Err(error) => {
                        tracing::warn!(path = %path.display(), %error, "plugin WASM invalide ignoré");
                    }
                }
            }
        }

        Ok(Self {
            engine,
            plugins,
            enabled: RwLock::new(enabled_ids.into_iter().collect()),
        })
    }

    fn run_plugin(
        &self,
        plugin: &LoadedPlugin,
        dir: &Path,
        entries: &[EntryInfo],
    ) -> Result<Vec<PluginEcosystemMatch>, DomainError> {
        let limits = StoreLimitsBuilder::new()
            .memory_size(MAX_MEMORY_BYTES)
            .build();
        let mut store = Store::new(&self.engine, HostState { limits });
        store.limiter(|state| &mut state.limits);
        // NOTE de session : cette ligne (nom exact de la méthode de dotation en fuel) n'a pas pu être
        // vérifiée par compilation dans cet environnement (réseau crates.io indisponible pour récupérer
        // `wasmtime`) — à confirmer contre la documentation de la version `wasmtime` réellement épinglée
        // dans Cargo.lock si `cargo build` échoue précisément ici.
        store.set_fuel(FUEL_PER_CALL).map_err(sandbox_error)?;

        // Vide à dessein : aucune fonction hôte fournie. Un module qui importe quoi que ce soit
        // (`wasi_snapshot_preview1::*`, un import maison, ...) échoue ici, jamais à l'exécution avec un
        // accès réel (docs/adr/0009, "sandbox").
        let linker: Linker<HostState> = Linker::new(&self.engine);

        let instance = linker
            .instantiate(&mut store, &plugin.module)
            .map_err(|error| {
                DomainError::Unexpected(format!(
                    "plugin '{}' : échec d'instanciation (import hors-sandbox refusé ou module invalide) : {error}",
                    plugin.descriptor.id
                ))
            })?;

        let memory = instance
            .get_memory(&mut store, "memory")
            .ok_or_else(|| missing_export_error(&plugin.descriptor.id, "memory"))?;
        let alloc_fn = instance
            .get_typed_func::<i32, i32>(&mut store, "alloc")
            .map_err(|_| missing_export_error(&plugin.descriptor.id, "alloc"))?;
        let detect_fn = instance
            .get_typed_func::<(i32, i32), i64>(&mut store, "detect")
            .map_err(|_| missing_export_error(&plugin.descriptor.id, "detect"))?;

        let input = serde_json::to_vec(entries).map_err(|error| {
            DomainError::Unexpected(format!("sérialisation des entrées : {error}"))
        })?;

        let input_ptr = alloc_fn
            .call(&mut store, input.len() as i32)
            .map_err(sandbox_error)?;
        write_guest_memory(&memory, &mut store, input_ptr, &input)?;

        let packed = detect_fn
            .call(&mut store, (input_ptr, input.len() as i32))
            .map_err(sandbox_error)?;
        let (result_ptr, result_len) = unpack_ptr_len(packed);

        let result_bytes = read_guest_memory(&memory, &store, result_ptr, result_len)?;
        let guest_matches: Vec<GuestMatch> =
            serde_json::from_slice(&result_bytes).map_err(|error| {
                DomainError::Unexpected(format!(
                    "plugin '{}' : résultat JSON invalide : {error}",
                    plugin.descriptor.id
                ))
            })?;

        Ok(guest_matches
            .into_iter()
            .map(|guest_match| PluginEcosystemMatch {
                plugin_id: plugin.descriptor.id.clone(),
                ecosystem_id: guest_match.ecosystem_id,
                root: dir.to_path_buf(),
                trigger_file: guest_match.trigger_file,
                // Même garde-fou que le Tier 1 (`services::rules_engine::build_match`) : une cible qui
                // toucherait le `HARD_DENYLIST` est retirée, jamais remontée comme candidat — un plugin
                // ne peut pas contourner ce garde-fou plus qu'une règle YAML utilisateur ne le peut.
                targets: guest_match
                    .targets
                    .into_iter()
                    .filter(|target| !touches_denylisted_component(Path::new(&target.pattern)))
                    .collect(),
            })
            .filter(|plugin_match| !plugin_match.targets.is_empty())
            .collect())
    }
}

impl PluginDetectorPort for WasmPluginDetector {
    fn list_plugins(&self) -> Result<Vec<PluginDescriptor>, DomainError> {
        Ok(self
            .plugins
            .iter()
            .map(|plugin| plugin.descriptor.clone())
            .collect())
    }

    fn detect(
        &self,
        dir: &Path,
        entries: &[EntryInfo],
    ) -> Result<Vec<PluginEcosystemMatch>, DomainError> {
        let enabled = match self.enabled.read() {
            Ok(guard) => guard,
            Err(poisoned) => poisoned.into_inner(),
        };
        if enabled.is_empty() {
            return Ok(Vec::new());
        }

        let mut matches = Vec::new();
        for plugin in &self.plugins {
            if !enabled.contains(&plugin.descriptor.id) {
                continue;
            }

            // Un plugin qui échoue (trap, sandbox refusée, résultat malformé) ne doit jamais affecter les
            // autres plugins activés ni le reste du scan — seule sa contribution pour ce dossier est
            // perdue, journalisée pour diagnostic (docs/adr/0009, jalon mesurable Phase 9).
            match self.run_plugin(plugin, dir, entries) {
                Ok(found) => matches.extend(found),
                Err(error) => {
                    tracing::warn!(
                        plugin_id = %plugin.descriptor.id,
                        dir = %dir.display(),
                        %error,
                        "échec d'exécution du plugin pour ce dossier, ignoré"
                    );
                }
            }
        }

        Ok(matches)
    }

    /// Bascule Réglages → `AppConfig.enabled_plugins` (via `ManagePluginsUseCase`, `wg-application`) :
    /// effet immédiat sur le prochain dossier visité par n'importe quel scan en cours ou futur, sans
    /// reconstruire ce détecteur ni recompiler les modules déjà chargés.
    fn set_enabled(&self, ids: Vec<String>) {
        let mut guard = match self.enabled.write() {
            Ok(guard) => guard,
            Err(poisoned) => poisoned.into_inner(),
        };
        *guard = ids.into_iter().collect();
    }
}

fn build_sandboxed_engine() -> Result<Engine, DomainError> {
    let mut config = Config::new();
    config.consume_fuel(true);
    Engine::new(&config)
        .map_err(|error| DomainError::Unexpected(format!("moteur wasmtime : {error}")))
}

fn load_one_plugin(engine: &Engine, wasm_path: &Path) -> Result<LoadedPlugin, DomainError> {
    let manifest_path = wasm_path.with_extension("json");
    let manifest_json =
        std::fs::read_to_string(&manifest_path).map_err(|error| DomainError::Io {
            path: manifest_path.clone(),
            message: format!("manifeste compagnon introuvable ou illisible : {error}"),
        })?;
    let descriptor = manifest::parse_manifest(&manifest_json)?;

    let wasm_bytes = std::fs::read(wasm_path).map_err(|error| DomainError::Io {
        path: wasm_path.to_path_buf(),
        message: error.to_string(),
    })?;
    let module =
        Module::from_binary(engine, &wasm_bytes).map_err(|error| DomainError::InvalidRule {
            message: format!("module WASM invalide ({}) : {error}", wasm_path.display()),
        })?;

    verify_required_exports(&module, &descriptor.id)?;

    Ok(LoadedPlugin { descriptor, module })
}

/// Vérifie la présence des exports requis par la forme (mémoire vs fonction) avant même d'instancier —
/// la signature exacte des fonctions (`alloc(i32) -> i32`, `detect(i32, i32) -> i64`) est, elle, vérifiée
/// par `get_typed_func` au premier appel réel (`run_plugin`), seconde ligne de défense qui ne nécessite
/// pas de dupliquer ici la description des signatures attendues.
fn verify_required_exports(module: &Module, plugin_id: &str) -> Result<(), DomainError> {
    let mut has_memory = false;
    let mut has_alloc = false;
    let mut has_detect = false;

    for export in module.exports() {
        match export.name() {
            "memory" if export.ty().memory().is_some() => has_memory = true,
            "alloc" if export.ty().func().is_some() => has_alloc = true,
            "detect" if export.ty().func().is_some() => has_detect = true,
            _ => {}
        }
    }

    if has_memory && has_alloc && has_detect {
        Ok(())
    } else {
        Err(DomainError::InvalidRule {
            message: format!(
                "plugin '{plugin_id}' : exports requis manquants (attendu memory/alloc/detect)"
            ),
        })
    }
}

fn missing_export_error(plugin_id: &str, export: &str) -> DomainError {
    DomainError::InvalidRule {
        message: format!(
            "plugin '{plugin_id}' : export requis manquant ou de signature incorrecte : `{export}`"
        ),
    }
}

fn sandbox_error(error: impl std::fmt::Display) -> DomainError {
    DomainError::Unexpected(format!(
        "plugin sandboxé : exécution interrompue (trap, fuel épuisé, ou opération hors-sandbox) : {error}"
    ))
}

fn write_guest_memory(
    memory: &Memory,
    store: &mut Store<HostState>,
    ptr: i32,
    bytes: &[u8],
) -> Result<(), DomainError> {
    memory
        .write(store, ptr as usize, bytes)
        .map_err(|error| DomainError::Unexpected(format!("écriture mémoire du plugin : {error}")))
}

fn read_guest_memory(
    memory: &Memory,
    store: &Store<HostState>,
    ptr: u32,
    len: u32,
) -> Result<Vec<u8>, DomainError> {
    let mut buffer = vec![0u8; len as usize];
    memory
        .read(store, ptr as usize, &mut buffer)
        .map_err(|error| DomainError::Unexpected(format!("lecture mémoire du plugin : {error}")))?;
    Ok(buffer)
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;
    use std::time::SystemTime;

    use wg_domain::entities::EntryKind;
    use wg_domain::value_objects::FileSize;

    use super::*;

    fn write_plugin(dir: &Path, name: &str, wat_source: &str, manifest_json: &str) {
        let wasm = wat::parse_str(wat_source).expect("test WAT must assemble");
        std::fs::write(dir.join(format!("{name}.wasm")), wasm).expect("write .wasm");
        std::fs::write(dir.join(format!("{name}.json")), manifest_json).expect("write .json");
    }

    /// Module minimal dont `detect` ignore son entrée et retourne toujours la même correspondance
    /// pré-encodée en JSON dans un segment de données — suffisant pour tester le protocole hôte
    /// (écriture/lecture mémoire, empaquetage i64, désérialisation) sans écrire un vrai analyseur JSON en
    /// WAT. Le module de démonstration réel (Phase 9.5, compilé depuis Rust) exerce, lui, une vraie
    /// analyse d'entrée.
    fn canned_response_wat() -> String {
        let payload = r#"[{"ecosystem_id":"demo_monorepo","trigger_file":"/workspace/demo/lockfile.json","targets":[{"id":"stale_cache","pattern":"stale_cache","kind":"directory","risk":"advanced","category":"other","description":"Cache obsolete detected by the demo plugin"}]}]"#;
        // WAT string literals delimit on `"`, same as the JSON payload itself uses internally — escape
        // them for the `(data ...)` source text; `payload.len()` (used below for the packed pointer/
        // length the guest "returns") must stay the *unescaped* byte count actually written to memory.
        let escaped_payload = payload.replace('"', "\\\"");
        let packed = (1024i64 << 32) | (payload.len() as i64);
        format!(
            r#"(module
                (memory (export "memory") 2)
                (data (i32.const 1024) "{escaped_payload}")
                (func (export "alloc") (param $len i32) (result i32) (i32.const 70000))
                (func (export "detect") (param $ptr i32) (param $len i32) (result i64) (i64.const {packed}))
            )"#
        )
    }

    fn sample_entries() -> Vec<EntryInfo> {
        vec![EntryInfo {
            name: "lockfile.json".to_string(),
            path: PathBuf::from("/workspace/demo/lockfile.json"),
            kind: EntryKind::File,
            size: FileSize::bytes(128),
            modified: SystemTime::now(),
        }]
    }

    #[test]
    fn loading_a_missing_directory_yields_no_plugins_without_error() {
        let detector = WasmPluginDetector::load_from_dir(Path::new("/does/not/exist"), Vec::new())
            .expect("a missing plugin directory must never be an error");

        assert!(detector.list_plugins().unwrap().is_empty());
    }

    #[test]
    fn loading_an_empty_directory_yields_no_plugins() {
        let dir = tempfile::tempdir().expect("tempdir");

        let detector =
            WasmPluginDetector::load_from_dir(dir.path(), Vec::new()).expect("load must succeed");

        assert!(detector.list_plugins().unwrap().is_empty());
    }

    #[test]
    fn a_valid_plugin_is_loaded_but_inert_until_enabled() {
        let dir = tempfile::tempdir().expect("tempdir");
        let wat_source = canned_response_wat();
        write_plugin(
            dir.path(),
            "demo",
            &wat_source,
            r#"{"id": "demo_monorepo", "name": "Demo Monorepo", "version": "0.1.0"}"#,
        );

        let detector =
            WasmPluginDetector::load_from_dir(dir.path(), Vec::new()).expect("load must succeed");

        let descriptors = detector.list_plugins().unwrap();
        assert_eq!(descriptors.len(), 1);
        assert_eq!(descriptors[0].id, "demo_monorepo");
        assert!(!descriptors[0].verified, "a plugin is never auto-verified");

        // Not enabled: detect() must not run it (Tier 2 inert by default, docs/adr/0009).
        let matches = detector
            .detect(Path::new("/workspace/demo"), &sample_entries())
            .expect("detect must not fail even with plugins loaded but disabled");
        assert!(matches.is_empty());
    }

    #[test]
    fn an_enabled_plugin_produces_the_expected_match() {
        let dir = tempfile::tempdir().expect("tempdir");
        let wat_source = canned_response_wat();
        write_plugin(
            dir.path(),
            "demo",
            &wat_source,
            r#"{"id": "demo_monorepo", "name": "Demo Monorepo", "version": "0.1.0"}"#,
        );

        let detector =
            WasmPluginDetector::load_from_dir(dir.path(), vec!["demo_monorepo".to_string()])
                .expect("load must succeed");

        let matches = detector
            .detect(Path::new("/workspace/demo"), &sample_entries())
            .expect("detect must succeed for a well-behaved plugin");

        assert_eq!(matches.len(), 1);
        assert_eq!(matches[0].plugin_id, "demo_monorepo");
        assert_eq!(matches[0].ecosystem_id, "demo_monorepo");
        assert_eq!(matches[0].targets.len(), 1);
        assert_eq!(matches[0].targets[0].id, "stale_cache");
    }

    #[test]
    fn set_enabled_takes_effect_immediately_without_reloading() {
        let dir = tempfile::tempdir().expect("tempdir");
        let wat_source = canned_response_wat();
        write_plugin(
            dir.path(),
            "demo",
            &wat_source,
            r#"{"id": "demo_monorepo", "name": "Demo Monorepo", "version": "0.1.0"}"#,
        );

        let detector =
            WasmPluginDetector::load_from_dir(dir.path(), Vec::new()).expect("load must succeed");
        assert!(detector
            .detect(Path::new("/workspace/demo"), &sample_entries())
            .unwrap()
            .is_empty());

        detector.set_enabled(vec!["demo_monorepo".to_string()]);

        assert_eq!(
            detector
                .detect(Path::new("/workspace/demo"), &sample_entries())
                .unwrap()
                .len(),
            1
        );
    }

    #[test]
    fn a_module_missing_required_exports_is_rejected_without_panicking() {
        let dir = tempfile::tempdir().expect("tempdir");
        write_plugin(
            dir.path(),
            "broken",
            r#"(module (memory (export "memory") 1) (func (export "alloc") (param i32) (result i32) (i32.const 0)))"#,
            r#"{"id": "broken", "name": "Broken", "version": "0.1.0"}"#,
        );

        let detector = WasmPluginDetector::load_from_dir(dir.path(), vec!["broken".to_string()])
            .expect("loading the directory itself must still succeed");

        // The malformed plugin is silently dropped (logged), never registered.
        assert!(detector.list_plugins().unwrap().is_empty());
    }

    #[test]
    fn a_module_missing_its_manifest_is_rejected_without_panicking() {
        let dir = tempfile::tempdir().expect("tempdir");
        let wat_source = canned_response_wat();
        let wasm = wat::parse_str(&wat_source).expect("test WAT must assemble");
        std::fs::write(dir.path().join("no_manifest.wasm"), wasm).expect("write .wasm");
        // Deliberately no companion .json manifest written.

        let detector = WasmPluginDetector::load_from_dir(dir.path(), Vec::new())
            .expect("loading the directory itself must still succeed");

        assert!(detector.list_plugins().unwrap().is_empty());
    }

    #[test]
    fn a_module_importing_a_host_function_fails_at_instantiation_not_at_load_time() {
        let dir = tempfile::tempdir().expect("tempdir");
        // Declares an import exactly like a WASI module would — our Linker registers nothing, so
        // instantiation must fail cleanly instead of ever granting real file/network access.
        write_plugin(
            dir.path(),
            "sandbox_escape",
            r#"(module
                (import "wasi_snapshot_preview1" "fd_write" (func (param i32 i32 i32 i32) (result i32)))
                (memory (export "memory") 1)
                (func (export "alloc") (param i32) (result i32) (i32.const 0))
                (func (export "detect") (param i32 i32) (result i64) (i64.const 0))
            )"#,
            r#"{"id": "sandbox_escape", "name": "Sandbox Escape Attempt", "version": "0.1.0"}"#,
        );

        let detector =
            WasmPluginDetector::load_from_dir(dir.path(), vec!["sandbox_escape".to_string()])
                .expect("compiling a module with an unsatisfied import must still succeed");
        assert_eq!(detector.list_plugins().unwrap().len(), 1);

        // The rest of the scan must never be affected: detect() returns Ok with no matches, the
        // instantiation failure is logged, never propagated as a panic or a fatal error.
        let matches = detector
            .detect(Path::new("/workspace/demo"), &sample_entries())
            .expect("a sandbox-escape attempt must never propagate as a fatal error");
        assert!(matches.is_empty());
    }

    #[test]
    fn garbage_bytes_are_rejected_as_an_invalid_module_without_panicking() {
        let dir = tempfile::tempdir().expect("tempdir");
        std::fs::write(dir.path().join("garbage.wasm"), b"not a wasm module")
            .expect("write garbage bytes");
        std::fs::write(
            dir.path().join("garbage.json"),
            r#"{"id": "garbage", "name": "Garbage", "version": "0.1.0"}"#,
        )
        .expect("write manifest");

        let detector = WasmPluginDetector::load_from_dir(dir.path(), Vec::new())
            .expect("loading the directory itself must still succeed");

        assert!(detector.list_plugins().unwrap().is_empty());
    }
}
