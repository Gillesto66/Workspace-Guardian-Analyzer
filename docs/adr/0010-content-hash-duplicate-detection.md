# ADR 0010 — Détection de doublons par contenu (hash) : résolution différée, hors du modèle par-fichier

## Statut

Accepté (Phase 11, docs/09-roadmap-v2.md).

## Contexte

Les détecteurs heuristiques existants (`wg-domain::services::heuristic_detectors`, docs/05-moteur-regles.md
§7) partagent tous le même modèle : un fichier, un échantillon d'octets borné (quelques Kio au plus), une
décision immédiate — `HeuristicDetector::detect(entry, sample, thresholds) -> Option<HeuristicMatch>`, sans
état conservé d'un fichier à l'autre. Ce modèle ne peut pas exprimer "ce fichier est un doublon" : la réponse
dépend de fichiers qui n'ont peut-être pas encore été visités par le parcours parallèle (`ignore::WalkParallel`
ne garantit aucun ordre de visite), donc jamais connaissable au moment où un fichier donné est vu — seule la
fin du parcours, une fois tous les fichiers éligibles vus, permet de savoir quels groupes partagent un hash.

Le coût diffère aussi radicalement des autres détecteurs : eux lisent un échantillon borné (quelques Kio),
celui-ci doit lire chaque fichier éligible dans son intégralité pour calculer un hash de contenu fiable — un
coût qui croît avec la taille des fichiers, pas seulement leur nombre (docs/09-roadmap-v2.md Phase 11).

## Décision

**Un mécanisme d'agrégation dédié, pas un `HeuristicDetector`.** Chaque adaptateur `FileSystemPort`
(`RealFileSystem`, `InMemoryFileSystem` — ADR 0005) maintient, le temps d'un scan, une table
`hash de contenu -> [(chemin, taille, mtime)]` : un fichier non pruné, non classifié par le Tier 1/2 ni par un
détecteur heuristique, et dont la taille dépasse le seuil configuré, y est ajouté au lieu d'être immédiatement
agrégé dans son bucket brut. La résolution — quels groupes contiennent réellement plus d'un membre — n'a lieu
qu'une fois le parcours entièrement terminé (`walk_handle.await` rejoint côté `RealFileSystem`, boucle
`walk_recursive` entièrement déroulée côté `InMemoryFileSystem`), juste avant l'émission des candidats de
bucket bruts.

**Conserver la première copie par ordre de chemin, jamais toutes.** Pour un groupe de N >= 2 fichiers de même
hash, N-1 candidats sont émis (`CandidateOrigin::DuplicateContent { content_hash, duplicate_of }`) — jamais N :
supprimer la totalité des copies d'un contenu détruirait la donnée elle-même, contraire à l'objectif d'un
outil de nettoyage. La copie conservée (triée en premier par chemin, comparaison lexicographique déterministe
plutôt que `mtime`, qui peut être manipulée ou peu fiable selon le filesystem/l'opération de copie) rejoint le
bucket brut de son sous-arbre exactement comme si elle n'avait jamais été hashée — sa taille contribue au
même agrégat "non classifié" qu'un fichier ordinaire, jamais comptée deux fois.

**Risque toujours `Manual`, jamais `Safe`.** Un hash identique prouve un contenu identique, mais pas laquelle
des deux copies est "la bonne" du point de vue de l'utilisateur (l'une peut être un export volontaire, un
attachement archivé, etc.) — jalon mesurable explicite de la Phase 11.

**Désactivé par défaut, seuil de taille configurable.** `HeuristicThresholds.duplicate_detection:
DuplicateDetectionConfig { enabled: bool, min_size_bytes: FileSize }`, `enabled: false` par défaut. Un scan
classique ne paie jamais le coût de lecture intégrale tant que l'utilisateur n'active pas explicitement cette
détection (`heuristics.yaml`, surcouche utilisateur déjà existante — docs/05 §6) — cohérent avec "désactivé
par défaut sur les gros volumes, activable explicitement" (docs/09-roadmap-v2.md Phase 11). Le seuil de
taille (50 Mio par défaut) borne en plus le nombre de fichiers effectivement hashés une fois activé.

