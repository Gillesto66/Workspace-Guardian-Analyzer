# Guide — Écrire un plugin WASM (Tier 2)

Ce guide s'adresse à un contributeur qui veut exprimer une détection impossible à écrire en YAML déclaratif
(Tier 1, `docs/guides/authoring-ecosystem-rules.md`) — par exemple une décision qui dépend du **contenu**
d'un fichier plutôt que de sa seule présence (docs/05-moteur-regles.md §2, docs/adr/0009).

**Avant d'écrire un plugin**, demandez-vous si le Tier 1 (règles YAML) suffit : c'est le cas dans ~95% des
situations, et un plugin exécute du code sandboxé — un risque d'un ordre différent d'une règle déclarative,
présenté comme tel à l'utilisateur (bandeau "non vérifié", activation opt-in).

## 1. Ce qu'un plugin reçoit — et ce qu'il ne reçoit jamais

Le moteur appelle votre plugin **une fois par dossier visité**, avec la liste des entrées déjà lues par
l'hôte (un seul `readdir`, comme le Tier 1) : nom, chemin, type, taille, date de modification. Votre plugin
**ne reçoit jamais** de capacité d'E/S — pas d'accès disque, pas de réseau, pas d'horloge système. Le
sandbox (`wasmtime`, sans WASI) rend ça impossible physiquement, pas seulement interdit par convention :
tenter d'importer quoi que ce soit hors de ce contrat échoue à l'instanciation, sans jamais affecter le
reste du scan.

## 2. Contrat ABI minimal

Votre module `.wasm` doit exporter exactement trois choses :

| Export | Type | Rôle |
|---|---|---|
| `memory` | mémoire linéaire | Le seul espace de communication avec l'hôte |
| `alloc` | `(len: i32) -> i32` | Réserve `len` octets dans **votre** mémoire, retourne le pointeur |
| `detect` | `(ptr: i32, len: i32) -> i64` | Reçoit un JSON UTF-8 (voir §3), retourne un pointeur/longueur empaqueté vers votre réponse JSON (voir §4) |

Aucun export `dealloc` n'est requis : chaque appel a lieu dans une instance neuve, jetée juste après —
libre à vous d'allouer par simple incrément de curseur (`bump allocator`), sans jamais libérer.

Le retour de `detect` empaquette un pointeur et une longueur 32 bits dans un seul entier 64 bits :
`(ptr << 32) | len`. C'est la seule convention un peu inhabituelle du contrat ; voir l'exemple Rust au §5.

## 3. Ce que vous recevez (`entries_ptr`/`entries_len`)

Un tableau JSON d'objets `EntryInfo`, exactement la représentation `serde` du type domaine
(docs/04-modele-donnees.md §7) :

```json
[
  { "name": "package.json", "path": "/workspace/app/package.json", "kind": "File",
    "size": 512, "modified": { "secs_since_epoch": 1737000000, "nanos_since_epoch": 0 } },
  { "name": "node_modules", "path": "/workspace/app/node_modules", "kind": "Directory",
    "size": 0, "modified": { "secs_since_epoch": 1737000000, "nanos_since_epoch": 0 } }
]
```

## 4. Ce que vous retournez

Un tableau JSON d'objets `{ ecosystem_id, trigger_file, targets }` — même forme que les cibles d'une règle
YAML Tier 1 (`docs/guides/authoring-ecosystem-rules.md` §2) :

```json
[
  {
    "ecosystem_id": "mon_monorepo",
    "trigger_file": "/workspace/app/lockfile.json",
    "targets": [
      { "id": "cache_obsolete", "pattern": "cache", "kind": "directory",
        "risk": "advanced", "category": "other", "description": "Cache invalidé par une version de lockfile obsolète" }
    ]
  }
]
```

