# Référence de la commande `wg`

`wg` regroupe l'analyse de workspaces (`scan`, `report`, `clean`, `audit`, `profile`) et la boîte à outils
PC. Chaque commande de la boîte à outils a un alias français.

## Installation (Windows)

```powershell
powershell -ExecutionPolicy Bypass -File scripts\install-cli.ps1
```

Le script compile `wg.exe`, le copie dans `%LOCALAPPDATA%\WorkspaceGuardian\bin` et ajoute ce dossier au
PATH utilisateur (sans droits administrateur). Ouvrez ensuite un **nouveau** terminal (cmd, PowerShell ou
Windows Terminal). Désinstallation : `scripts\install-cli.ps1 -Uninstall`.

## Vue d'ensemble

| Commande | Alias | Rôle |
|---|---|---|
| `wg --version` | `wg -V` | Afficher la version installée |
| `wg packs` | `wg aide-pc` | Liste les packs et leur commande |
| `wg health` | `wg verifier` | Vérifier l'état de mon PC |
| `wg size <dossier>` | `wg poids` | Peser un répertoire |
| `wg free` | `wg liberer` | Libérer de l'espace |
| `wg ram` | `wg memoire` | Libérer de la RAM |
| `wg tweak …` | `wg reglages` | Réglages réversibles |
| `wg maintenance …` | `wg reparer` | Réparation et opérations ponctuelles |
| `wg startup …` | `wg demarrage` | Programmes au démarrage |
| `wg apps …` | `wg applis` | Applications installées |
| `wg services …` | — | Services optionnels |
| `wg journal` | — | Historique des actions |
| `wg scan`, `report`, `clean`, `audit`, `profile` | — | Analyse de workspaces (inchangé) |

Toutes les commandes de lecture acceptent `--json`.

## Vérifier l'état de mon PC

```text
wg health                                   bilan texte : score, système, contrôles, recommandations
wg health --json                            bilan structuré (supervision, scripts)
wg health --presentation etat.html --open   présentation animée autonome, ouverte dans le navigateur
```

## Peser un répertoire

```text
wg size C:\dev --top 10
wg poids . --json
```

Parcours parallèle en streaming (aucune liste de fichiers en mémoire). Les éléments illisibles sont
comptés et signalés.

## Libérer de l'espace

```text
wg free                         prévisualisation ; cibles sûres pré-cochées [x]
wg free --dev                   ajoute les caches de développement (npm, Gradle, NuGet, pip, Cargo…)
wg free --targets user-temp,recycle-bin
wg free --all --yes             toutes les cibles non vides, sans question (scripts)
```

Sans `--yes`, `wg free` demande une seule confirmation dans un terminal interactif, et se contente de la
prévisualisation dans un script. Les cibles `(admin)` sont vidées sous une seule invite UAC.

## Libérer de la RAM

```text
wg ram                           applications en cours, les plus gourmandes d'abord (--all, --json)
wg ram sleep chrome              veille douce : RAM rendue, application utilisable       (alias veille)
wg ram freeze discord            gel complet jusqu'au réveil                             (alias geler)
wg ram wake discord              réveille une application ; --all pour toutes            (alias reveiller)
wg ram close chrome              fermeture normale, l'application peut proposer d'enregistrer (alias fermer)
wg ram close chrome --force      arrêt immédiat : le travail non enregistré est perdu
wg ram clean                     plan intelligent, puis confirmation                     (alias intelligent)
wg ram auto                      un passage automatique (planifiable)
wg ram allow chrome always       autorisation du mode intelligent : always | ask | never (alias autoriser)
wg ram settings --threshold 85 --watch true
```

`--yes` confirme sans question. Sur `wg ram clean`, il ne couvre que les mises en veille : chaque fermeture
reste demandée. `wg ram auto` n'agit qu'au-dessus du seuil, par mise en veille, et sur les seules applications
`always`. Windows, l'antivirus, Workspace Guardian et le terminal qui l'exécute sont refusés.

## Réglages (accélérer, vie privée, personnaliser)

```text
wg tweak list --pack privacy        [x] actif · ★ recommandé · (admin)
wg tweak enable show-extensions long-paths
wg tweak disable copilot
wg tweak recommended --pack privacy
wg tweak restore show-extensions    rejoue les valeurs exactes d'avant
```

## Maintenance

```text
wg maintenance list --pack repair
wg maintenance run sfc-scan
wg maintenance run restore-point --yes
```

Identifiants : `restore-point`, `sfc-scan`, `dism-restore-health`, `defender-quick-scan`,
`firewall-enable`, `dns-flush`, `network-reset`, `store-cache-reset`, `power-high-performance`,
`power-balanced`, `drive-optimize`, `dism-component-cleanup`, `hibernation-off`, `hibernation-on`,
`explorer-restart`.

## Démarrage, applications, services

```text
wg startup list
wg startup disable hkcu:OneDrive        réversible : wg startup enable hkcu:OneDrive
wg apps list --search adobe
wg apps uninstall "hklm:{GUID}"         lance le désinstalleur officiel
wg services list --optional
wg services set DiagTrack disabled      automatic | manual | disabled (services optionnels uniquement)
```

## Journal

```text
wg journal --limit 20
```

Le journal (`toolkit-journal.jsonl`, dossier de données de l'application) est partagé avec l'application
desktop : un réglage appliqué en CLI se restaure depuis l'interface, et inversement.

## Codes de sortie

`0` succès · `1` erreur (message sur la sortie d'erreur) · `2` seuil dépassé (`wg audit` uniquement).
