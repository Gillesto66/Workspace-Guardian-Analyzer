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

## Au-delà de la V2 (idées non engageantes)

- Restauration guidée depuis l'application (ouvrir directement l'emplacement de la corbeille système
  correspondant à une entrée d'historique, sans réimplémenter la corbeille elle-même).
- Tableau de bord multi-workspace : vue agrégée de plusieurs racines suivies dans le temps, en s'appuyant
  sur l'historique déjà persistant plutôt que sur un nouveau moteur de suivi.
- Traductions FR/EN étendues à d'autres langues, contribuables par la communauté une fois le projet public
  (structure `app/locales/*.json` déjà prête à accueillir un fichier supplémentaire par langue).
