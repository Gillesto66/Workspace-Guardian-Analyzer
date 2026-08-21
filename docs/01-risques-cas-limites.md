# 01 — Risques techniques et cas limites

Chaque risque est noté **Impact / Probabilité** et associé à une stratégie de mitigation qui doit se
retrouver dans l'architecture (doc 02) et le modèle de données (doc 04).

## 1. Liens symboliques

| Risque | Détail |
|---|---|
| Boucles infinies | Un lien symbolique peut pointer vers un ancêtre (`~/dev/project/link -> ~/dev`), créant un cycle qui ferait boucler un parcours naïf indéfiniment. |
| Double comptage | Un lien symbolique vers un fichier/dossier déjà compté ailleurs fausserait l'estimation d'espace récupérable. |
| Suppression dangereuse | Supprimer la **cible** d'un lien au lieu du lien lui-même, ou suivre un lien vers l'extérieur du workspace scanné et proposer sa suppression. |

**Mitigation (Impact: Élevé / Probabilité: Élevée — cas très fréquent avec `node_modules/.bin`,
pnpm store links, etc.)**
- Par défaut, les liens symboliques ne sont **jamais suivis** pendant le parcours (comportement des
  walkers configuré `follow_links: false`).
- Un lien symbolique est catalogué comme entrée de type `Symlink` avec sa cible enregistrée mais non
  traversée ; sa taille propre (quelques octets) est comptée, pas celle de sa cible.
- Option avancée « Suivre les liens symboliques » désactivée par défaut ; si activée, détection de cycle
  via un ensemble de visités basé sur l'identité physique de l'inode (`(dev, ino)` sur Unix,
  `nFileIndexHigh/Low` via `GetFileInformationByHandle` sur Windows).
- La suppression n'agit **jamais** au travers d'un lien symbolique : seul le chemin exact du candidat
  (dossier réel identifié par le déclencheur) est proposé, jamais une cible atteinte par un lien.

## 2. Permissions

| Risque | Détail |
|---|---|
| Accès refusé en lecture | `EACCES`/`ERROR_ACCESS_DENIED` sur certains sous-dossiers (permissions restrictives, dossiers systèmes, fichiers d'un autre utilisateur). |
| Accès refusé en écriture/suppression | Le scan peut lister un dossier en lecture seule alors que sa suppression échouera plus tard. |
| Élévation de privilèges | Le logiciel ne doit **jamais** demander une élévation (`sudo`/UAC) pour contourner une permission — un refus doit rester un refus visible, pas un obstacle à outrepasser silencieusement. |

**Mitigation (Impact: Moyen / Probabilité: Élevée)**
- Toute erreur de permission pendant le scan est capturée, transformée en `ScanWarning::PermissionDenied`,
  comptabilisée dans les statistiques, et **n'interrompt jamais** le scan global (le sous-arbre concerné
  est simplement exclu avec un badge « inaccessible » dans le rapport).
- Avant d'activer le bouton de suppression finale sur un candidat, une vérification de faisabilité
  (`access()`/`GetFileAttributes` en amont, tentative réelle avec capture d'erreur à l'exécution) est
  effectuée ; en cas d'échec, le candidat repasse en état `Failed` avec le message d'erreur système exact,
  sans affecter les autres candidats du lot.
- Aucune tentative d'élévation de privilèges n'est implémentée. Le README documente cette limite comme un
  choix de sécurité assumé.

## 3. Systèmes de fichiers réseau (NFS, SMB/CIFS, mounts distants)

| Risque | Détail |
|---|---|
| Latence | Chaque appel `stat`/`readdir` peut coûter des dizaines de ms au lieu de microsecondes → un scan naïvement parallèle peut saturer la connexion ou paraître figé. |
| Sémantique différente | Verrouillage de fichiers, permissions POSIX émulées, liens symboliques parfois non supportés, montages qui peuvent se déconnecter en cours de scan. |
| Faux sentiment de contrôle | Supprimer un fichier sur un partage réseau peut affecter d'autres utilisateurs/machines. |

**Mitigation (Impact: Élevé / Probabilité: Moyenne — fréquent en environnement d'entreprise)**
- Détection du type de système de fichiers dès l'entrée dans un point de montage (`statvfs`/`GetVolumeInformation`/
  lecture de `/proc/mounts` sur Linux, `getmntinfo` sur macOS/BSD, `GetDriveType` sur Windows).
- Si un chemin scanné est identifié comme distant, le niveau de parallélisme est automatiquement réduit
  pour ce sous-arbre (pool dédié à faible concurrence) afin d'éviter de saturer le lien réseau, et un
  avertissement visible est affiché à l'utilisateur avant de lancer le scan.
- Le rapport final signale explicitement les chemins réseau afin qu'ils requièrent une vigilance
  supplémentaire ; en configuration, l'utilisateur peut choisir d'exclure entièrement les montages réseau
  du scan par défaut.

## 4. Fichiers verrouillés / en cours d'utilisation

