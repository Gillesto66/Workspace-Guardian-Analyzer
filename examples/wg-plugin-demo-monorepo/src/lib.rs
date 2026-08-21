//! Plugin WASM de démonstration (docs/adr/0009, `docs/guides/authoring-wasm-plugins.md`).
//!
//! Détecte un cas que le Tier 1 ne peut pas exprimer : les règles YAML d'écosystème sont indépendantes
//! les unes des autres (`rule_merge` les fusionne par id, mais chacune ne raisonne que sur son propre
//! trigger) — aucune règle déclarative ne peut dire "si À LA FOIS `package.json` ET `Cargo.toml` sont
//! présents dans le même dossier, alors...". Ce plugin le peut : il reçoit la liste complète des entrées
//! d'un dossier en une seule fois et peut corréler plusieurs signaux.
//!
//! Cible `wasm32-unknown-unknown` (jamais `wasm32-wasip1`) : ce choix de cible signifie que ce fichier ne
//! pourrait même pas *compiler* s'il essayait d'utiliser `std::fs`/`std::net` — la cible elle-même est la
//! première ligne de défense du sandbox (docs/adr/0009).

use serde::{Deserialize, Serialize};

/// Miroir exact de `wg_domain::entities::EntryInfo` côté hôte — ce plugin ne dépend pas de `wg-domain`
/// (un tiers n'a pas accès à ce crate interne), seulement du contrat ABI documenté.
#[derive(Deserialize)]
struct EntryInfoAbi {
    name: String,
    #[allow(dead_code)]
    path: String,
    #[allow(dead_code)]
    kind: String,
    #[allow(dead_code)]
    size: u64,
    #[allow(dead_code)]
    modified: serde_json::Value,
}

#[derive(Serialize)]
struct CleanupTargetAbi {
    id: &'static str,
    pattern: &'static str,
    kind: &'static str,
    risk: &'static str,
    category: &'static str,
    description: &'static str,
}

#[derive(Serialize)]
struct GuestMatchAbi {
    ecosystem_id: &'static str,
    trigger_file: String,
    targets: Vec<CleanupTargetAbi>,
}

const NODE_TRIGGER: &str = "package.json";
const RUST_TRIGGER: &str = "Cargo.toml";

/// Réservé par l'hôte pour écrire les octets d'entrée avant l'appel à `detect` (docs/guides §2).
#[no_mangle]
pub extern "C" fn alloc(len: i32) -> i32 {
    let mut buffer = Vec::<u8>::with_capacity(len.max(0) as usize);
    let ptr = buffer.as_mut_ptr();
    std::mem::forget(buffer);
    ptr as i32
}

/// Détecte la co-présence de `package.json` et `Cargo.toml` dans le même dossier (monorepo Node+Rust) et
/// propose un cache combiné hypothétique (`.monorepo-cache`) comme cible `Advanced` — jamais `Safe`, une
/// détection Tier 2 reste moins éprouvée qu'une règle Tier 1 dédiée et validée (docs/adr/0009).
#[no_mangle]
pub extern "C" fn detect(ptr: i32, len: i32) -> i64 {
    let input = unsafe { std::slice::from_raw_parts(ptr as *const u8, len.max(0) as usize) };
    let entries: Vec<EntryInfoAbi> = serde_json::from_slice(input).unwrap_or_default();

    let has_node = entries.iter().any(|entry| entry.name == NODE_TRIGGER);
    let has_rust = entries.iter().any(|entry| entry.name == RUST_TRIGGER);

    let matches = if has_node && has_rust {
        vec![GuestMatchAbi {
            ecosystem_id: "monorepo_node_rust",
            trigger_file: NODE_TRIGGER.to_string(),
            targets: vec![CleanupTargetAbi {
                id: "monorepo_combined_cache",
                pattern: ".monorepo-cache",
                kind: "directory",
                risk: "advanced",
                category: "other",
                description: "Cache combiné Node+Rust détecté par un plugin Tier 2 : le Tier 1 ne peut pas exprimer une condition sur la co-présence de deux triggers indépendants.",
            }],
        }]
    } else {
        Vec::new()
    };

    let output = serde_json::to_vec(&matches).unwrap_or_else(|_| b"[]".to_vec());
    let out_len = output.len();
    let out_ptr = output.as_ptr();
    std::mem::forget(output);

    ((out_ptr as i64) << 32) | (out_len as i64)
}
