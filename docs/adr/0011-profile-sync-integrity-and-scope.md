# ADR 0011 — Synchronisation de profil : portée, intégrité et rejet de version

## Statut

Accepté (Phase 13, docs/09-roadmap-v2.md).

## Contexte

Le jalon demande d'exporter/importer, dans un fichier unique versionné, le profil utilisateur complet
(exclusions, favoris, profils de scan de la Phase 10, règles utilisateur personnelles) d'une machine à
l'autre — "pas un service cloud propriétaire... un fichier signé/horodaté que l'utilisateur transporte
lui-même." Deux points restaient à trancher à l'implémentation : (1) ce que "signé" signifie concrètement
dans un projet qui n'a aujourd'hui aucune infrastructure de clés/PKI, et (2) exactement quels champs
d'`AppConfig` (`favorites`, `enabled_plugins`, `scan_profiles`, `report_branding`,
`default_scan_options.permanent_exclusions`) appartiennent à un "profil personnel portable".

## Décision

**Périmètre du profil : exactement les 4 éléments cités par le jalon, jamais `AppConfig` en entier.**
`SyncedProfile` (`wg-domain::entities`) regroupe `favorites`, `permanent_exclusions`
(`default_scan_options.permanent_exclusions`), `scan_profiles` et `rule_files` (contenu brut du répertoire
de règles utilisateur). `enabled_plugins` et `report_branding` sont volontairement exclus :

- Un plugin activé par id (`AppConfig.enabled_plugins`) suppose que le fichier `.wasm` correspondant existe
  déjà sur la machine cible (`WasmPluginDetector::load_from_dir`, docs/adr/0009) — cette phase ne
  synchronise jamais les fichiers de plugins eux-mêmes, donc synchroniser la seule liste d'ids activerait
  silencieusement un état incohérent (un id activé sans plugin correspondant, simplement inerte, mais
  trompeur pour l'utilisateur qui croirait avoir transporté sa configuration complète).
- `report_branding` est une donnée de contexte/équipe (en-tête/pied de page d'un rapport), pas une
  préférence personnelle portable au même titre qu'un favori ou une exclusion.

**`integrity_hash` : une somme de contrôle BLAKE3, pas une signature cryptographique PKI.** Une vraie
signature (Ed25519 ou équivalent) exigerait une gestion de clés (où sont-elles stockées ? par utilisateur ?
par machine ? comment les renouveler ?) hors de portée de cette phase et non demandée explicitement par le
jalon, qui ne parle que de rejeter "un fichier de profil corrompu" — un problème d'intégrité accidentelle,
pas de falsification malveillante délibérée par un tiers. `blake3` est déjà une dépendance workspace
(Phase 11, détection de doublons) : la réutiliser ici évite toute dépendance nouvelle. Le hash est calculé
sur la sérialisation JSON canonique du profil (`integrity_hash` lui-même vidé avant hachage, puisqu'un champ
ne peut pas dépendre de sa propre valeur), dans le nouveau `SyncProfileUseCase` (`wg-application`) — jamais
dans `wg-domain`, qui reste un porteur de données pur sans dépendance à `blake3` pour ce type. Documenté
honnêtement comme une limite connue, même principe que `PluginDescriptor.verified` (toujours `false`,
ADR 0009) : la garantie réelle offerte n'est jamais surestimée dans la documentation.

**Rejet strict par version, jamais une tentative d'interprétation "au mieux".** `format_version !=
CURRENT_SYNCED_PROFILE_VERSION` (1 aujourd'hui) est rejeté avec un message mentionnant les deux valeurs.
Combiné à la vérification d'intégrité, la validation complète (parsing JSON → version → hash) a lieu avant
tout appel à `ConfigRepositoryPort::save`/`RulesRepositoryPort::import_user_rule_files` — un profil qui
échoue à l'une de ces vérifications ne modifie jamais l'état de la machine destination, jamais partiellement
(jalon mesurable explicite).

**`RulesRepositoryPort` gagne deux méthodes additives à défaut, pas un nouveau port dédié.**
`export_user_rule_files`/`import_user_rule_files` portent sur la même ressource que `load_rule_set` lit déjà
(le répertoire de règles utilisateur) — contrairement au Tier 2 WASM (ADR 0009, un mécanisme de détection
entièrement distinct qui justifiait un nouveau port par Interface Segregation), il s'agit ici d'une
extension Ouvert/Fermé du port existant, même pattern que `ReportGeneratorPort::generate_html_with_branding`
(Phase 10). Défaut `Ok(Vec::new())`/`Ok(())` : une implémentation de `RulesRepositoryPort` qui ne gère pas de
répertoire utilisateur reste conforme sans rien changer.

**Import : ajoute/écrase par nom de fichier, ne purge jamais le répertoire cible.** Un fichier de règle déjà
présent sur la machine destination mais absent du profil importé n'est jamais supprimé — seuls les fichiers
listés dans `rule_files` sont écrits (en écrasant un éventuel homonyme). Cohérent avec la philosophie déjà
établie de `rule_merge::merge` (fusion additive par id, jamais une purge), appliquée ici au niveau fichier
plutôt qu'au niveau règle parsée.

**Portée : `wg-cli` uniquement, pas d'écran Réglages desktop.** Le jalon ne mentionne qu'un test
d'intégration bout en bout ; le cas d'usage décrit (clé USB, dépôt Git privé) est un geste ponctuel de
power-user, cohérent avec une commande CLI (`wg profile export`/`import`) plutôt qu'un bouton cliqué
fréquemment dans l'interface. Documenté explicitement plutôt qu'omis silencieusement — une extension future
vers l'UI desktop resterait possible sans changement d'architecture (`SyncProfileUseCase` ne connaît rien de
`wg-cli`).

## Conséquences

- `AppConfig` (`wg-domain::ports::config_repository_port`) gagne `PartialEq` (dérivé, additif) — nécessaire
  pour comparer l'état avant/après import dans les tests, sans impact sur le format JSON persisté.
- Le format de fichier est un unique JSON (pas une archive zip/tar) : `rule_files` y est simplement une
  liste de `{name, contents}`, cohérent avec "un fichier unique" du jalon et évitant toute nouvelle
  dépendance de compression.
- Une évolution future du format (ex. Phase 14+ ajoutant un nouveau champ à synchroniser) suit le principe
  directeur #4 déjà établi (docs/09-roadmap-v2.md) : un champ additif avec valeur par défaut, jamais un
  champ retiré — `CURRENT_SYNCED_PROFILE_VERSION` n'a besoin d'être incrémenté que pour un changement non
  rétrocompatible (retrait/changement de sens d'un champ existant).
