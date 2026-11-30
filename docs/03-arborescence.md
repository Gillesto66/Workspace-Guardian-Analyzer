# 03 — Arborescence complète du projet

```
workspace-guardian/
├── Cargo.toml                          # workspace root (members = crates/*, apps/desktop/src-tauri, xtask)
├── Cargo.lock
├── rust-toolchain.toml                 # épingle la toolchain stable (édition 2021/2024)
├── deny.toml                           # cargo-deny : licences, avisories, doublons
├── .editorconfig
├── .gitignore
├── LICENSE                             # MIT ou Apache-2.0 (double licence recommandée, cf. doc écosystème Rust)
├── README.md
├── CONTRIBUTING.md
├── CODE_OF_CONDUCT.md
├── SECURITY.md                         # politique de divulgation responsable
│
├── docs/                               # documents de conception (ce dossier)
│   ├── 00-analyse-besoin.md
│   ├── 01-risques-cas-limites.md
│   ├── 02-architecture.md
│   ├── 03-arborescence.md
│   ├── 04-modele-donnees.md
│   ├── 05-moteur-regles.md
│   ├── 06-roadmap.md
│   ├── 07-tests-acceptation.md
│   ├── 08-dependances.md
│   ├── adr/                            # Architecture Decision Records
│   │   ├── 0001-clean-architecture-crates.md
│   │   ├── 0002-streaming-vs-tree-in-memory.md
│   │   ├── 0003-yaml-rules-format.md
│   │   ├── 0004-trash-strategy-per-os.md
│   │   ├── 0005-filesystem-abstraction-and-dry-run-decorator.md
│   │   └── 0006-performance-regression-benchmark-strategy.md
│   └── guides/
│       ├── authoring-ecosystem-rules.md   # guide "ajouter un écosystème sans toucher au core"
│       └── authoring-wasm-plugins.md      # guide "écrire un plugin WASM Tier 2" (docs/adr/0009)
│
├── examples/
│   └── wg-plugin-demo-monorepo/        # plugin WASM de démonstration (docs/adr/0009) — racine de
│                                        # workspace indépendante, cible wasm32-unknown-unknown
│
├── rules/                              # règles déclaratives embarquées par défaut (data, pas du code)
│   ├── schema/
│   │   └── ecosystem-rule.schema.json  # schéma JSON Schema pour valider les YAML (via xtask)
│   ├── ecosystems/
│   │   ├── nodejs.yaml
│   │   ├── rust.yaml
│   │   ├── python.yaml
│   │   ├── php.yaml
│   │   ├── dart_flutter.yaml
│   │   ├── go.yaml
│   │   ├── java_maven.yaml
│   │   ├── java_gradle.yaml
│   │   ├── dotnet.yaml
│   │   ├── ruby.yaml
│   │   └── cpp_cmake.yaml
│   └── heuristics/
│       └── default.yaml                # seuils par défaut (tailles, extensions, âges)
│
├── crates/
│   ├── wg-domain/                      # Cœur : entités, value objects, ports, services purs
│   │   ├── Cargo.toml
│   │   └── src/
│   │       ├── lib.rs
│   │       ├── entities/
│   │       │   ├── mod.rs
│   │       │   ├── scan_session.rs
│   │       │   ├── cleanup_candidate.rs
│   │       │   ├── ecosystem_match.rs
│   │       │   └── history_entry.rs
│   │       ├── value_objects/
│   │       │   ├── mod.rs
│   │       │   ├── file_size.rs
│   │       │   ├── risk_level.rs
│   │       │   ├── confidence.rs
│   │       │   └── candidate_id.rs
│   │       ├── ports/
│   │       │   ├── mod.rs
│   │       │   ├── file_system_port.rs
│   │       │   ├── rules_repository_port.rs
│   │       │   ├── trash_port.rs
│   │       │   ├── config_repository_port.rs
│   │       │   ├── history_repository_port.rs
│   │       │   └── report_generator_port.rs
│   │       ├── services/                       # logique métier pure, testable sans I/O
│   │       │   ├── mod.rs
│   │       │   ├── rules_engine.rs             # matching trigger files -> cibles
│   │       │   ├── classification.rs           # attribution risk/confidence, résolution de conflits
│   │       │   ├── heuristic_detectors/
│   │       │   │   ├── mod.rs
│   │       │   │   ├── archive.rs
│   │       │   │   ├── video.rs
│   │       │   │   ├── log_file.rs
│   │       │   │   ├── sqlite.rs
│   │       │   │   ├── sql_dump.rs
│   │       │   │   ├── iso_image.rs
│   │       │   │   └── large_binary.rs
│   │       │   └── aggregation.rs              # agrégats bornés (stats, top-N)
│   │       ├── events/
│   │       │   ├── mod.rs
│   │       │   └── scan_event.rs
│   │       └── errors.rs                       # thiserror : DomainError
│   │
│   ├── wg-application/                 # Use Cases, orchestration
│   │   ├── Cargo.toml
│   │   └── src/
│   │       ├── lib.rs
│   │       ├── use_cases/
│   │       │   ├── mod.rs
│   │       │   ├── scan_workspace.rs
│   │       │   ├── cancel_scan.rs
│   │       │   ├── resume_scan.rs
│   │       │   ├── generate_report.rs
│   │       │   ├── execute_cleanup.rs
│   │       │   ├── manage_exclusions.rs
│   │       │   ├── manage_favorites.rs
│   │       │   ├── load_history.rs
│   │       │   └── diff_before_after.rs
│   │       ├── dto/
│   │       │   ├── mod.rs
│   │       │   ├── scan_options.rs
│   │       │   └── cleanup_request.rs
│   │       └── errors.rs                       # ApplicationError (wrappe DomainError via anyhow/thiserror)
│   │
│   ├── wg-infra-fs/                     # Adaptateurs FileSystemPort / TrashPort (production)
│   │   ├── Cargo.toml
│   │   └── src/
│   │       ├── lib.rs
│   │       ├── walk_parallel_fs.rs             # RealFileSystem, via `ignore::WalkParallel` + rayon
│   │       ├── size_computation.rs             # calcul rapide de taille post-pruning
│   │       ├── symlink_guard.rs                # détection de cycles (dev,ino / file index Windows)
│   │       ├── mount_detection.rs              # détection FS réseau / rotatif par OS
│   │       ├── dry_run_fs.rs                   # DryRunFileSystemDecorator (enveloppe RealFileSystem)
│   │       └── platform/
│   │           ├── mod.rs
│   │           ├── windows.rs                  # IOCTL_STORAGE_QUERY_PROPERTY, chemins longs \\?\
│   │           ├── linux.rs                    # /proc/mounts, /sys/block/*/queue/rotational
│   │           └── macos.rs                    # IOKit / diskutil heuristique
│   │
│   ├── wg-testkit/                     # Adaptateur de test InMemoryFileSystem + fixtures synthétiques
│   │   ├── Cargo.toml
│   │   └── src/
│   │       ├── lib.rs
│   │       ├── in_memory_fs.rs                 # InMemoryFileSystem : implémente FileSystemPort/TrashPort
│   │       ├── synthetic_tree.rs               # génération programmatique d'arbres (N entrées, profondeur, latence injectable)
│   │       └── fixture_presets.rs              # presets nommés : small (10k), medium (100k), large (1M) — voir doc 07 §4
│   │
│   ├── wg-infra-rules/                 # Adaptateur RulesRepositoryPort
│   │   ├── Cargo.toml
│   │   └── src/
│   │       ├── lib.rs
│   │       ├── yaml_loader.rs                  # serde_yaml
│   │       ├── rule_merge.rs                   # fusion bundled + overrides utilisateur
│   │       └── embedded.rs                     # include_str! des règles par défaut (rules/ecosystems/*.yaml)
│   │
│   ├── wg-infra-trash/                 # Adaptateur TrashPort
│   │   ├── Cargo.toml
│   │   └── src/
│   │       └── lib.rs                          # wrapper autour de la crate `trash`
│   │
│   ├── wg-infra-config/                # Adaptateur ConfigRepositoryPort
│   │   ├── Cargo.toml
│   │   └── src/
│   │       └── lib.rs                          # serde + directories (XDG/AppData/Application Support)
│   │
│   ├── wg-infra-history/               # Adaptateur HistoryRepositoryPort
│   │   ├── Cargo.toml
│   │   └── src/
│   │       └── lib.rs                          # JSONL append-only + lecture streaming
│   │
│   ├── wg-infra-report/                # Adaptateur ReportGeneratorPort
│   │   ├── Cargo.toml
│   │   └── src/
│   │       ├── lib.rs
│   │       ├── json_report.rs
│   │       ├── csv_report.rs
│   │       └── html_report.rs                  # template (askama) pour rapport HTML autonome
│   │
│   ├── wg-infra-toolkit/               # Boîte à outils PC (V4, docs/adr/0017) : ports SystemInfo, SpaceReclaim,
│   │   │                               #   Tweaks, Maintenance, Startup, InstalledApps, Services, DirectorySize
│   │   └── src/
│   │       ├── lib.rs                          # native_ports() : agrégat ToolkitPorts
│   │       ├── directory_size.rs               # parcours parallèle en streaming (ignore::WalkParallel)
│   │       ├── space.rs                        # catalogue des cibles d'espace, purge sûre
│   │       ├── system_info.rs                  # sysinfo + indicateurs de sécurité
│   │       ├── ports_windows.rs / ports_unsupported.rs
│   │       └── platform/{windows/,fallback.rs} # registre, élévation UAC, services, applis, maintenance
│   │
│   ├── wg-plugin-wasm/                 # Tier 2 du moteur de règles : PluginDetectorPort (docs/adr/0009)
│   │   ├── Cargo.toml
│   │   └── src/
│   │       ├── lib.rs
│   │       ├── detector.rs             # WasmPluginDetector : sandbox wasmtime, ABI, chargement
│   │       ├── null_detector.rs        # NullPluginDetector : dégradation propre si le chargement échoue
│   │       ├── manifest.rs             # manifeste compagnon <nom>.json d'un plugin
│   │       └── abi.rs                  # frontière hôte/invité (empaquetage pointeur/longueur)
│   │
│   └── wg-cli/                         # Binaire headless (tests d'intégration, scripting, CI)
│       ├── Cargo.toml
│       └── src/
│           ├── main.rs
│           ├── composition.rs
│           └── commands/
│               ├── mod.rs
│               ├── scan.rs
│               ├── report.rs
│               └── clean.rs
│
├── apps/
│   └── desktop/
│       ├── src-tauri/                  # Backend Tauri v2
│       │   ├── Cargo.toml
│       │   ├── tauri.conf.json
│       │   ├── build.rs
│       │   ├── capabilities/
│       │   │   └── default.json        # permissions Tauri v2 (fs, dialog, shell restreints)
│       │   ├── icons/
│       │   └── src/
│       │       ├── main.rs
│       │       ├── composition.rs      # composition root desktop (mêmes UseCases que wg-cli)
│       │       ├── commands/
│       │       │   ├── mod.rs
│       │       │   ├── scan_commands.rs
│       │       │   ├── cleanup_commands.rs
│       │       │   ├── rules_commands.rs
│       │       │   ├── history_commands.rs
│       │       │   └── settings_commands.rs
│       │       ├── events/
│       │       │   └── scan_event_bridge.rs   # ScanEvent -> event Tauri (coalescing)
│       │       └── state.rs                    # AppState géré par Tauri (tauri::State)
│       │
│       ├── index.html
│       ├── package.json
│       ├── tsconfig.json
│       ├── vite.config.ts
│       ├── tailwind.config.ts
│       ├── postcss.config.js
│       ├── components.json             # config shadcn/ui
│       └── src/
│           ├── main.tsx
│           ├── app/
│           │   ├── App.tsx
│           │   ├── providers.tsx       # React Query, ThemeProvider, Router
│           │   └── router.tsx
│           ├── features/
│           │   ├── scan/
│           │   │   ├── components/
│           │   │   ├── hooks/
│           │   │   │   └── useScanProgress.ts
│           │   │   └── ScanPage.tsx
│           │   ├── results/
│           │   │   ├── components/
│           │   │   │   ├── ResultsTree.tsx     # virtualisé (react-virtual)
│           │   │   │   ├── FiltersBar.tsx
│           │   │   │   └── CandidateRow.tsx
│           │   │   ├── hooks/
│           │   │   └── ResultsPage.tsx
│           │   ├── cleanup/
│           │   │   ├── components/
│           │   │   │   ├── ConfirmationDialog.tsx
│           │   │   │   └── RiskBadge.tsx
│           │   │   └── CleanupPage.tsx
│           │   ├── history/
│           │   │   ├── components/
│           │   │   └── HistoryPage.tsx
│           │   ├── reports/
│           │   │   ├── components/
│           │   │   └── ReportsPage.tsx
│           │   └── settings/
│           │       ├── components/
│           │       │   ├── ThresholdsForm.tsx
│           │       │   ├── ExclusionsList.tsx
│           │       │   └── RulesManager.tsx
│           │       └── SettingsPage.tsx
│           ├── components/ui/          # primitives shadcn/ui générées (button, dialog, table...)
│           ├── stores/
│           │   ├── selectionStore.ts   # Zustand : sélection courante des candidats
│           │   ├── filtersStore.ts
│           │   └── favoritesStore.ts
│           ├── lib/
│           │   ├── tauriClient.ts      # wrapper typé autour de invoke/listen
│           │   ├── formatters.ts       # formatage tailles/dates
│           │   └── types.ts            # types miroir des DTO Rust (générés ou maintenus manuellement, cf. ADR)
│           └── styles/
│               └── globals.css
│
├── tests/
│   ├── fixtures/                       # générés par xtask, pas commités en dur si volumineux
│   │   └── README.md                   # explique comment (re)générer les fixtures
│   └── integration/
│       ├── scan_nodejs_project.rs
│       ├── scan_rust_workspace.rs
│       ├── scan_python_project.rs
│       ├── scan_monorepo_mixed.rs
│       ├── symlink_cycle.rs
│       ├── permission_denied.rs
│       ├── cancellation_and_resume.rs
│       ├── filesystem_abstraction_parity.rs   # même suite de tests rejouée contre RealFileSystem ET InMemoryFileSystem
│       └── dry_run_never_writes.rs            # preuve que DryRunFileSystemDecorator ne déclenche aucune écriture réelle
│
├── perf/                                # historique des résultats de benchmarks (suivi de régression)
│   ├── baselines/
│   │   ├── windows-latest.json
│   │   ├── ubuntu-latest.json
│   │   └── macos-latest.json           # un baseline par runner CI (le matériel affecte les temps absolus)
│   └── README.md                       # explique le format, comment mettre à jour un baseline volontairement
│
├── xtask/                              # `cargo xtask <task>` : outillage dev
│   ├── Cargo.toml
│   └── src/
│       ├── main.rs
│       ├── generate_fixtures.rs        # crée des arborescences synthétiques, presets 10k/100k/1M (délègue à wg-testkit)
│       ├── validate_rules_schema.rs    # valide rules/**/*.yaml contre le JSON Schema
│       ├── check_fs_boundary.rs        # fitness function : interdit std::fs/tokio::fs hors wg-infra-*/wg-testkit
│       └── bench_scan.rs               # lance criterion sur les 3 presets, compare à perf/baselines/*.json, échoue si régression > seuil
│
└── .github/
    └── workflows/
        ├── ci.yml                      # fmt, clippy, test, check-fs-boundary, matrix (windows/linux/macos)
        ├── bench.yml                   # xtask bench-scan sur presets 10k/100k/1M, comparaison à perf/baselines/*.json, échoue si régression
        └── release.yml                 # build installers (msi/dmg/AppImage) via tauri-action
```

