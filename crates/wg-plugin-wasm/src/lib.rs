//! Adaptateur `PluginDetectorPort` (docs/adr/0009) : Tier 2 du moteur de règles, plugins WASM sandboxés
//! via `wasmtime`. Seule crate du workspace autorisée à dépendre de `wasmtime` — `wg-domain` et
//! `wg-application` n'en dépendent jamais (docs/02-architecture.md §1, principe directeur #2 de
//! docs/09-roadmap-v2.md). Voir `docs/guides/authoring-wasm-plugins.md` pour le contrat ABI attendu d'un
//! module `.wasm`.

mod abi;
mod detector;
mod manifest;
mod null_detector;

pub use detector::WasmPluginDetector;
pub use null_detector::NullPluginDetector;
