# 09 — Roadmap V2 (proposition, non engageante)

## Contexte

La v1.0 livre les 9 phases de [docs/06-roadmap.md](06-roadmap.md) : moteur de scan, détection contextuelle,
heuristiques, rapports/historique, interface Tauri v2 + React, suppression sécurisée, performance à grande
échelle avec reprise après interruption, i18n/accessibilité de base. Ce document reprend le backlog
"Au-delà de v1.0" déjà posé dans doc 06 (Tier 2 WASM, déduplication par hash, mode agent CLI, synchronisation
multi-machine) et l'enrichit d'options de personnalisation, dans le même esprit que la v1 : **jamais de
suppression automatique, jamais d'heuristique basée sur le seul nom, Clean Architecture stricte,
extensibilité par données déclaratives avant d'ouvrir du code arbitraire**.

Comme pour doc 06, chaque phase porte un jalon mesurable — pas une intention. Cette roadmap est une
**proposition à valider**, pas un engagement : elle n'a pas été co-construite avec un cycle de retours
utilisateurs réels (le produit n'a pas encore été publié au moment de la rédaction), contrairement à la v1
qui s'appuyait sur une analyse de besoin documentée (doc 00). Chaque phase devrait être reconfirmée contre
de vrais retours d'usage avant d'être engagée.

## Principes directeurs (inchangés depuis la v1)

1. **Sécurité avant fonctionnalité** : toute nouvelle capacité de personnalisation qui toucherait, même
   indirectement, à la décision de suppression (ex. un profil "agressif") doit rester soumise à l'écran de
   validation explicite et au `HARD_DENYLIST` non désactivable — aucune option de personnalisation ne peut
   les contourner.
2. **Extensibilité par données avant code** : un plugin WASM (Tier 2) est une extension du moteur de
   règles, pas un contournement de la Clean Architecture — `wg-domain` ne dépend toujours de rien
   d'exécutable arbitraire, l'exécution sandboxée reste confinée à un adaptateur d'infrastructure dédié
   (`wg-plugin-wasm`), au même titre que `wg-infra-rules` aujourd'hui.
3. **Personnalisation ≠ dette technique** : chaque option ajoutée aux Réglages doit avoir une valeur par
   défaut sûre et documentée ; aucune option ne doit exiger de l'utilisateur qu'il comprenne l'architecture
   interne pour rester en sécurité.
4. **Compatibilité ascendante** : le format `AppConfig`/l'historique JSONL/les checkpoints de reprise
   doivent rester lisibles par une V2 sans migration destructive — toute évolution de schéma suit le même
   principe additif déjà utilisé pour `ScanOptions` en Phase 7 (nouveaux champs avec valeur par défaut,
   jamais de champ retiré).

## Phase 9 — Tier 2 du moteur de règles : plugins WASM (4 semaines)

**Contenu**
- Nouvelle crate `wg-plugin-wasm` : charge et exécute des modules WASM implémentant un trait
  `EcosystemDetector` compilé, sandboxé via `wasmtime` (déjà identifié comme dépendance Tier 2 dans
  doc 08). Un plugin ne reçoit en entrée que ce qu'un `EntryInfo`/échantillon d'octets expose déjà
  (docs/04 §6) — jamais d'accès disque direct depuis le plugin lui-même, qui reste un port de plus derrière
  `RulesRepositoryPort` ou un nouveau port dédié `PluginDetectorPort`, à trancher à l'implémentation selon
  que la fusion avec les règles YAML doit être unifiée ou distincte.
- Cas d'usage cible (doc 05 §1) : analyse de contenu impossible à exprimer en données pures (détection de
  monorepo avec règles conditionnelles complexes, ex. "si ce fichier de lock référence telle version, alors
  telle cible est obsolète").
- Signature et provenance des plugins tiers (au minimum un avertissement UI "plugin non vérifié" avant
  activation) — un plugin exécute du code, contrairement à une règle YAML déclarative : le risque n'est pas
  du même ordre et doit être présenté différemment à l'utilisateur.

**Jalon mesurable**
- Un plugin WASM de démonstration détecte un cas que le Tier 1 (YAML) ne peut pas exprimer, testé en
  intégration au même titre que les 11 écosystèmes bundled.
- Un plugin qui tente une opération hors sandbox (accès disque, réseau) échoue à l'exécution sans jamais
  affecter le reste du scan.
- `xtask check-fs-boundary` reste vert : le chargement de plugins n'introduit aucun accès I/O direct dans
  `wg-domain`/`wg-application`.

## Phase 10 — Personnalisation

**Contenu**
- **Profils de scan** : jeux nommés et réutilisables d'options (`ScanOptions` + racines favorites),
  persistés via une extension additive de `AppConfig` (même pattern que `favorites`/`permanent_exclusions`
  ajoutés en Phase 6). Exemple : "Monorepo backend" (suit les symlinks, exclut `vendor/`) vs. "Poste perso"
  (réglages par défaut).
- **Ajustement du niveau de risque par règle, à la marge** : permettre à l'utilisateur de déclarer, dans sa
  configuration personnelle, qu'une cible `Caution` spécifique (ex. `dist/` d'un projet particulier dont il
  sait qu'il ne commite jamais d'assets) redescend à... non : **ce point reste explicitement hors
  périmètre** — abaisser un niveau de risque déclaré par une règle irait à l'encontre du principe "sécurité
  avant fonctionnalité" ci-dessus et du garde-fou `HARD_DENYLIST`. La seule personnalisation acceptable dans
  ce sens est l'**exclusion permanente** (déjà livrée en v1), qui retire un chemin du scan plutôt que de
  mentir sur son niveau de risque.
