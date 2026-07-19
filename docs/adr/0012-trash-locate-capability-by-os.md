# ADR 0012 — Localisation d'un élément dans la corbeille : capacités réelles par OS

## Statut

Accepté (Phase 14, docs/09-roadmap-v2.md).

## Contexte

Le jalon demande une action "Localiser dans la corbeille" sur chaque entrée d'historique dont l'issue est
`MovedToTrash`, avec une exigence explicite : vérifier **avant** le développement si le crate `trash`
(ADR 0004, épinglé en version `5`, résolu en `5.2.6`) expose une capacité fiable de localisation sur les
trois OS cibles, et documenter un repli explicite si non. Cette ADR consigne cette vérification, faite en
inspectant le code source vendored du crate (`trash 5.2.6`) et de `tauri-plugin-opener 2.5.4`, déjà des
dépendances du projet.

## Décision

**Le module `os_limited` du crate `trash` (qui expose `list`/`metadata`/`restore_all`/`purge_all`) n'existe
que sur Windows et Unix non-macOS** (`#[cfg(any(target_os = "windows", all(unix, not(target_os = "macos"),
...)))]`) — il n'est tout simplement pas compilé pour macOS. Aucune option Cargo ne débloque cette capacité
sur cette plateforme : ce n'est pas une fonctionnalité désactivée, elle n'existe pas dans le crate.

**Windows** : `TrashItem.id` est directement un chemin réel et actuel (`SIGDN_DESKTOPABSOLUTEPARSING`, ex.
`C:\$Recycle.Bin\<SID>\$R....ext`) — utilisable tel quel après une simple vérification d'existence.

**Linux (spécification XDG Trash)** : `TrashItem.id` est le chemin du fichier de métadonnées
(`<dossier_corbeille>/info/<nom>.trashinfo`), jamais celui du contenu réel — le crate ne l'expose jamais
publiquement, bien qu'il le dérive en interne pour ses propres `restore_all`/`purge_all`. `wg-infra-trash`
reproduit cette dérivation (`<dossier_corbeille>/files/<nom>`) lui-même, documentée dans le code comme une
reconstruction assumée d'après la spécification XDG (publique, stable), pas un contournement d'API privée
du crate.

**macOS** : aucune voie n'existe. La seule API Apple qui pourrait le dire
(`NSFileManager.trashItemAtURL:resultingItemURL:`) est appelée par le crate avec le paramètre de sortie
ignoré (`None`), et ce n'est même pas la méthode de suppression utilisée par défaut (`Finder`/AppleScript,
pas `NsFileManager`). **Repli documenté et appliqué** : ouvrir la racine de la corbeille système (`~/.Trash`,
résolue via `directories::BaseDirs::home_dir()`) plutôt qu'un élément précis, avec un message UI explicite
côté frontend indiquant que la localisation exacte n'est pas garantie sur cet OS — jamais un échec
silencieux, jamais une tentative qui échouerait sans explication.

**`TrashPort` gagne une méthode additive à défaut** (`locate_in_trash`, retournant `TrashLocation::ExactItem
| TrashRootOnly | NotFound`) plutôt que de modifier `move_to_trash`/`TrashReceipt` : la localisation est
résolue à la demande (au moment où l'utilisateur clique), pas enregistrée au moment de la suppression —
`TrashReceipt` ne porte donc aucun nouveau champ, cohérent avec les décisions déjà prises pour cette
struct. `NotFound` est un état légitime (élément déjà purgé de la corbeille par l'utilisateur ou le système
entre-temps), jamais une erreur.

**Le retour de `TrashPort::locate_in_trash` est une donnée, jamais un appel GUI.** `crates/wg-cli` dépend
aussi de `wg-infra-trash`/`TrashPort` et n'a — et ne doit jamais avoir — de dépendance à Tauri. L'appel réel
à `tauri_plugin_opener::reveal_item_in_dir`/`open_path` (déjà une dépendance de l'app desktop, déjà autorisé
par `capabilities/default.json` via `opener:default`, aucun changement nécessaire) reste confiné à la
commande Tauri (`apps/desktop/src-tauri/src/commands/history_commands.rs`), la seule couche du workspace
concernée par du code d'interface graphique.

## Conséquences

- Trois nouveaux tests dans `wg-infra-trash` : un chemin jamais déplacé → `NotFound` (portable, tous OS) ;
  un fichier réellement déplacé puis localisé → `ExactItem` avec un chemin qui existe encore
  (`#[cfg]` Windows/Linux) ; le repli macOS toujours retourné (`#[cfg(target_os = "macos")]`) — chacun ne
  compile que pour l'OS concerné, jamais un test qui échouerait silencieusement sur une plateforme où le
  comportement attendu diffère.
- `wg-infra-trash` gagne une dépendance à `directories` (déjà pinnée au niveau workspace, utilisée
  uniquement par le repli macOS pour résoudre `~/.Trash`).
- L'écran d'historique (`HistoryPage.tsx`) passe d'un affichage résumé par entrée à un affichage repliable
  révélant chaque élément individuellement — nécessaire puisque l'action porte sur un `CleanupHistoryItem`,
  jamais sur une `CleanupHistoryEntry` entière.
