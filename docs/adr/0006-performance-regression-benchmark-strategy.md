# ADR 0006 — Stratégie de benchmarks non-régressifs

## Statut

Accepté (Phase 0, premier baseline posé Phase 1).

## Contexte

Le besoin impose des workspaces > 2 To et plusieurs millions de fichiers, sans disque physique de cette
taille disponible en CI publique standard. Une régression de performance découverte seulement en fin de
projet (Phase 7) serait coûteuse à diagnostiquer (bisection sur des mois de commits).

## Décision

Quatre presets nommés (`small` 10k, `medium` 100k, `large` 1M, `xlarge` 10M entrées),
générés par `wg-testkit::synthetic_tree` (déterministe, seedable) et exposés via `wg-testkit::fixture_presets`
— réutilisés par les tests d'intégration, `xtask bench-scan`, et la CI. `large`/`xlarge` s'exécutent par
défaut contre `InMemoryFileSystem` (pas de disque physique dédié requis), avec une option `--on-disk` pour
une validation croisée ponctuelle contre `RealFileSystem`.

`xtask bench-scan --preset <nom>` mesure durée/débit/pic mémoire best-effort et compare au baseline
`perf/baselines/<os>.json` (commité, un fichier par OS de CI). Une régression de durée > 10 % fait échouer
la commande ; une mise à jour de baseline passe toujours par `--update-baseline` explicite dans une PR
dédiée, jamais silencieusement. `bench.yml` exécute ce contrôle à chaque PR touchant le moteur, plus un run
nightly complet incluant `xlarge`.

## Conséquences

- Le premier baseline est posé dès la Phase 1 (pas repoussé à la Phase 7), permettant de visualiser
  l'évolution de la performance à chaque phase suivante.
- La mesure `peak_memory_bytes` de `bench-scan` porte sur le processus entier (incluant l'arbre synthétique
  matérialisé par `InMemoryFileSystem`, proportionnel au preset par construction), pas isolément sur le
  moteur de scan/agrégation — une mesure isolée nécessiterait un profilage dédié (`dhat`/`heaptrack`,
  Phase 7) ou un scan `RealFileSystem` sur un vrai grand arbre disque.
- Un run de benchmark reste soumis à la variance du matériel CI (partagé, virtualisé) : le seuil de 10 % est
  un point de départ ajustable, pas une garantie physique.
