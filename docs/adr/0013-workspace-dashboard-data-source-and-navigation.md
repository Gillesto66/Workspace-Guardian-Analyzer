# ADR 0013 — Tableau de bord multi-workspace : source de données et navigation

## Statut

Accepté (Phase 15, docs/09-roadmap-v2.md).

## Contexte

Le texte de la roadmap propose de construire le tableau de bord depuis "`HistoryRepositoryPort::list`...
et des `ScanSession` déjà persistées". Une exploration complète du code (composition roots, tous les ports,
tous les Use Cases, le store frontend de scan) montre qu'**aucun `ScanSession` n'est en réalité jamais
persisté** :

- `ScanWorkspaceUseCase::execute_with_progress` construit un `ScanSession` en mémoire et le retourne dans
  `ScanOutcome` — jamais écrit sur disque.
- Côté frontend, `useScanStore` (Zustand) qui reçoit cet `ScanOutcome` n'utilise aucun middleware `persist`
  — il disparaît à la fermeture de l'application ou à un nouveau scan.
- `ScanCheckpointRepositoryPort` persiste un état de reprise (`ScanCheckpointState`), mais celui-ci est
  explicitement supprimé dès qu'un scan atteint `ScanStatus::Completed` — un artefact transitoire, pas un
  journal de sessions.
- Le seul artefact réellement durable lié à un scan est une `CleanupHistoryEntry`
  (`crates/wg-domain/src/ports/history_repository_port.rs`), et seulement si l'utilisateur exécute
  effectivement un nettoyage (dry-run compris, puisque `dry_run: bool` n'est qu'un champ de cette même
  entrée) — un scan dont les résultats ne sont jamais traités ne laisse aucune trace.

Conformément à la règle du projet ("si une incohérence est détectée : STOP, l'expliquer, proposer une
solution"), cette ADR documente la résolution retenue plutôt que de la laisser implicite dans le code.

## Décision

**Le tableau de bord est construit exclusivement à partir de `HistoryRepositoryPort::list`.** C'est
d'ailleurs la seule source que le jalon mesurable cite réellement dans son critère de test ("cohérente avec
les données de `HistoryRepositoryPort::list`") — la mention des `ScanSession` dans le texte descriptif de la
roadmap reposait sur une prémisse incorrecte sur l'état de persistance du projet, pas sur une exigence
supplémentaire distincte. Correspondance explicite avec les libellés du jalon :

| Libellé du jalon | Donnée réelle utilisée |
|---|---|
| Date du dernier scan | `executed_at` de la `CleanupHistoryEntry` la plus récente touchant cette racine |
| Espace récupérable détecté | `disk_usage_before` de cette même entrée (total sélectionné, avant issue) |
| Espace effectivement réclamé | `total_reclaimed` de cette même entrée (nom identique au jalon) |
| Tendance sur les N derniers scans | Les N dernières `CleanupHistoryEntry` touchant cette racine |

**Limite assumée et documentée, pas contournée** : un scan dont l'utilisateur n'exécute jamais le nettoyage
(pas même en dry-run) reste invisible du tableau de bord. Créer un journal de sessions pour combler ce trou
serait *exactement* le "nouveau moteur de suivi ni service d'arrière-plan" que la roadmap exclut
explicitement — la limite est préférable à l'ajout d'une infrastructure de suivi non demandée.

**Attribution à une racine par préfixe de chemin.** Aucune `CleanupHistoryEntry` ne porte de champ racine —
l'attribution à une racine favorite se fait en comparant chaque `CleanupHistoryItem.path` au préfixe du
chemin favori (`Path::starts_with`), la seule méthode possible avec les données existantes. Un même élément
ne peut être compté que sous une seule racine dans un jeu de favoris sans chevauchement ; un chevauchement
volontaire de favoris (une racine parente et une sous-racine toutes deux favorites) compterait la même
entrée sous les deux — accepté comme comportement raisonnable, non testé explicitement (cas non prioritaire,
non mentionné par le jalon).

**Nouveau service de domaine pur** (`wg_domain::services::summarize_workspaces`, même famille que
`ScanAggregator`) plutôt qu'une logique ad hoc dans le Use Case ou la commande Tauri : entièrement testable
sans I/O, avec de simples fixtures en mémoire.

**`WorkspaceDashboardUseCase` ne prend ni `FileSystemPort` ni `TrashPort`.** Le jalon "aucune E/S au-delà de
l'historique et de la configuration" est donc vérifié par construction — ce Use Case ne pourrait pas
exprimer un appel de scan même s'il le voulait, pas seulement "n'en fait pas aujourd'hui." Même raisonnement
que `tests/integration/dry_run_pipeline_to_report.rs` pour un cas similaire déjà dans la base : l'absence
d'un paramètre est une preuve plus forte qu'une assertion à l'exécution.

**Collision de navigation résolue par ajout, jamais par renommage.** `nav.dashboard` affiche déjà
littéralement "Dashboard"/"Tableau de bord" pour la route `/` (qui affiche en réalité `ScanPage`, l'écran de
lancement de scan — un intitulé déjà trompeur, mais hors sujet de cette phase). Le nouvel écran reçoit une
route et une clé i18n entièrement nouvelles (`/workspaces`, `nav.workspaces`, "Workspaces"/"Espaces de
travail") plutôt que de réutiliser ou renommer l'existant — renommer risquerait de casser des tests
Playwright déjà écrits contre le libellé actuel, et la règle absolue du projet interdit de modifier la
navigation sans justification forte.

## Conséquences

- `CleanupHistoryEntry`/`CleanupHistoryItem` (docs/04 §7, `wg-domain::ports`) restent inchangés — aucun
  nouveau champ racine ajouté, l'attribution reste une reconstruction côté service, pas une donnée stockée.
- Nouveau service `wg_domain::services::workspace_dashboard` (`WorkspaceSummary`, `TrendPoint`,
  `summarize_workspaces`), nouveau `WorkspaceDashboardUseCase` (`wg-application`), nouvelle commande Tauri
  `get_workspace_dashboard`.
- Nouvel écran `WorkspacesPage` (`recharts`, déjà une dépendance — première utilisation d'un graphe de
  tendance dans le projet, jusqu'ici limité à `CategoryBreakdownChart`), nouvelle route, nouvelle entrée de
  navigation — aucune route ni libellé existant modifié.