- **Thème étendu** : au-delà de clair/sombre/système (v1), une couleur d'accent personnalisable parmi un
  jeu restreint validé pour le contraste (contrainte accessibilité déjà posée en Phase 8) — pas une palette
  libre qui casserait les garanties de contraste.
- **Raccourcis clavier configurables** sur les écrans critiques, construits sur la base d'accessibilité
  clavier déjà posée en Phase 8 (`eslint-plugin-jsx-a11y`).
- **Modèles de rapport personnalisables** : un en-tête/pied de page injectable dans le rapport HTML
  (`wg-infra-report`, templates `askama` déjà en place) pour un usage en contexte professionnel (rapport à
  destination d'une équipe).
- **Notifications de fin de scan** configurables (bureau, son) — jamais une notification obligatoire
  (cohérent avec l'UX "calme" déjà exigée en doc 00).

**Jalon mesurable**
- Un profil de scan sauvegardé produit un résultat identique à la saisie manuelle des mêmes options,
  testé par un test d'intégration dédié.
- Chaque nouvelle option de personnalisation a une valeur par défaut couverte par les tests existants (non
  régressif sur la configuration par défaut).
- Revue accessibilité : la personnalisation de couleur d'accent ne permet jamais de descendre sous le ratio
  de contraste WCAG AA déjà visé en Phase 8 (validation automatique dans le sélecteur de couleur, pas
  seulement documentée).

## Phase 11 — Détection de doublons par contenu (hash)

**Contenu**
- Nouveau détecteur heuristique (même famille que `sqlite`/`iso_image`/etc., Phase 3) basé sur un hash de
  contenu (ex. BLAKE3, rapide et déjà courant dans l'écosystème Rust) plutôt qu'une simple comparaison de
  taille/nom — détecte des copies exactes de gros fichiers (archives, binaires, exports de base de
  données) dispersées dans le workspace.
- Coût : le hash exige de lire le fichier entier, contrairement aux échantillons bornés des détecteurs
  existants (doc 05 §7) — nécessite une stratégie explicite de seuil de taille et de parallélisation
  (Rayon) pour ne pas dégrader le débit de scan mesuré en Phase 7. Un mode "désactivé par défaut sur les
  gros volumes, activable explicitement" est probablement nécessaire — à trancher avec un budget de
  performance mesuré, pas une estimation.

**Jalon mesurable**
- Deux fichiers identiques par contenu mais de noms différents sont signalés comme doublons, avec le
  niveau de risque `Manual` par défaut (une des deux copies pourrait être intentionnelle) jamais `Safe`.
- Le débit de scan mesuré (`xtask bench-scan`) avec la déduplication activée reste documenté et comparé à
  la baseline sans déduplication — pas de régression silencieuse du budget mémoire/temps déjà établi en
  Phase 7.

## Phase 12 — Mode agent CLI headless pour CI

**Contenu**
- Nouvelle sous-commande `wg-cli` (ex. `wg audit --format json --threshold-bytes <n>`) pensée pour
  s'exécuter dans un pipeline CI : audite l'espace disque d'un runner, sort un rapport structuré
  (réutilise `wg-infra-report` existant), code de sortie non-zéro si un seuil est dépassé — jamais de
  suppression, ce mode est un audit, pas un nettoyage automatisé (cohérent avec "jamais de suppression
  automatique" du doc 00, même en contexte CI).
- Cas d'usage : détecter la dérive de consommation disque d'un parc de runners d'auto-hébergement.

**Jalon mesurable**
- `wg audit` s'exécute sans configuration TTY (testé dans un conteneur minimal, aucune dépendance à un
  affichage graphique).
- Un budget d'espace dépassé produit un code de sortie non-zéro exploitable par un pipeline CI standard.

## Phase 13 — Synchronisation multi-machine du profil utilisateur

**Contenu**
- Export/import du profil complet (exclusions, favoris, profils de scan de la Phase 10, règles
  utilisateur personnelles) dans un fichier unique versionné, pour le porter d'une machine à l'autre du même
  utilisateur — pas un service cloud propriétaire (cohérent avec l'esprit Open Source/hors ligne du
  projet) : un fichier signé/horodaté que l'utilisateur transporte lui-même (clé USB, dépôt Git privé,
  service de son choix).
- Fusion des règles utilisateur par id (déjà le comportement de `wg-infra-rules` en v1) réutilisée telle
  quelle, pas réinventée.

**Jalon mesurable**
- Un export puis import sur une machine vierge restaure exactement le même comportement de scan (mêmes
  exclusions, mêmes profils), vérifié par un test d'intégration bout en bout.
- Un fichier de profil corrompu ou d'une version future incompatible est rejeté avec un message clair,
  jamais silencieusement partiellement appliqué.

## Phase 14 — Restauration guidée depuis l'historique

**Contenu**
- Nouvelle action "Localiser dans la corbeille" sur chaque `CleanupHistoryItem` dont `outcome ==
  MovedToTrash` (docs/04 §8) : ouvre l'explorateur de fichiers du système à l'emplacement de l'élément dans
  la corbeille — jamais une restauration programmatique déclenchée par l'application, qui ne réimplémente
  pas la corbeille elle-même (ADR 0004, cohérent avec le principe déjà posé en v1).
- Extension du port `TrashPort` (docs/04 §7, ADR 0004) avec une capacité de localisation d'un élément
  précis à partir de son chemin d'origine. **À vérifier avant de démarrer l'implémentation** : la crate
  `trash` (ADR 0004) expose-t-elle cette capacité de façon fiable sur les trois OS cibles ? Si non sur une
  plateforme donnée, fallback explicite : ouvrir la corbeille système dans son ensemble plutôt qu'un chemin
  précis, avec un message UI indiquant que la localisation exacte n'a pas pu être garantie — jamais un
  échec silencieux. Cette vérification technique doit être tranchée et documentée (note technique ou ADR
  complémentaire) avant le début du développement, conformément à la règle "si une ambiguïté existe" du
  projet.
- L'action n'est proposée que pour les entrées `MovedToTrash` — jamais pour `DeletedPermanently` (aucune
  corbeille n'existe pour ces éléments) ni `Failed`/`SkippedStateChanged`. Ce filtrage reste un détail de
  présentation, pas une règle de domaine.
- Aucune restauration automatique de fichier : l'utilisateur reste seul décideur de restaurer depuis la
  corbeille système, l'application se contente de l'y amener (cohérent avec "aucune suppression automatique"
  élevé ici en "aucune opération de fichiers automatique").

**Jalon mesurable**
- Depuis l'écran d'historique, "Localiser dans la corbeille" sur une entrée `MovedToTrash` ouvre
  l'explorateur système au bon emplacement, validé par la même procédure QA manuelle par OS déjà documentée
  pour ADR 0004 (doc 06 Phase 6).
- Pour une entrée `DeletedPermanently`, `Failed` ou `SkippedStateChanged`, l'action n'est jamais proposée
  (test de rendu conditionnel du composant).
- Si la localisation précise n'est pas garantie sur l'OS courant, l'utilisateur voit un message explicite au
  lieu d'un échec silencieux ou d'un comportement incohérent.

## Phase 15 — Tableau de bord multi-workspace

**Contenu**
- Nouvel écran "Tableau de bord" agrégeant, pour plusieurs racines suivies dans le temps, l'évolution de
  l'espace récupérable — construit exclusivement à partir de `HistoryRepositoryPort::list` (docs/04 §7) et
  des `ScanSession` déjà persistées (docs/04 §5), sans nouveau moteur de suivi ni service d'arrière-plan.
- Une "racine suivie" réutilise la liste `favorites` déjà livrée en v1 (doc 06 Phase 6) plutôt que
  d'introduire un nouveau concept de workspace à maintenir.
- Vue par racine : date du dernier scan, espace récupérable détecté, espace effectivement réclamé
  (`CleanupHistoryEntry.total_reclaimed`), tendance calculée sur les N derniers scans de cette racine.
- Vue agrégée : tri des racines par espace récupérable, pour prioriser où lancer un scan complet.
- Le tableau de bord n'effectue et ne déclenche jamais de scan lui-même : il affiche l'historique existant,
  jamais une opération d'E/S disque en arrière-plan (cohérent avec l'UX "calme" déjà exigée en doc 00 et
  "jamais de popup inutile").
- Décomposition en composants réutilisables sous la limite de 300 lignes (CLAUDE.md) : carte de racine,
  graphique de tendance, état vide dédié pour une racine favorite sans historique.

**Jalon mesurable**
- Avec au moins 3 racines favorites ayant chacune plusieurs sessions historisées, le tableau de bord affiche
  une tendance par racine cohérente avec les données de `HistoryRepositoryPort::list`, vérifié par un test
  d'intégration sur des fixtures d'historique.
- Une racine favorite sans historique affiche un état vide explicite, jamais une erreur ni un `unwrap`.
- Un test d'intégration confirme qu'afficher le tableau de bord ne déclenche aucun accès filesystem au-delà
  de la lecture de l'historique et de la configuration (aucun scan implicite).

## Phase 16 — Ajout de l'espagnol (es)

**Contenu**
- Nouveau dictionnaire `apps/desktop/src/app/locales/es.json`, calqué clé pour clé sur `en.json` (référence)
  et `fr.json` — aucune clé manquante ni orpheline.
- Extension de `SupportedLocale` (`apps/desktop/src/app/i18n.ts`) à `"en" | "fr" | "es"`, ajout à
  `SUPPORTED_LOCALES`, et mise à jour de `storedLocale()` pour reconnaître `"es"` comme valeur stockée
  valide (la logique actuelle ne distingue que `"fr"` d'un défaut `"en"`).
- Import statique du dictionnaire, dans la continuité du choix déjà fait pour FR/EN : pas de chargement HTTP
  ni de détection navigateur, une app desktop doit rester utilisable hors ligne (docs/08).
- Mise à jour du sélecteur de langue des Réglages pour proposer l'espagnol, avec les composants du Design
  System existants uniquement.
- Vérification de non-régression de mise en page avec des chaînes plus longues qu'en anglais (risque déjà
  rencontré avec le français, cf. le récent correctif de débordement de navigation FR).

**Jalon mesurable**
- Un test automatisé compare les clés de `es.json` à celles de `en.json` et échoue si une clé manque ou est
  en trop — même garde-fou que celui qui protège déjà FR contre EN.
- Changer la langue vers l'espagnol dans les Réglages met à jour l'intégralité de l'UI immédiatement, sans
  rechargement, testé par un test de composant.
- Revue visuelle sans texte espagnol tronqué ou débordant sur les écrans critiques (Scan, Résultats,
  Réglages), en particulier ceux déjà identifiés sensibles au débordement de texte.

## Au-delà de la V2 (idées non engageantes)

Les trois idées précédemment listées ici (restauration guidée, tableau de bord multi-workspace, espagnol)
ont été précisées et promues en Phases 14 à 16 ci-dessus, à la demande explicite du produit. Aucune autre
idée non engageante n'est identifiée pour le moment ; cette section reste le point d'entrée pour toute
proposition future qui ne justifie pas encore un jalon mesurable.
