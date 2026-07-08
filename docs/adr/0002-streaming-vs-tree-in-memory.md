# ADR 0002 — Flux d'événements en streaming plutôt qu'arbre complet en mémoire

## Statut

Accepté (Phase 0/1).

## Contexte

Le besoin impose des workspaces de plusieurs To et plusieurs millions de fichiers (docs/00 §6), avec une
empreinte mémoire bornée indépendamment du nombre total de fichiers. Un modèle naïf de type
`struct Tree { children: Vec<Tree> }` matérialisant l'intégralité du système de fichiers scanné rendrait
cette contrainte impossible à tenir (plusieurs Go pour 5 millions de fichiers).

## Décision

Le moteur de scan produit un flux de `ScanEvent` (docs/04 §6) consommé au fil de l'eau par la couche
application, qui ne matérialise que des agrégats bornés : la liste des `CleanupCandidate` (un candidat par
dossier reconnu, pas par fichier), des statistiques scalaires (`ScanStats`), et un "Top-N" configurable des
plus gros éléments (`ScanAggregator`, `wg-domain::services::aggregation`). L'arbre affiché en UI (Phase 5)
sera reconstruit à la demande via `read_dir_shallow`, jamais pré-calculé intégralement.

## Conséquences

- La mémoire résidente du moteur ne dépend que de la profondeur/largeur du sous-arbre en cours
  d'exploration et de la taille du Top-N, jamais du nombre total de fichiers.
- `ScanAggregator` reste une logique de domaine pure, testable sans I/O (voir ses tests unitaires
  d'idempotence sur `Progress`/`Completed`).
- Contrepartie : toute fonctionnalité future nécessitant une vue d'ensemble de l'arbre complet (ex. un
  export exhaustif non filtré) devra explicitement re-parcourir le système de fichiers plutôt que de lire
  un état déjà en mémoire — coût assumé au bénéfice de la borne mémoire.
