# ADR 0018 — Lecture paresseuse des signatures de fichiers (magic bytes)

## Statut

Accepté (V4, correctif de performance de `wg scan` / `wg clean` / scan desktop).

## Contexte

La détection heuristique (docs/05-moteur-regles.md §7) lisait un échantillon de presque chaque fichier non
pruné : la signature SQLite (16 octets) sur tout fichier, et la signature ISO 9660 (offset `0x8001`, soit
32 Ko) sur tout fichier d'au moins 32 Ko, quelle que soit son extension.

Mesures sur le poste de test (Windows 11, Defender actif) :

| Mesure | Valeur |
|---|---|
| Ouverture + lecture de 32 Ko | 20 ms par fichier |
| Ouverture + lecture de 16 octets | 8 ms par fichier |
| `wg poids MOI\patch_pes_2013` (45 070 fichiers, 44 Go) | 1,2 s |
| `wg scan` du même dossier | 285,8 s |
| `wg poids AGC_Space` / `wg scan AGC_Space` | 8,4 s / 244,8 s |
| `wg clean MOI` (aperçu, 187 583 fichiers) | 1 145 s |

Le coût n'est pas la lecture elle-même mais l'ouverture de chaque fichier (analyse antivirus à
l'ouverture, cache disque froid). Lister un fichier ne coûte presque rien ; l'ouvrir coûte des millisecondes.

## Décision

La signature n'est lue que pour un fichier **déjà candidat** à un détecteur par son extension ou sa taille
(`is_heuristic_candidate`, `wg-domain::services::heuristic_detectors`) : extension de log, d'archive, de
vidéo, de dump SQL ou d'image ISO, ou taille supérieure ou égale au seuil « gros binaire » (200 Mo par
défaut). Tout autre fichier n'est jamais ouvert pendant le scan.

La règle est dans le domaine (`required_sample_size`) : `RealFileSystem` et `InMemoryFileSystem`
l'appliquent à l'identique, sans duplication.

## Mesures après correctif

Même poste, binaire release, mêmes dossiers :

| Mesure | Avant | Après |
|---|---|---|
| `wg scan MOI\patch_pes_2013` | 285,8 s | 57,1 s au premier passage (cache froid), 10,6 à 13,7 s ensuite |
| `wg scan AGC_Space` | 244,8 s | 30,1 s |
| `wg clean MOI` (aperçu) | 1 145 s | 45,5 s |

## Second correctif : déclencheurs compilés une seule fois

Après la lecture paresseuse, le temps CPU du scan (`patch_pes_2013`, 6 936 dossiers) restait de 44 s, dont
36 s en mode utilisateur, contre 3 s pour `wg poids` : le coût n'était plus l'I/O mais le calcul. Cause :
`rules_engine::match_directory` recompilait le glob de chaque déclencheur pour chaque dossier (55,8 µs par
glob, 17 déclencheurs, soit environ 120 000 compilations par scan).

`EcosystemMatcher` (`wg-domain::services::rules_engine`) compile les déclencheurs et filtre les cibles une
seule fois par scan ; le parcours le partage entre ses threads. `match_directory` garde sa signature et
délègue à `EcosystemMatcher`, donc le résultat est identique.

Mesure isolée du cas d'usage (`ScanWorkspaceUseCase` + `RealFileSystem`, même dossier, poste chargé à
environ 60 % par d'autres applications) :

| Mesure par scan | Avant | Après |
|---|---|---|
| Temps CPU | 19,5 s | 7,9 s |
| Durée | 8 à 10 s | 1,7 à 2,5 s (pointe à 4,6 s) |

## Troisième correctif : sous-arbres déjà reconnus et extensions

Sur `MOI` (207 388 fichiers, 26 447 dossiers, environ 300 cibles reconnues), le scan restait à 29 s contre
3 à 4 s pour `wg poids`. Une instrumentation temporaire par étape (temps cumulé de tous les threads) :

| Étape | Temps cumulé |
|---|---|
| Vérification « l'entrée est-elle sous une cible déjà reconnue ? » | 194,7 s |
| Recherche des déclencheurs (`readdir` + correspondance) | 8,8 s |
| Détection heuristique | 7,1 s |
| Agrégation des tailles (consommateur) | 3,4 s |
| Envoi des événements | 0,9 s |

La vérification prenait un `Mutex` global pour chaque entrée puis comparait le chemin à toutes les cibles :
les 8 threads s'y sérialisaient. Elle utilise désormais un `RwLock<HashSet>` consulté ancêtre par ancêtre
(`PrunedRoots`, `walk_parallel_fs.rs`) : lectures partagées, coût proportionnel à la profondeur du chemin.

`matches_any_extension` construisait aussi deux chaînes en minuscules par extension testée (une
quarantaine d'allocations par fichier) ; la comparaison se fait maintenant sur les octets, sans allocation.

| Mesure (`MOI`, poste chargé à 100 %) | Avant | Après |
|---|---|---|
| Durée du scan | 29,3 s | 7,2 à 9,8 s |
| CPU utilisateur | ≈ 25 s | 7,2 s |
| `wg poids` sur le même dossier | 3,8 à 11 s | — |

Candidats identiques avant et après (117 règles, 633 heuristiques, 70 agrégats bruts).

L'écart restant avec `wg poids` vient du `readdir` supplémentaire par dossier nécessaire pour trouver les
fichiers déclencheurs avant de descendre dans les cibles, et de la classification de chaque fichier.

## Conséquences

- Conservé : la priorité des signatures sur les extensions pour tout fichier candidat. Le piège « `.log` qui
  est en réalité une base SQLite » reste classé `sqlite` (`HighRisk`), jamais proposé comme log ancien ; un
  `.sql` reste confirmé par son contenu ; un `.iso` ou un fichier de 200 Mo ou plus reste confirmé par la
  signature ISO.
- `wg clean` ne change pas de comportement : un fichier non candidat ne pouvait de toute façon devenir qu'un
  candidat `HighRisk` (SQLite) ou `ReviewRecommended` (ISO) détecté par signature, jamais sélectionné par
  défaut.
- Abandonné : un fichier SQLite ou ISO mal nommé et de taille ordinaire (ex. ISO renommée `.txt`) n'est plus
  listé à titre d'information par `wg scan`.
- La détection de doublons par contenu (docs/adr/0010) n'est pas concernée : elle reste désactivée par
  défaut et lit le fichier entier quand on l'active.
