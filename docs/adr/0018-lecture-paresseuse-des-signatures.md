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

Le scan reste plus lent que `wg poids` (1,4 s sur `patch_pes_2013`) : il fait aussi un `readdir` de plus par
dossier pour les fichiers déclencheurs et lit l'échantillon des fichiers candidats (148 dans ce dossier).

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