**Hash en flux, jamais le fichier entier en mémoire.** `wg-infra-fs` lit chaque fichier éligible par tampon
fixe de 1 Mio (`blake3::Hasher::update_reader` sur un `BufReader`), jamais un `Vec<u8>` de la taille du
fichier — seul détecteur du projet à devoir lire un fichier dans son intégralité, d'où ce soin particulier
pour rester cohérent avec le principe directeur "ne jamais charger tout le disque en mémoire" même ici. Le
parallélisme vient du parcours lui-même : `ignore::WalkParallel` répartit déjà chaque fichier sur son propre
thread de travail Rayon, donc plusieurs fichiers sont hashés concurremment sans code supplémentaire — activer
le hachage interne multi-thread de `blake3` (feature `rayon`) ajouterait un second niveau de parallélisme
imbriqué pour un bénéfice non mesuré à ce grain, écarté par prudence (CLAUDE.md : "aucune optimisation
prématurée sans mesure").

**`blake3` reste confiné à la couche infrastructure.** Contrairement à `globset` (utilisé par la logique pure
du moteur de règles, `wg-domain::services::rules_engine`), rien dans `wg-domain` n'a besoin de hasher des
octets — seul `wg-infra-fs` (et `wg-testkit::InMemoryFileSystem`, pour la parité d'adaptateur exigée par l'ADR
0005) lit des fichiers et calcule un hash. `wg-domain` n'expose que des types purs (`DuplicateDetectionConfig`,
`CandidateOrigin::DuplicateContent { content_hash: String, duplicate_of: PathBuf }`) — `content_hash` est une
chaîne hexadécimale opaque, jamais un type `blake3` qui fuiterait dans l'API du domaine. `xtask
check-fs-boundary` reste vert sans modification : aucune I/O nouvelle n'est ajoutée à `wg-domain`.

## Compromis assumé

- La copie "conservée" d'un groupe de doublons est déterminée par tri lexicographique de chemin, pas par une
  notion de "fichier le plus ancien" ou "le plus proche de la racine" — plus simple à spécifier et à tester,
  au prix de ne pas nécessairement conserver la copie la plus "logique" du point de vue de l'utilisateur (qui
  reste libre d'exclure ou de favoriser manuellement l'une ou l'autre avant confirmation, comme pour tout
  autre candidat `Manual`).
- La résolution de doublons a lieu en fin de scan, jamais en flux : pour un scan très long avec un nombre
  élevé de gros fichiers éligibles, la table `hash -> chemins` grossit tout le long du parcours avant d'être
  résolue d'un coup. Bornée par construction au nombre de fichiers dépassant le seuil de taille (pas par le
  nombre total d'entrées du workspace), donc négligeable en mémoire tant que le seuil reste réaliste (Mio, pas
  Kio) — voir `perf/README.md` pour la comparaison mesurée avec/sans cette détection activée.

## Conséquences

- `CleanupCandidate.origin` (`wg-domain::entities::cleanup_candidate`) gagne une variante additive
  `DuplicateContent` ; `CleanupCandidate.category` gagne `CleanupCategory::DuplicateFile` — aucune variante
  existante modifiée ou supprimée, compatible avec l'historique JSONL déjà persisté (même principe qu'ADR
  0009 pour `PluginRule`).
- `RealFileSystem::scan` et `InMemoryFileSystem::scan` gagnent chacun une étape de résolution supplémentaire
  entre la fin du parcours et l'émission des candidats de bucket bruts — implémentation dupliquée entre les
  deux adaptateurs plutôt que partagée (même choix assumé qu'ADR 0005 pour le reste de la logique de scan :
  la logique métier pure vit dans `wg-domain`, la glue d'adaptateur reste indépendante par adaptateur).
- `xtask bench-scan` gagne un indicateur `--dedup-min-size-mb` pour mesurer explicitement le coût CPU de
  cette détection par rapport à la baseline sans déduplication, sans jamais contaminer l'historique de
  régression `perf/baselines/*.json` (même traitement que `--dhat`, docs/07-tests-acceptation.md §4.3) — le
  coût mesuré est documenté dans `perf/README.md`, jamais estimé.
