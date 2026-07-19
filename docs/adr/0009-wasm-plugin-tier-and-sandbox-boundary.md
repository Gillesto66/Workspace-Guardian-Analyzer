# ADR 0009 — Tier 2 du moteur de règles : port de plugins WASM et frontière de sandbox

## Statut

Accepté (Phase 9, docs/09-roadmap-v2.md).

## Contexte

Le Tier 1 (règles YAML déclaratives, docs/05-moteur-regles.md §2) couvre l'intégralité du besoin v1, mais
ne peut pas exprimer une logique conditionnelle sur le contenu d'un fichier (ex. "si ce fichier de lock
référence telle version, alors telle cible est obsolète"). Le doc 09 réserve ce cas au Tier 2 : un plugin
compilé en WASM, exécuté sandboxé via `wasmtime`, dans une nouvelle crate `wg-plugin-wasm` — déjà annoncée
dans `docs/02-architecture.md` §1/§10 et `docs/08-dependances.md` §1, jamais implémentée avant cette phase.

Le doc 09 laisse volontairement un point ouvert : réutiliser `RulesRepositoryPort` ou créer un nouveau port
dédié. Il pose aussi trois contraintes non négociables : (1) `wg-domain`/`wg-application` ne dépendent
jamais de `wasmtime` ni de rien d'exécutable arbitraire (principe directeur #2) ; (2) un plugin qui tente
une opération hors sandbox échoue sans jamais affecter le reste du scan ; (3) `xtask check-fs-boundary`
reste vert.

## Décision

**Nouveau port dédié `PluginDetectorPort`** (`wg-domain::ports`), pas de réutilisation de
`RulesRepositoryPort`. `RuleSet` est une donnée pure sérialisable, chargée une fois par scan
(`RulesRepositoryPort::load_rule_set`) ; un plugin Tier 2 exécute une détection à la demande, par dossier
visité, avec un résultat qui ne peut pas être représenté comme un `EcosystemRule` statique (il dépend du
contenu observé). Fusionner les deux mécanismes derrière un seul port violerait l'Interface Segregation déjà
appliquée au projet (docs/02-architecture.md §3 — "ports volontairement petits et spécifiques").

```rust
pub struct PluginDescriptor { pub id: String, pub name: String, pub version: String, pub verified: bool }

pub struct PluginEcosystemMatch {
    pub plugin_id: String,
    pub ecosystem_id: String,
    pub root: PathBuf,
    pub trigger_file: PathBuf,
    pub targets: Vec<CleanupTarget>,
}

pub trait PluginDetectorPort: Send + Sync {
    fn list_plugins(&self) -> Result<Vec<PluginDescriptor>, DomainError>;
    fn detect(&self, dir: &Path, entries: &[EntryInfo]) -> Result<Vec<PluginEcosystemMatch>, DomainError>;
}
```

`detect` reçoit exactement ce qu'un `EntryInfo` expose déjà (une passe `readdir`, déjà lue par l'appelant
pour le Tier 1) — jamais un chemin ouvrable, jamais de capacité d'E/S. Si un plugin a besoin d'un
échantillon d'octets pour affiner sa décision, c'est l'implémentation infrastructure (`wg-plugin-wasm`,
elle-même autorisée à faire de l'I/O) qui le lit et le pousse dans la mémoire du module invité — le plugin
ne reçoit jamais la capacité d'appeler lui-même `open`.

**Câblage sans modification de trait existant.** Ajouter un paramètre à `FileSystemPort::scan` casserait les
trois adaptateurs interchangeables (`RealFileSystem`, `InMemoryFileSystem`, `DryRunFileSystemDecorator`) —
interdit par la règle absolue du projet. `RealFileSystem` gagne à la place un collaborateur optionnel
construit via une méthode additive (`with_plugin_detector`, `Option<Arc<dyn PluginDetectorPort>>`, défaut
`None`), exactement le pattern déjà retenu par l'ADR 0008 pour `ScanCheckpointRepositoryPort` : les sites
d'appel existants de `RealFileSystem::new()` restent inchangés. Le point d'invocation est
`check_rules_for_directory` (`crates/wg-infra-fs/src/walk_parallel_fs.rs`), qui a déjà les `entries` d'une
passe `readdir` pour le Tier 1 — le Tier 2, s'il est configuré, y est appelé juste après, sans E/S
supplémentaire pour obtenir les entrées.