## Notes sur cette arborescence

- **`crates/` vs `apps/`** : tout ce qui est indépendant de l'UI (le "moteur") vit dans `crates/`,
  utilisable aussi bien par `wg-cli` que par `apps/desktop/src-tauri`. Cela matérialise concrètement
  l'exigence de séparation stricte UI / domaine / infrastructure : `apps/desktop` pourrait disparaître
  demain sans emporter la moindre logique métier avec lui.
- **`rules/`** à la racine (et non dans une crate) : les règles sont des **données**, versionnées comme
  tel, éditables par un contributeur sans toucher à `crates/`. Elles sont embarquées dans le binaire au
  build (`include_str!`) mais restent aussi overridables par l'utilisateur final via son répertoire de
  configuration (voir doc 05).
- **`xtask`** évite d'installer des outils externes (Make, scripts bash non portables) pour les tâches de
  développement récurrentes — cohérent avec l'exigence multiplateforme dès l'outillage.
- **`tests/fixtures`** : les fixtures volumineuses (simulant des millions de fichiers) ne sont **pas**
  commitées ; elles sont générées à la volée par `xtask generate-fixtures` pour garder le dépôt léger.
- **`wg-testkit`** est une crate à part entière (pas seulement un module `#[cfg(test)]`) car son
  `InMemoryFileSystem` et ses générateurs d'arbres synthétiques sont réutilisés à trois niveaux différents :
  tests unitaires de `wg-application`, tests d'intégration de parité `wg-infra-fs`, et scénarios de
  performance de `xtask bench-scan` — voir doc 02 §4.6 et doc 07 §4.
- **`perf/baselines/*.json`** est volontairement commité (contrairement aux fixtures) : c'est un historique
  de référence versionné, comparé à chaque exécution de `bench.yml` pour détecter une régression de
  performance dès qu'elle apparaît, plutôt que de la découvrir a posteriori sur un poste utilisateur.
