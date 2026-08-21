# Guide utilisateur

Ce guide s'adresse à quelqu'un qui installe et utilise Workspace Guardian pour la première fois — pas à un
contributeur du moteur (voir [docs/guides/authoring-ecosystem-rules.md](authoring-ecosystem-rules.md) pour
ça, ou [CONTRIBUTING.md](../../CONTRIBUTING.md) pour contribuer au code).

## 1. Installation

**Artefacts pré-construits** : voir la page [Releases](https://github.com/Gillesto66/Workspace-Guardian-Analyzer/releases)
du dépôt pour l'installeur de votre OS (`.msi` Windows, `.dmg` macOS, `.AppImage`/`.deb` Linux).

⚠️ **Ces installeurs ne sont pas signés** (aucun certificat de signature de code n'est disponible pour ce
projet à ce stade) : votre OS affichera un avertissement (SmartScreen sur Windows, Gatekeeper sur macOS) —
c'est attendu, pas un signe de corruption. Vous devrez explicitement autoriser l'exécution ("Plus
d'informations → Exécuter quand même" sur Windows, clic droit → Ouvrir sur macOS).

**Depuis les sources** (toujours disponible, recommandé si vous êtes vigilant sur la provenance du binaire) :

```sh
git clone https://github.com/Gillesto66/Workspace-Guardian-Analyzer.git
cd Workspace-Guardian-Analyzer/apps/desktop
npm install
npm run tauri build
```

L'installeur produit se trouve alors dans `apps/desktop/src-tauri/target/release/bundle/`.

## 2. Premier scan

1. Au démarrage, l'écran **Dashboard** propose de déposer un dossier ou de cliquer pour en choisir un
   (bouton "Drop a folder here or Browse").
2. Deux options avant de lancer :
   - **Follow symlinks** : suit les liens symboliques pendant le parcours (désactivé par défaut — un lien
     symbolique est catalogué mais jamais suivi, voir docs/01-risques-cas-limites.md §1).
   - **Dry run** : le scan lit réellement le disque, mais aucune suppression ne serait jamais exécutée par
     ce même mode — utile pour une première exploration sans risque.
3. **Start Scan** lance l'analyse ; l'écran **Scanner** affiche la progression en direct (fichiers/
   répertoires traités, débit, journal de parcours). Vous pouvez interrompre à tout moment
   (**Abort Scan**) — l'interruption est perçue en moins de 200 ms.
4. Une fois terminé, **View Results** ouvre l'écran des résultats.

## 3. Comprendre les niveaux de risque

Chaque candidat au nettoyage porte un niveau de risque, jamais deviné au hasard :

| Niveau | Signification | Exemple |
|---|---|---|
| **Safe** | Reconnu par une règle contextuelle validée (trigger file présent) — régénérable avec une quasi-certitude. | `node_modules` à côté d'un `package.json` |
| **Review Recommended** | Reconnu, mais pouvant légitimement contenir des éléments commités intentionnellement — nécessite une vérification. | `dist/` (peut contenir des assets livrés) |
| **Advanced** | Correspond à une règle personnalisée (plugin ou Custom Cleanup) ou nécessite une compréhension technique. | Une règle de nettoyage personnalisée créée par l'utilisateur |
| **High Risk** | Détection heuristique ou agrégat brut de taille, sans garantie contextuelle — jamais sélectionnable en masse. | Un dossier volumineux sans règle reconnue |

**Un dossier `Review Recommended`/`Advanced`/`High Risk` sélectionné exige une revue individuelle** avant la
confirmation finale — ce n'est pas un bug, c'est la garde-fou décrit dans docs/01-risques-cas-limites.md §8.
Une liste de chemins
(`.git`, `.hg`, `.svn`, `.jj`, `.ssh`, `.gnupg`) n'est **jamais** proposée, quelle que soit la règle
correspondante.

## 4. Supprimer et restaurer

- Toute suppression passe par la corbeille système quand elle est disponible pour le chemin ciblé (jamais
  une suppression définitive silencieuse). Si la corbeille n'est pas disponible (ex. certains montages
  réseau), une confirmation textuelle supplémentaire est exigée avant une suppression définitive.
- Chaque suppression est journalisée (écran **History**) avec l'espace avant/après.
- **Restaurer un élément** se fait depuis la corbeille de votre OS, pas depuis Workspace Guardian :
  - Windows : Corbeille (Explorateur de fichiers).
  - macOS : `~/.Trash` (Finder → Corbeille).
  - Linux : selon l'environnement (GNOME/KDE suivent la spécification XDG Trash — dossier "Corbeille" dans
    le gestionnaire de fichiers).

## 5. Réglages

Écran **Settings** :

- **Appearance** : clair / sombre / système.
- **Language** : anglais / français (choix persisté localement, indépendant du reste de la configuration).
- **Exclusions** : chemins jamais proposés au nettoyage, quelle que soit la règle.
- **Favorites** : chemins marqués pour un accès rapide dans les résultats.

## 6. Reprise après interruption

Le moteur garde la trace des sous-arbres déjà entièrement traités pendant un scan (docs/01-risques-cas-limites.md
§7) : si le processus s'arrête en cours de route sur un très grand arbre, une reprise ne retraite jamais un
sous-arbre déjà marqué complet.

**Périmètre de cette version** : la reprise est disponible via le binaire en ligne de commande —

```sh
wg scan <chemin> --resume
```

L'application desktop ne propose pas encore de bouton "Reprendre" dédié dans l'interface (prévu pour une
prochaine version) ; en cas d'interruption pendant un scan lancé depuis l'app, relancer le même scan depuis
la ligne de commande avec `--resume` bénéficie de la reprise dès aujourd'hui.
