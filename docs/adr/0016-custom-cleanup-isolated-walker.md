# ADR 0016 — Custom Cleanup : parcours isolé, jamais intégré au scan Developer

## Statut

Accepté (Phase 7, docs/11-roadmap-v3.md).

## Contexte

Le mode Custom Cleanup (mission V3 §2.C) permet à l'utilisateur de définir des règles combinant extension,
taille, ancienneté et emplacement (toujours en ET). Deux architectures étaient possibles pour parcourir le
disque :

1. Étendre `FileSystemPort::scan`/`RealFileSystem`/`walk_parallel_fs.rs` (le chemin `ignore::WalkParallel`
   déjà utilisé par le scan Developer Tier 1/2) pour évaluer aussi des règles personnalisées pendant le
   même parcours.
2. Un parcours dédié, séparé, appelé uniquement à la demande explicite (aperçu d'une règle).

## Décision

**Option 2 retenue.** `EvaluateCustomRuleUseCase` implémente son propre parcours récursif via
`FileSystemPort::read_dir_shallow` (appelé répétitivement, pas `ignore::WalkParallel`), volontairement
isolé de `ScanWorkspaceUseCase`/`walk_parallel_fs.rs`.

**Justification** : `walk_parallel_fs.rs` est un chemin déjà éprouvé (tests golden-file par écosystème,
tests de parité `RealFileSystem`/`InMemoryFileSystem`, tests de performance) couvrant le mode Developer.
Le modifier pour y injecter une logique de règle personnalisée aurait fait courir un risque de régression
sur ce chemin critique pour un gain de performance non mesuré sur ce premier périmètre (mission V3 §10 :
"commencer avec un périmètre volontairement limité"). Le compromis assumé : un parcours moins optimisé
(pas de parallélisme Rayon, un appel async par répertoire) pour un rayon de régression nul sur le pipeline
Developer.

**Protections non contournables** (mission V3 §10) :
- `HARD_DENYLIST` (`touches_denylisted_component`) vérifié à chaque répertoire et fichier rencontré.
- `is_system_critical_path` (`wg_domain::services::custom_rules`) refuse une règle dès sa sauvegarde
  (`ManageCustomRulesUseCase::save`) si un `location` est une racine système critique, **et** revérifié à
  l'exécution (`EvaluateCustomRuleUseCase::execute`) — une règle synchronisée depuis un autre poste ne peut
  jamais s'exécuter en aveugle même si elle a contourné la validation à l'écriture. Fonction pure et
  déterministe : ne lit jamais l'environnement elle-même, reçoit le dossier utilisateur courant en
  paramètre (résolu par l'appelant via `directories::UserDirs`) — voir la note dans
  `crates/wg-domain/src/services/custom_rules.rs`.
- Les exclusions permanentes (`AppConfig.default_scan_options.permanent_exclusions`) s'appliquent aussi à
  Custom Cleanup, pas seulement au scan Developer.
- Jamais de suivi de lien symbolique (`EntryKind::Symlink` toujours ignoré), profondeur de parcours bornée
  (`MAX_WALK_DEPTH = 100`).
- Classification systématique `RiskLevel::Advanced` (jamais `Safe`) — revue individuelle obligatoire avant
  toute suppression, comme les autres origines non-Tier-1.

**Périmètre volontairement limité, documenté plutôt que masqué** : seuls les fichiers sont évalués (jamais
un agrégat de dossier), et l'aperçu (`evaluate_custom_rule`) n'est pas mémorisé comme "déjà prévisualisé"
par règle — la protection "dry-run obligatoire" de la mission V3 §10 est satisfaite structurellement
(l'aperçu est le seul chemin vers des candidats sélectionnables, jamais un bouton de suppression directe)
plutôt que par un suivi d'état supplémentaire par règle, non implémenté dans ce premier périmètre.

## Conséquences

- Nouvelle entité `CustomRule`, nouveau champ additif `AppConfig.custom_rules`, nouveaux Use Cases
  `ManageCustomRulesUseCase`/`EvaluateCustomRuleUseCase`, nouvelles commandes Tauri
  (`list_custom_rules`/`save_custom_rule`/`delete_custom_rule`/`evaluate_custom_rule`), nouvel écran
  `CustomCleanupPage` (route `/custom-cleanup`).
- Aucune modification de `walk_parallel_fs.rs`/`ScanWorkspaceUseCase` — zéro risque de régression sur le
  scan Developer, vérifié par recherche exhaustive (aucun de ces fichiers n'apparaît dans le diff de cette
  phase).
