//! Frontière binaire (ABI) entre l'hôte et un module invité (docs/adr/0009, `docs/guides/authoring-wasm-plugins.md`).
//!
//! Contrat minimal attendu d'un module `.wasm` :
//! - exporte sa mémoire linéaire sous le nom `memory` ;
//! - exporte `alloc(len: i32) -> i32` : réserve `len` octets dans sa propre mémoire, retourne le pointeur ;
//! - exporte `detect(entries_ptr: i32, entries_len: i32) -> i64` : reçoit un JSON UTF-8 (tableau
//!   d'`EntryInfo`, écrit par l'hôte via `alloc`), retourne un pointeur/longueur empaqueté
//!   (`(ptr << 32) | len`) vers un JSON UTF-8 (tableau de `GuestMatch`) que le module a lui-même alloué.
//!
//! Aucun export `dealloc` n'est requis : chaque appel `detect` a lieu dans un `Store` neuf, jeté après
//! l'appel (docs/adr/0009, "compromis assumé") — la mémoire du module entier disparaît avec lui.

use serde::Deserialize;

use wg_domain::rules::CleanupTarget;

/// Forme JSON produite par le module invité — symétrique de `PluginEcosystemMatch` (port du domaine) mais
/// sans `plugin_id`/`root`, que seul l'hôte connaît et renseigne après réception.
#[derive(Debug, Deserialize)]
pub struct GuestMatch {
    pub ecosystem_id: String,
    pub trigger_file: std::path::PathBuf,
    pub targets: Vec<CleanupTarget>,
}

/// Déballe le retour empaqueté de `detect` en `(ptr, len)`, sans jamais paniquer sur une valeur
/// invraisemblable — un module invité malveillant ou buggé ne doit produire qu'une erreur propre côté
/// hôte, jamais un crash.
pub fn unpack_ptr_len(packed: i64) -> (u32, u32) {
    let packed = packed as u64;
    ((packed >> 32) as u32, (packed & 0xFFFF_FFFF) as u32)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Symétrique de [`unpack_ptr_len`], utilisé uniquement ici pour vérifier le round-trip — un vrai
    /// module invité (ex. `examples/wg-plugin-demo-monorepo`) empaquette ce même format lui-même en Rust
    /// inline (`(ptr << 32) | len`), jamais via cette fonction (il ne dépend pas de cette crate, voir
    /// docs/adr/0009 : seul l'hôte dépend de `wg-plugin-wasm`/`wasmtime`).
    fn pack_ptr_len(ptr: u32, len: u32) -> i64 {
        (((ptr as u64) << 32) | (len as u64)) as i64
    }

    #[test]
    fn pack_and_unpack_round_trip() {
        assert_eq!(unpack_ptr_len(pack_ptr_len(4096, 128)), (4096, 128));
    }

    #[test]
    fn pack_and_unpack_round_trip_at_the_edges() {
        assert_eq!(unpack_ptr_len(pack_ptr_len(0, 0)), (0, 0));
        assert_eq!(
            unpack_ptr_len(pack_ptr_len(u32::MAX, u32::MAX)),
            (u32::MAX, u32::MAX)
        );
    }
}