| Risque | Détail |
|---|---|
| Fichier ouvert par un processus tiers (build en cours, IDE, base SQLite active) | Suppression qui échoue à mi-parcours, ou pire, corruption si le fichier est mmap. |
| Antivirus / indexeur (Windows Search, Spotlight) | Peut verrouiller temporairement un fichier pendant son scan. |

**Mitigation (Impact: Moyen / Probabilité: Moyenne)**
- La suppression réelle est toujours effectuée fichier par fichier (ou dossier par dossier) avec capture
  d'erreur individuelle ; un échec sur une entrée n'annule pas le reste du lot (transaction "best effort"
  avec rapport détaillé des échecs, jamais de rollback partiel car l'opération est par nature non
  atomique sur un système de fichiers classique).
- Avant suppression, tentative d'ouverture exclusive best-effort quand l'OS le permet, pour détecter un
  verrou évident et le signaler à l'utilisateur (non garanti sur tous les OS, traité comme heuristique
  best-effort et non comme garantie).

## 5. Faux positifs / faux négatifs de détection

| Risque | Détail |
|---|---|
| Dossier `dist` versionné intentionnellement (assets statiques livrés, pas un artefact de build) | Une règle trop agressive proposerait sa suppression alors qu'il est précieux. |
| Écosystèmes multiples dans un même dossier (monorepo Node + Rust + Python) | Chevauchement de règles, besoin de désambiguïser sans double candidat. |
| `.git` mal reconnu comme cible générique | Risque catastrophique s'il était jamais proposé au nettoyage. |
| Dossier nommé `node_modules` sans `package.json` associé (copie orpheline, artefact d'un ancien projet) | Doit tout de même pouvoir être signalé — mais avec un niveau de confiance différent (heuristique de nom seul, pas règle contextuelle validée). |

**Mitigation (Impact: Critique / Probabilité: Moyenne)**
- Chaque règle porte un **niveau de risque** (`Safe`, `ReviewRecommended`, `Advanced`, `HighRisk` depuis la
  V3 — voir docs/adr/0014-risk-level-four-tiers.md) et un **niveau de confiance** (0.0–1.0). Un dossier
  `dist` est marqué `ReviewRecommended` par défaut (jamais `Safe`), nécessitant une confirmation explicite
  distincte (case à cocher supplémentaire « inclure les éléments à vérifier »).
- Une liste de chemins **toujours exclus** (deny-list) est codée en dur et non désactivable :
  `.git`, `.hg`, `.svn`, `.jj`, tout dossier contenant un fichier caché de contrôle de version reconnu à
  sa racine directe. Voir doc 05 (moteur de règles) pour le détail du garde-fou.
- Le cas "dossier reconnu par le nom sans trigger file" est traité comme candidat de la catégorie
  heuristique « orphelin probable », avec confiance basse et risque `ReviewRecommended`, jamais fusionné
  avec les candidats contextuels `Safe`.
- Dans un monorepo multi-écosystèmes, chaque trigger file est évalué indépendamment par répertoire ; deux
  règles peuvent cohabiter sur des sous-arbres différents sans conflit. Si deux règles ciblent
  exactement le même chemin, la règle au risque le plus restrictif (le plus prudent) l'emporte
  (résolution de conflit "prudence maximale").

## 6. Performance et passage à l'échelle

| Risque | Détail |
|---|---|
| Explosion mémoire | Construire un arbre complet en mémoire pour 5 millions de fichiers peut consommer plusieurs Go. |
| Sur-parallélisation | Lancer un thread par sous-dossier sur un arbre très large et peu profond peut épuiser les descripteurs de fichiers ou le pool de threads. |
| I/O bound vs CPU bound | Le parcours (syscalls `readdir`/`stat`) est I/O bound ; le matching de règles et le hashing éventuel sont CPU bound — mélanger les deux sans stratégie claire dégrade les deux. |
| Disques lents (HDD, clés USB) | Le parallélisme excessif sur un HDD mécanique peut **dégrader** les performances (thrashing des têtes de lecture) au lieu de les améliorer. |

**Mitigation (Impact: Élevé / Probabilité: Élevée)**
- Architecture en flux d'événements (voir doc 02/04) : jamais de matérialisation complète de l'arbre —
  seuls les agrégats (candidats, statistiques) sont conservés en mémoire, avec un arbre d'affichage
  reconstruit **à la demande** (lazy) côté UI.
- Parcours orchestré par `ignore::WalkParallel` (bornage naturel du nombre de threads actifs par la
  taille du pool Rayon, typiquement `num_cpus`), avec une politique de repli automatique vers un
  parallélisme réduit si le média est détecté comme rotatif (Windows : `DeviceIoControl`
  `IOCTL_STORAGE_QUERY_PROPERTY` ; Linux : `/sys/block/<dev>/queue/rotational` ; macOS : heuristique via
  `IOKit`/`diskutil info`, à défaut supposer SSD).
- Séparation stricte des pools : un pool Tokio pour l'orchestration asynchrone et les I/O, un pool Rayon
  dédié pour le calcul CPU (matching de règles, agrégations, tri) — jamais de blocage d'un thread Tokio
  par du calcul CPU-bound (utilisation de `spawn_blocking`/`rayon::spawn` pour ponter les deux mondes).

## 7. Annulation et reprise

| Risque | Détail |
|---|---|
| Annulation qui ne s'arrête pas réellement | Des threads Rayon en vol continuent de consommer CPU/IO après que l'utilisateur a cliqué "Annuler". |
| État incohérent après reprise | Un scan interrompu puis repris pourrait recompter ou omettre des sous-arbres. |

**Mitigation (Impact: Moyen / Probabilité: Moyenne)**
- Un `CancellationToken` (tokio-util) est propagé à toutes les tâches ; chaque frontière de travail
  (avant traitement d'une nouvelle entrée de répertoire) vérifie le token — granularité choisie pour
  garantir un arrêt perçu sous 200 ms même sur un arbre très large.
- Reprise basée sur des **points de contrôle** (checkpoints) : le moteur persiste, à intervalle régulier
  (ex. toutes les N secondes ou tous les M répertoires traités), la liste des sous-arbres racines déjà
  entièrement traités pour la session en cours. Une reprise saute ces sous-arbres et ne retraite que ceux
  marqués incomplets/en cours, garantissant l'absence de double comptage (idempotence par chemin).

## 8. Sécurité de la suppression

| Risque | Détail |
|---|---|
| Suppression irréversible sur un OS/FS sans corbeille (ex. certains volumes réseau, FAT sur clé USB) | L'utilisateur croit à tort bénéficier d'une corbeille. |
| Confirmation "en masse" mal comprise | L'utilisateur valide 500 candidats sans avoir vraiment vérifié chacun. |
| Répertoire supprimé alors qu'un processus vient d'y écrire entre le scan et la suppression (race TOCTOU) | Fenêtre de temps entre analyse et action. |

**Mitigation (Impact: Critique / Probabilité: Faible mais conséquences élevées)**
- Détection de la disponibilité réelle d'une corbeille pour le chemin cible avant l'action ; si
  indisponible, un dialogue explicite prévient que la suppression sera **définitive** et exige une
  confirmation textuelle supplémentaire (pas juste un bouton).
- L'écran de validation affiche systématiquement : liste exhaustive des chemins, taille totale, niveau de
  risque de chaque entrée, et un mode "revue individuelle" obligatoire pour tout candidat
  `ReviewRecommended`/`Advanced`/`HighRisk` (impossible de les valider seulement via une case "tout
  sélectionner").
- Re-vérification de l'état (taille, date de modification, existence) juste avant l'action de suppression
  effective ; si un candidat a changé depuis le scan, il est automatiquement retiré du lot avec
  notification plutôt que supprimé sur la base d'une information périmée.

## 9. Portabilité multiplateforme

| Risque | Détail |
|---|---|
| Sémantique de chemin différente (`\\` vs `/`, sensibilité à la casse, longueur de chemin Windows) | Bugs de parsing, chemins > 260 caractères sur Windows sans préfixe étendu. |
| API de corbeille différente par OS | Recycle Bin (Windows Shell API), `NSWorkspace`/`.Trash` (macOS), spécification XDG Trash (Linux). |
| Détection de disque rotatif différente par OS | Voir section performance. |

**Mitigation**
- Utilisation systématique d'API Rust cross-platform éprouvées (`std::path`, crate `trash`, crate
  `directories`) plutôt que de réimplémenter la logique par OS à la main ; le peu de code
  spécifique à un OS est isolé derrière les ports d'infrastructure (voir doc 02) avec `#[cfg(target_os)]`
  strictement confiné aux adaptateurs, jamais dans le domaine ou l'application.
- Support des chemins longs Windows via préfixe `\\?\` géré par les couches d'accès fichier.
- Matrice de CI sur les 3 OS dès la Phase 0 (voir doc 06) pour détecter les régressions de portabilité au
  plus tôt.

## 10. Cas limites divers à couvrir par les tests

- Dossier vide.
- Dossier avec des millions de petits fichiers de 0 octet (piège classique pour les walkers naïfs qui
  amplifient le coût par appel syscall).
- Nom de fichier avec caractères non-UTF8 (encodage brut sur Linux, mal formés sur Windows).
- Trigger file présent mais corrompu / vide (ex. `package.json` invalide) — la détection d'écosystème ne
  doit pas planter, juste dégrader la confiance ou ignorer le fichier de règle associé.
- Deux trigger files de deux écosystèmes différents à la racine du même dossier (ex. `Cargo.toml` +
  `package.json` dans un projet Tauri) — comportement attendu : cumul des deux ensembles de cibles, pas de
  conflit puisqu'elles pointent normalement vers des dossiers différents (`target/` vs `node_modules/`).
- Montée en charge : dossier racine contenant lui-même des milliers de sous-projets indépendants (mono-repo
  massif, ex. dépôt d'entreprise avec 2000 microservices).
