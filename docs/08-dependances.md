# 08 — Dépendances et justification

## 1. Rust — backend / moteur

| Dépendance | Rôle | Justification |
|---|---|---|
| `tokio` (features: `rt-multi-thread`, `fs`, `sync`, `time`, `macros`) | Runtime asynchrone | Imposé. Orchestration I/O (lecture de répertoires, coordination des sessions de scan), canaux `mpsc` pour le flux `ScanEvent`, timers pour le débit de coalescing des événements UI. |
| `tokio-util` | `CancellationToken`, wrappers de flux | Primitive d'annulation propagée proprement à travers les tâches asynchrones et les threads Rayon, sans réinventer un mécanisme maison. |
| `rayon` | Parallélisme CPU (work-stealing) | Imposé. Parcours parallèle des répertoires (via `ignore::WalkParallel`, qui s'intègre nativement à ce modèle), matching de règles et calcul de tailles distribués sur tous les cœurs. |
| `ignore` | Parcours de répertoires performant, parallèle | Imposé (équivalent WalkDir performant). Choisi plutôt que `walkdir` seul car il fournit `WalkParallel` prêt à l'emploi (utilisé en production par ripgrep), tout en réexposant les types de `walkdir` — évite de réimplémenter un parcours parallèle maison, source classique de bugs subtils (liens symboliques, permissions). |
| `serde` + `serde_json` + `serde_yaml` | Sérialisation | Imposé (`serde`). `serde_json` pour les DTO Tauri/CLI et l'export JSON ; `serde_yaml` pour le format déclaratif des règles d'écosystème (doc 05), choisi pour sa lisibilité sur des listes imbriquées (triggers/cibles) et sa familiarité pour les développeurs ciblés. **Risque assumé** : `serde_yaml` est en mode maintenance réduite depuis 2024 — épinglé en version précise dans `Cargo.lock`, avec bascule documentée vers un fork maintenu (`serde_yml`) si un blocage de sécurité ou de compatibilité apparaît ; le point de contact est entièrement confiné à `wg-infra-rules::yaml_loader` (voir ADR 0003). |
| `anyhow` | Erreurs aux frontières applicatives | Imposé. Utilisé dans `wg-application` et les crates `wg-infra-*`/Tauri/CLI, où l'ergonomie de propagation prime sur l'exhaustivité typée. |
| `thiserror` | Erreurs typées du domaine | Complémentaire à `anyhow` (non contradictoire avec la contrainte imposée) : `wg-domain` a besoin d'erreurs exhaustives et pattern-matchables (ex. distinguer `PermissionDenied` de `PathNotFound` pour piloter le comportement, doc 01). |
| `tracing` + `tracing-subscriber` + `tracing-appender` | Journalisation structurée | Imposé (`tracing`). Spans par session de scan (corrélation via `scan_session_id`), rotation de fichiers de log pour l'exigence de "journalisation complète" (doc 00). |
| `async-trait` | Traits async dyn-compatibles | Les ports (`FileSystemPort`, `TrashPort`) sont utilisés en objets-trait (`Arc<dyn ...>`) dans la composition root ; simplifie l'écriture de méthodes `async fn` dans des traits utilisés dynamiquement. |
| `uuid` (feature `v4`, `serde`) | Identifiants (`CandidateId`, `ScanSessionId`) | Identifiants stables et sans collision pour la persistance d'historique et la corrélation d'événements. |
| `chrono` (feature `serde`) | Horodatage | Manipulation de dates pour les seuils heuristiques (âge de fichier), l'historique, les rapports. Alternative à `time` : `chrono` a une API plus familière et un écosystème plus large pour le formatage utilisateur multilingue à venir. |
| `directories` | Résolution de répertoires standard par OS | Résolution correcte et testée de `~/.config`/`%APPDATA%`/`~/Library/Application Support` pour la configuration, les logs, l'historique, les règles utilisateur — évite de réimplémenter cette logique par OS. |
| `trash` | Intégration corbeille système multiplateforme | Implémente la Corbeille Windows (API Shell), `.Trash` macOS, spécification XDG Trash Linux — cœur de l'exigence "corbeille système si disponible" sans code spécifique par OS à maintenir nous-mêmes. |
| `globset` | Correspondance de patterns glob | Utilisé par le moteur de règles pour matcher les triggers/cibles (`node_modules`, `*.csproj`) ; cohérent avec la crate `ignore` qui l'utilise déjà en interne. |
| `infer` ou `tree_magic_mini` | Sniffing de magic bytes | Détection heuristique fiable (SQLite, ISO, formats vidéo/archive) indépendante d'une extension de fichier potentiellement trompeuse (doc 05 §7). |
| `walkdir` | Réexporté transitivement par `ignore` | Non ajouté explicitement en dépendance directe ; mentionné car imposé dans l'énoncé — couvert par le choix de `ignore`, qui l'utilise en interne (voir ADR 0001). |
| `wasmtime` (Phase v2+, `wg-plugin-wasm` uniquement) | Runtime WASM sandboxé | Support futur des plugins Tier 2 (doc 05 §2) ; isolé dans une crate optionnelle non requise pour v1, n'alourdit pas le binaire tant que la fonctionnalité n'est pas activée. |
| `askama` | Templates pour le rapport HTML | Génération d'un rapport HTML autonome (pas de dépendance JS runtime), templates vérifiés à la compilation (cohérent avec la philosophie Rust "erreurs détectées tôt"). |
| `blake3` (Phase 11, `wg-infra-fs`/`wg-testkit` ; Phase 13, `wg-application`) | Hash de contenu | Détection de doublons par contenu (docs/adr/0010) : rapide (SIMD) sur les gros fichiers visés (archives, binaires, exports de base de données) et lisible en flux (`Hasher::update_reader`), ce qui borne la mémoire à un tampon fixe plutôt que de charger chaque fichier entier — seul détecteur du projet à devoir lire un fichier dans son intégralité. Réutilisé tel quel en Phase 13 pour la somme de contrôle d'intégrité de `SyncedProfile` (docs/adr/0011) — jamais une signature cryptographique PKI, seulement une détection de corruption accidentelle. |
| `sysinfo` 0.37 (V4, `wg-infra-toolkit` uniquement) | CPU, mémoire, disques, nom d'OS | "Vérifier l'état de mon PC" (docs/adr/0017) : seules les features `system` et `disk` sont activées. Version 0.37 retenue car 0.40 exige rustc 1.95 (toolchain du projet : 1.94). |
| `windows-sys` features `Win32_System_Threading`, `…_ProcessStatus`, `…_Diagnostics_ToolHelp`, `…_SystemInformation`, `…_RemoteDesktop`, `Win32_Graphics_Dwm`, `Win32_Storage_FileSystem`, `Win32_UI_WindowsAndMessaging` (V4, `wg-infra-toolkit`, Windows) | Processus, mémoire, fenêtres | « Libérer de la RAM » (docs/adr/0020). Aucune nouvelle crate. |
| `windows-sys` features `Win32_UI_Shell`, `Win32_Globalization` (V4, `wg-infra-toolkit`, Windows) | Corbeille, droits administrateur, page de code OEM | `SHQueryRecycleBinW`/`SHEmptyRecycleBinW` (mesure et vidage natifs de la corbeille), `IsUserAnAdmin` (élévation déjà acquise), `MultiByteToWideChar` (sorties de `ipconfig`/`netsh`). Même crate que `wg-infra-fs`, aucune nouvelle dépendance. |
| `fastrand` (`wg-testkit` uniquement) | Génération pseudo-aléatoire déterministe (seedable) | Utilisé par `wg-testkit::synthetic_tree` pour produire des arbres de test reproductibles (mêmes noms/tailles/profondeurs pour une seed donnée) — essentiel pour que les benchmarks non-régressifs (doc 07 §4) soient comparables d'un run à l'autre. Choisi plutôt que `rand` pour son empreinte minimale, cette crate n'étant utilisée que dans l'outillage de test, jamais en production. |

### Dépendances de développement / outillage

| Dépendance | Rôle |
|---|---|
| `rstest` | Tests paramétrés (matrices de cas pour le moteur de règles/heuristiques) |
| `proptest` | Tests par propriétés (invariants de taille agrégée, idempotence des checkpoints) |
| `criterion` | Benchmarks non-régressifs sur les points chauds du moteur |
| `tempfile`, `assert_fs`, `predicates` | Fixtures de test sur vrai système de fichiers temporaire |
| `assert_cmd` (Phase 12, `wg-cli` uniquement) | Test de bout en bout du binaire `wg` compilé (`wg audit`, codes de sortie) — exécute réellement le processus, sans TTY, la vérification la plus proche de "testé dans un conteneur minimal" disponible sans dépendre de Docker. |
| `cargo-deny` | Audit de licences et de vulnérabilités en CI |
| `cargo-llvm-cov` | Couverture de code (`wg-domain` en priorité) |
| `dhat` (`xtask`, feature optionnelle `dhat-heap`) | Profilage mémoire portable (Phase 7, docs/06-roadmap.md) : mesure l'empreinte réellement allouée par le moteur, contrairement à `peak_memory_bytes` (spécifique par OS, mesure le processus entier). Isolé derrière une feature Cargo car changer d'allocateur global est un choix de compilation, jamais un choix runtime — voir `perf/README.md`. |

## 2. Frontend — Tauri v2 / React / TypeScript

| Dépendance | Rôle | Justification |
|---|---|---|
| `@tauri-apps/api` (+ plugins `dialog`, `fs`, `shell` restreints) | Pont IPC avec le backend Rust | Imposé (Tauri v2). Capacités explicitement scopées via `capabilities/default.json` (principe de moindre privilège, cohérent avec l'exigence de sécurité). |
| `react`, `react-dom` (v18+) | UI | Imposé. |
| `typescript` | Typage statique | Imposé. Types miroir des DTO Rust maintenus en cohérence (voir ADR sur la génération de types, doc 03). |
| `tailwindcss` | Styles utilitaires | Imposé. |
| `shadcn/ui` (+ Radix UI sous-jacent) | Primitives de composants accessibles | Imposé. Base solide pour l'accessibilité clavier exigée en Phase 8, sans réinventer des composants complexes (dialogues de confirmation, tables, arbres). |
| `@tanstack/react-query` | Synchronisation état serveur ↔ événements backend | Modèle naturel pour représenter les données issues du moteur Rust (scan, historique, rapports) comme des "requêtes" avec invalidation, cache, statut de chargement — évite un state management ad hoc pour des données qui viennent du backend. |
| `zustand` | État client local | Sélection courante, filtres actifs, favoris : état UI pur, sans lien avec le backend — séparé volontairement de React Query pour ne pas mélanger état serveur et état client. |
| `@tanstack/react-table` + `@tanstack/react-virtual` | Table/arbre de résultats virtualisé | **Non négociable pour la performance** : afficher des dizaines de milliers de candidats sans virtualisation bloquerait le rendu DOM — direct au cœur de l'exigence "interface fluide" avec des millions de fichiers scannés. |
| `recharts` | Graphiques de statistiques | Répartition de l'espace récupérable par catégorie/écosystème, comparaison avant/après — bibliothèque légère, composants React idiomatiques. |
| `vite` | Bundler | Outil par défaut de Tauri v2, cohérent avec l'écosystème imposé. |
| `vitest` + `@testing-library/react` | Tests unitaires frontend | Cohérent avec Vite (même pipeline de transformation que le build). |
| `playwright` | Tests End-to-End | Couvre les parcours critiques (doc 07 §5), support multiplateforme (Windows/Linux/macOS) nécessaire pour une app desktop cross-OS. |
| `eslint` + `prettier` | Qualité/format de code | Standard de l'écosystème TS, bloquant en CI. |
| `react-i18next` + `i18next` | Internationalisation (Phase 8, docs/06-roadmap.md : FR/EN minimum) | Standard de facto pour i18n React, avec marge pour grandir (pluriels, interpolation) au-delà de FR/EN. Dictionnaires statiques importés, sans détecteur de langue navigateur ni backend HTTP — le choix de langue est explicite via les Réglages (persisté dans `localStorage`, pas dans `AppConfig` côté Rust : c'est une préférence purement UI, sans intérêt pour `wg-cli`), cohérent avec l'exigence hors-ligne d'une app desktop. |
| `eslint-plugin-jsx-a11y` | Accessibilité clavier (Phase 8) | Fitness function mécanique sur les écrans critiques (même esprit que `xtask check-fs-boundary`) — détecte les contrôles interactifs mal formés (labels non associés, gestionnaires de clic sans équivalent clavier) avant la revue manuelle. **Note** : sa plage de peer dependency ESLint n'est pas encore à jour pour ESLint 10 au moment de l'ajout ; installé via `npm install --force` (voir commentaire dans `apps/desktop/eslint.config.js`), ses règles ne dépendant que de l'AST JSX et non des internes d'ESLint changés en v10 — vérifié en exécutant la suite complète (`eslint`, `tsc`, `vitest`, build, Playwright) sans régression avant de committer cette dépendance. |

## 3. Dépendances explicitement écartées (et pourquoi)

| Candidate | Pourquoi écartée en v1 |
|---|---|
| `rusqlite` / SQLite pour l'historique | JSON Lines (`wg-infra-history`) suffit en v1 : volumes d'historique réalistes (des nettoyages, pas des fichiers) restent modestes, format humainement inspectable et diffable, aucune dépendance native supplémentaire à builder sur 3 OS. Réévaluable en v2 si le volume d'historique devient un problème réel mesuré. |
| `jwalk` | Alternative à `ignore`/`walkdir` pour la parallélisation, mais `ignore::WalkParallel` est déjà retenu et suffisant ; introduire les deux ajouterait de la redondance sans bénéfice net démontré. |
| Redux / Redux Toolkit | `zustand` + `react-query` couvrent les besoins avec moins de boilerplate ; pas de besoin de time-travel debugging ou de middleware complexe pour cette application. |
| ORM quelconque | Pas de base de données relationnelle en v1 (JSON Lines + fichiers YAML/JSON suffisent), donc pas d'ORM à justifier. |
| `toml` pour les règles d'écosystème | Format initialement envisagé (première itération de cette conception) ; remplacé par YAML sur demande explicite pour sa meilleure lisibilité des listes imbriquées (triggers/cibles multiples) — voir doc 05 §2 et ADR 0003. `toml` reste néanmoins utilisé ailleurs dans le projet pour les manifestes Cargo/`rust-toolchain.toml`/`deny.toml`, sans lien avec le moteur de règles. |
