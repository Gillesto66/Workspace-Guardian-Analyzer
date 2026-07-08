# ADR 0005 — Abstraction du système de fichiers et décorateur dry-run

## Statut

Accepté (Phase 0, `InMemoryFileSystem` livré Phase 0 ; `RealFileSystem`/`DryRunFileSystemDecorator` livrés
Phase 1).

## Contexte

Trois besoins concomitants : (1) tester `wg-application`/`wg-domain` sans dépendre d'un vrai disque ni de
`tempfile` (rapidité, déterminisme) ; (2) garantir structurellement — pas seulement par test — qu'un scan en
mode simulation ne touche jamais le disque en écriture ; (3) permettre une évolution future (stockage
distant, mode audit) sans modifier le domaine.

## Décision

`wg-domain` définit `FileSystemPort`/`TrashPort` comme l'intégralité de la surface d'accès disque
(docs/04 §7). Trois adaptateurs interchangeables (Liskov Substitution) :
- `RealFileSystem` (`wg-infra-fs`, Phase 1) : production, `ignore::WalkParallel` + Rayon.
- `InMemoryFileSystem` (`wg-testkit`, Phase 0) : arbre simulé en mémoire, latence injectable.
- `DryRunFileSystemDecorator` (`wg-infra-fs`, Phase 1) : enveloppe `RealFileSystem`, décorateur —
  lectures en passthrough (le rapport dry-run reflète l'état réel du disque), écritures interceptées et
  journalisées comme "aurait supprimé X" sans jamais appeler l'opération réelle.

Le choix d'adaptateur est un choix de câblage dans la composition root (`ScanOptions::dry_run`), jamais une
branche `if dry_run` dispersée dans un Use Case.

**Écart nécessaire vs le pseudo-code de docs/04 §7** : les signatures utilisent des types domaine
(`CancellationToken` maison, `ScanEventSink`) plutôt que `tokio_util::sync::CancellationToken` et
`tokio::sync::mpsc::Sender` directement, et retournent `Result<_, DomainError>` plutôt que
`anyhow::Result<_>` — indispensable pour que `wg-domain` reste sans dépendance à `tokio`/`anyhow`
(règle non négociable de docs/02 §4.6, vérifiée par `xtask check-fs-boundary` et `cargo tree`).

## Conséquences

- `filesystem_abstraction_parity.rs` (Phase 1) rejoue la même suite de tests contre `RealFileSystem` et
  `InMemoryFileSystem` — preuve concrète de substituabilité, pas seulement une affirmation de doc.
- `dry_run_never_writes.rs` (Phase 1) instrumente `RealFileSystem` pour paniquer sur toute écriture,
  prouvant que le décorateur n'oublie jamais d'intercepter un chemin de code.
- Le mode dry-run devient disponible dès que le moteur de scan existe (Phase 1), pas différé à la Phase 6.
