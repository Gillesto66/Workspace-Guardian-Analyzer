# Fixtures de test

Les fixtures volumineuses (simulant des dizaines de milliers à des millions de fichiers) ne sont **pas**
commitées dans ce dépôt — elles sont générées à la demande via `xtask generate-fixtures`
(docs/03-arborescence.md, docs/06-roadmap.md Phase 0).

## Presets disponibles

| Preset | Entrées | Usage |
|---|---|---|
| `small` | 10 000 | Boucle de développement locale |
| `medium` | 100 000 | Benchmarks de référence à chaque PR |
| `large` | 1 000 000 | Validation mémoire bornée / débit de scan |
| `xlarge` | 10 000 000 | Simulation d'échelle > 2 To (Phase 7) |

## Génération

Par défaut, en mémoire (`InMemoryFileSystem`, rapide, déterministe, ne dépend pas du disque du runner) :

```sh
cargo run -p xtask -- generate-fixtures --preset small
```

Sur disque réel, pour une validation croisée ponctuelle contre `RealFileSystem`
(docs/07-tests-acceptation.md §4.2) :

```sh
cargo run -p xtask -- generate-fixtures --preset small --on-disk --output tests/fixtures/generated/small
```

Le répertoire `generated/` est ignoré par git (`.gitignore`) : ne jamais committer une fixture générée.

Les fichiers `.rs` de ce dossier (`tests/integration/`) sont les tests d'intégration eux-mêmes
(docs/07-tests-acceptation.md §3), déclarés comme cibles `[[test]]` explicites dans `tests/Cargo.toml`.
