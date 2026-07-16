# Prise en main — vous venez d'arriver depuis GitHub

Vous êtes sur le dépôt GitHub de **Workspace Guardian**, un analyseur de workspace de développement
Open Source. Ce document est le point d'entrée le plus court possible entre "je découvre ce projet" et
"j'ai l'application qui tourne devant moi". Pour l'usage détaillé (niveaux de risque, restauration depuis
la corbeille, réglages), voir [docs/guides/user-guide.md](user-guide.md) une fois installé.

## C'est quoi, en une phrase ?

Un logiciel desktop qui analyse un dossier de développement (workspace) et repère ce qui peut être
nettoyé sans risque — `node_modules`, caches de build, environnements virtuels — en se basant sur une
détection **contextuelle** (fichiers déclencheurs réels du projet), jamais sur une simple recherche de nom.
Aucune suppression n'a jamais lieu sans validation explicite, et tout passe par la corbeille système quand
elle est disponible. Voir [docs/00-analyse-besoin.md](../00-analyse-besoin.md) pour la vision complète.

## Option A — Télécharger un installeur (le plus rapide)

Allez sur l'onglet [Releases](https://github.com/Gillesto66/Workspace-Guardian-Analyzer/releases) du
dépôt et téléchargez l'installeur de votre OS :

| OS | Fichier |
|---|---|
| Windows | `.msi` |
| macOS | `.dmg` |
| Linux | `.AppImage` ou `.deb` |

⚠️ **Ces installeurs ne sont pas signés** (aucun certificat de signature de code n'est disponible pour ce
projet à ce stade). Votre OS va afficher un avertissement de sécurité au premier lancement — c'est attendu,
pas un signe de corruption :

- **Windows** : SmartScreen bloque le lancement → "Informations complémentaires" → "Exécuter quand même".
- **macOS** : Gatekeeper refuse l'ouverture → clic droit sur l'app → "Ouvrir" → confirmer dans la boîte de
  dialogue (nécessaire une seule fois).
- **Linux** : rendre l'AppImage exécutable (`chmod +x *.AppImage`) avant de le lancer.

## Option B — Construire depuis les sources

Prérequis : [Rust stable](https://rustup.rs/) (le `rust-toolchain.toml` du dépôt épingle la version
exacte automatiquement) et [Node.js 22+](https://nodejs.org/).

```sh
git clone https://github.com/Gillesto66/Workspace-Guardian-Analyzer.git
cd Workspace-Guardian-Analyzer/apps/desktop
npm install
npm run tauri build
```

L'installeur généré se trouve dans `apps/desktop/src-tauri/target/release/bundle/`. Pour lancer en mode
développement sans construire d'installeur :

```sh
npm run tauri dev
```

## Option C — Juste le moteur, sans interface (CLI)

Pour scripter un scan ou l'intégrer à un pipeline, sans passer par l'application desktop :

```sh
cargo run -p wg-cli -- scan /chemin/vers/votre/workspace
```

Voir `wg-cli --help` pour les sous-commandes (`scan`, `report`, `clean`) et leurs options.

## Et ensuite ?

- **Premier scan, niveaux de risque, restauration** : [docs/guides/user-guide.md](user-guide.md).
- **Ajouter un écosystème** (langage/build-system non couvert) sans toucher au cœur :
  [docs/guides/authoring-ecosystem-rules.md](authoring-ecosystem-rules.md).
- **Comprendre l'architecture** avant de contribuer : [README.md](../../README.md) puis
  [docs/02-architecture.md](../02-architecture.md).
- **Contribuer du code** : [CONTRIBUTING.md](../../CONTRIBUTING.md).
- **Signaler une vulnérabilité** (jamais via une issue publique) : [SECURITY.md](../../SECURITY.md).
- **Ce qui est prévu pour la suite** : [docs/09-roadmap-v2.md](../09-roadmap-v2.md).
