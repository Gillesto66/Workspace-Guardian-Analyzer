# ADR 0008 — Stratégie de reprise après interruption (checkpointing par bucket)

## Statut

Accepté (Phase 7).

## Contexte

`ScanCheckpoint`/`ScanEvent::Checkpoint` existaient déjà comme types de domaine depuis les phases
précédentes (docs/04-modele-donnees.md §5), mais rien ne les produisait ni ne les persistait :
`ScanAggregator` les ignorait, `ScanWorkspaceUseCase` codait en dur `checkpoints: Vec::new()`, et
`RealFileSystem::scan()` n'émettait jamais `Checkpoint`. Le jalon mesurable de la Phase 7
(docs/06-roadmap.md) exige qu'une interruption forcée suivie d'un redémarrage et d'une reprise ne
recompte ni n'omette aucun sous-arbre déjà marqué complet — il fallait donc construire le mécanisme
complet, pas seulement le tester.

La contrainte technique centrale : `ignore::WalkParallel` expose une API par callback
(`FnMut(Result<DirEntry, Error>) -> WalkState`) qui ne permet pas de savoir, depuis un parcours fusionné
sur plusieurs racines, "combien d'entrées reste-t-il dans ce sous-arbre précis". Une "heuristique de
silence" (marquer un bucket complet après une fenêtre sans nouvelle entrée le concernant) a été envisagée
et rejetée : elle risquerait de marquer complet un sous-arbre encore en cours de traitement par un thread
lent, ce qui constituerait une **omission** — le risque explicitement interdit par
docs/01-risques-cas-limites.md §7.

## Décision

**Signal de complétion** : le seul signal sans ambiguïté qu'offre `ignore` est le retour d'un appel
`WalkBuilder::build_parallel().run()` scopé à une seule racine. Chaque sous-dossier de premier niveau
("bucket") obtient donc son propre appel `WalkParallel` indépendant ; son retour garantit que ce
sous-arbre est intégralement traité, moment auquel un `ScanEvent::Checkpoint` est émis
(`InternalUpdate::BucketCompleted` → traduit dans `RealFileSystem::scan`).

**Grain de reprise = bucket entier, jamais partiel.** Un bucket interrompu en cours de route est
intégralement refait au prochain essai, jamais repris depuis un point intermédiaire. C'est cohérent avec
le libellé déjà présent au doc 02 §4.5 ("chaque sous-arbre de premier niveau n'est jamais traité deux fois
pour une même session") et évite toute la complexité et les risques de bugs d'un suivi de progression
fin (par fichier) à l'intérieur d'un bucket.

**Strictement opt-in via `ScanOptions.enable_checkpointing`** (défaut `false`). Quand désactivé — le
chemin par défaut, inchangé depuis la Phase 1 — `run_merged_walk` reste exactement le parcours fusionné
historique : un seul `WalkParallel` sur toutes les racines, aucune régression possible sur les baselines
déjà mesurés (`perf/baselines/*.json`). Quand activé, `run_checkpointed_walk` prend le relais :
énumération superficielle des sous-dossiers de premier niveau (un `read_dir` par racine), filtrage de ceux
déjà présents dans `ScanOptions.resume_completed_subpaths`, puis un pool Rayon **dédié et scopé** (pas le
pool global) répartit les buckets restants (`outer_n = min(nb_buckets, parallélisme)` lanes concurrentes,
chacune avec `inner_n = parallélisme / outer_n` threads pour son propre `WalkParallel`) — le produit reste
borné au parallélisme configuré, contrairement à un produit non borné `outer × inner` naïf.

**Classification par entrée factorisée** (`make_visitor`) : la logique de classification (garde-fou de
noms interdits, détection de règles/heuristiques, pruning) est strictement identique entre les deux modes
— seule la façon de scinder le travail en `WalkParallel` change, pas ce qui se passe pour chaque entrée
visitée.

**Nouveau port** `ScanCheckpointRepositoryPort` (`wg-domain`) + adaptateur `JsonCheckpointRepository`
(`wg-infra-checkpoint`), mirroir exact de `ConfigRepositoryPort`/`HistoryRepositoryPort` : un fichier JSON
par combinaison de racines (clé = hash stable des racines triées), absence de fichier = "aucune reprise
possible" jamais une erreur. État éphémère : `clear()` est appelé dès qu'un scan se termine `Completed`,
contrairement à l'historique qui accumule indéfiniment.

**`ScanWorkspaceUseCase`** gagne un collaborateur optionnel (`Option<Arc<dyn ScanCheckpointRepositoryPort>>`
+ méthode additive `.with_checkpoint_repository(...)`) plutôt qu'un paramètre de constructeur obligatoire —
les 5 sites d'appel existants de `::new(...)` restent inchangés. Chaque `ScanEvent::Checkpoint` observé est
persisté immédiatement (pas en fin de scan) : une panne forcée ne doit jamais perdre un point de reprise
déjà annoncé par le moteur.

**`ResumeScanUseCase`** (`docs/03-arborescence.md`) : wrapper fin plutôt que dupliquer la logique de scan —
positionne `resume`/`enable_checkpointing` et délègue à `ScanWorkspaceUseCase::execute_with_progress`.

## Compromis assumé

Le work-stealing se fait désormais au grain "bucket" quand le checkpointing est actif, pas au grain
"fichier" comme le parcours fusionné : un bucket exceptionnellement gros parmi plusieurs petits ne peut
plus recruter les threads des buckets déjà terminés (contrairement au parcours fusionné, où n'importe quel
thread libre peut piocher n'importe où dans l'arbre entier). C'est accepté explicitement parce que :
(1) réimplémenter la récursion interne de `ignore` pour obtenir un signal de complétion plus fin est hors de
portée raisonnable ; (2) le mode par défaut (`enable_checkpointing: false`, utilisé par tous les
appelants qui ne demandent pas explicitement la reprise) n'est jamais affecté par ce compromis.

## Conséquences

- `InMemoryFileSystem::scan` (déjà bucket-par-bucket dans sa boucle existante) n'a besoin que d'un
  changement mineur : filtrer les buckets déjà complets et émettre `Checkpoint` après chacun — pas de
  restructuration en pool Rayon nécessaire côté double de test.
- `tests/integration/cancellation_and_resume.rs` (Phase 1, déjà réservé pour cet ajout par son propre
  commentaire) porte le test déterministe d'injection de panne : scan de référence, interruption après
  au moins un checkpoint observé, reprise depuis un `ScanWorkspaceUseCase` neuf (simulant un redémarrage de
  process) avec seulement l'état persisté sur disque comme survivant, assertion qu'aucun chemin d'un bucket
  déjà complet n'est revisité et qu'aucun bucket n'est omis.
- Un fichier isolé directement à la racine (pas dans un sous-dossier) n'a pas de notion de "sous-arbre" et
  est donc toujours retraité à chaque tentative — coût négligeable, cohérent avec le libellé "sous-arbre"
  du doc 01 §7 (une entrée seule n'en est pas un).
- Les statistiques (`ScanStats`) d'une reprise reflètent uniquement le travail de la tentative en cours,
  pas un cumul avec la tentative précédente — la garantie de correction porte sur l'ensemble des chemins
  traités (aucune omission/double comptage de sous-arbre), pas sur la continuité d'un compteur affiché.
  Faire porter aussi la continuité des compteurs aurait exigé de persister des statistiques partielles dans
  chaque `ScanCheckpoint` et de les faire réapparaître dans l'UI comme une progression cumulée — hors
  périmètre du jalon mesurable de la Phase 7, qui porte explicitlement sur les sous-arbres, pas sur
  l'affichage d'une progression cumulée.