**Sandbox** : `wasmtime::Engine`/`Store` sans WASI, ou WASI avec zéro `preopen_dir` et aucun socket. Le
module invité ne peut physiquement appeler aucune syscall fichier/réseau — pas une politique documentée,
une impossibilité de la configuration d'instanciation. Toute tentative (import refusé à l'instanciation, ou
trap à l'exécution) produit un `DomainError`, jamais un panic, et n'affecte que le dossier courant : le scan
continue sans ce dossier classifié par le Tier 2 (le Tier 1 et les heuristiques restent inchangés pour ce
même dossier).

**ABI minimale, pas de dépendance supplémentaire.** Échange JSON (`serde_json`, déjà une dépendance
workspace) sur mémoire linéaire : le host écrit `entries` (+ échantillon optionnel) via une fonction
`alloc` exportée par le module, appelle `detect`, relit un pointeur/longueur de résultat JSON. Documenté
dans `docs/guides/authoring-wasm-plugins.md` (déjà réservé dans `docs/03-arborescence.md`).

**Provenance des plugins : avertissement, pas signature cryptographique.** Le jalon mesurable demande "au
minimum un avertissement UI plugin non vérifié". Une infrastructure de signature (PKI) est hors de portée
de cette phase et non explicitement demandée : `PluginDescriptor.verified` est toujours `false` en v2 (aucun
mécanisme de signature n'existe encore), ce qui garantit que l'avertissement "non vérifié" s'affiche
systématiquement tant qu'aucune infrastructure de confiance n'est ajoutée — c'est une limite documentée, pas
un oubli silencieux. Activation strictement opt-in par plugin (`AppConfig.enabled_plugins`, vide par
défaut) : le Tier 2 est totalement inerte tant que l'utilisateur n'a rien activé explicitement.

## Compromis assumé

- Un `wasmtime::Store` est instancié par appel `detect` (pas de pool d'instances partagées entre threads
  Rayon) — plus simple et strictement isolé (aucun état résiduel d'un dossier à l'autre), au prix d'un coût
  de compilation/instanciation payé à chaque dossier où le Tier 2 est actif. Acceptable parce que le Tier 2
  est strictement opt-in (coût nul par défaut) et que le module compilé (`wasmtime::Module`) est mis en
  cache une seule fois par chargement de plugin — seule l'instanciation (rapide, sans recompilation) est
  répétée.
- La vérification de provenance reste un avertissement UI, jamais un blocage technique : un utilisateur qui
  active explicitement un plugin non vérifié reste seul responsable de ce choix, cohérent avec le modèle de
  confiance déjà appliqué aux règles YAML utilisateur (une règle utilisateur malformée est ignorée avec un
  avertissement, jamais un blocage total).

## Conséquences

- `CandidateOrigin` (`wg-domain::entities::cleanup_candidate`) gagne une variante additive `PluginRule`
  (jamais de suppression de variante existante — compatible avec l'historique JSONL déjà persisté).
- `ResolvedTarget` (privé à `wg-infra-fs`) gagne un champ `plugin_id: Option<String>` pour distinguer, au
  moment de construire le `CleanupCandidate` final, une cible résolue par le Tier 1 (`None`) d'une cible
  résolue par un plugin Tier 2 (`Some(id)`).
- `wg-plugin-wasm` dépend de `wg-domain` et `wasmtime` uniquement ; ni `wg-domain` ni `wg-application` ne
  dépendent de `wasmtime` — vérifiable par `cargo tree` filtré sur ces deux crates, en complément de
  `xtask check-fs-boundary` (qui ne vérifie que les imports I/O littéraux, pas le graphe de dépendances).
- Le plugin de démonstration (`examples/wg-plugin-demo-monorepo`) nécessite la cible `wasm32-unknown-unknown`
  (absente par défaut d'une installation Rust standard) — ajoutée à la CI et documentée dans le guide
  d'auteur de plugin.