`plugin_id` et la racine du dossier ne font **pas** partie de votre réponse : l'hôte les connaît déjà et les
ajoute lui-même. Une cible dont `pattern` toucherait `.git`/`.hg`/`.svn`/`.jj`/`.ssh`/`.gnupg` est
silencieusement retirée par l'hôte, exactement comme pour le Tier 1 (`HARD_DENYLIST`,
docs/05-moteur-regles.md §4) — pas la peine d'essayer de le contourner.

## 5. Exemple minimal en Rust

```rust
#![no_std]
use core::slice;

static mut ARENA: [u8; 65536] = [0; 65536];
static mut NEXT_FREE: usize = 0;

#[no_mangle]
pub extern "C" fn alloc(len: i32) -> i32 {
    unsafe {
        let ptr = NEXT_FREE;
        NEXT_FREE += len as usize;
        ARENA.as_ptr().add(ptr) as i32
    }
}

#[no_mangle]
pub extern "C" fn detect(ptr: i32, len: i32) -> i64 {
    let input = unsafe { slice::from_raw_parts(ptr as *const u8, len as usize) };
    let response: &[u8] = build_response(input); // votre logique, ex. via `serde_json_core` en no_std
    let out_ptr = response.as_ptr() as i64;
    (out_ptr << 32) | (response.len() as i64)
}
```

Compilez avec la cible `wasm32-unknown-unknown` (`rustup target add wasm32-unknown-unknown`), **jamais**
`wasm32-wasip1` : contrairement à `wasm32-wasip1` (qui importe une interface WASI complète, y compris
fichier/réseau, que l'hôte devrait alors explicitement refuser d'instancier), `wasm32-unknown-unknown` ne
lie **aucun** import système — `std::fs`/`std::net` y compilent, mais chaque appel retourne toujours une
erreur `Unsupported` à l'exécution, sans jamais émettre d'import vers l'hôte. Première ligne de défense
avant même le refus d'instanciation côté hôte (docs/adr/0009) : même une tentative involontaire (une
dépendance transitive qui utiliserait `std::fs`) ne peut matérialiser un accès réel sur cette cible.

```sh
cargo build --target wasm32-unknown-unknown --release
```

Le crate `wg-plugin-wasm` n'impose pas `#![no_std]` : c'est un choix de simplicité pour cet exemple. Un
plugin `std` classique fonctionne aussi tant qu'il n'importe rien hors du contrat ci-dessus — voir
`examples/wg-plugin-demo-monorepo` pour un exemple complet utilisant `serde`/`serde_json`.

## 6. Manifeste et installation

Chaque `<nom>.wasm` doit avoir un `<nom>.json` compagnon, dans le même répertoire :

```json
{ "id": "mon_monorepo", "name": "Mon Monorepo", "version": "0.1.0" }
```

`id` suit le même format que les identifiants d'écosystème Tier 1 (`^[a-z][a-z0-9_]*$`). Déposez les deux
fichiers dans `~/.config/workspace-guardian/plugins/` (Linux), `%APPDATA%/workspace-guardian/plugins/`
(Windows), `~/Library/Application Support/workspace-guardian/plugins/` (macOS). Le plugin apparaît alors
dans Réglages → Plugins, marqué "non vérifié" — **aucun plugin n'est jamais activé automatiquement** :
l'utilisateur doit l'activer explicitement, dossier par dossier de configuration compris.

## 7. Erreurs fréquentes

- **Utiliser `wasm32-wasip1`** au lieu de `wasm32-unknown-unknown` : votre plugin risque de compiler avec
  des imports WASI que le sandbox refusera à l'instanciation — le plugin sera chargé (visible dans la
  liste) mais échouera silencieusement à chaque appel `detect`, journalisé côté hôte.
- **Oublier que `detect` peut être appelé des millions de fois** sur un grand scan : gardez la logique
  courte (le sandbox borne l'exécution par un budget de fuel, une boucle trop longue échoue proprement, mais
  autant écrire un plugin rapide dès le départ).
- **Renvoyer une cible touchant un chemin interdit** en espérant contourner le `HARD_DENYLIST` : elle est
  filtrée par l'hôte avant même d'atteindre le moteur de règles, aucune exception.
