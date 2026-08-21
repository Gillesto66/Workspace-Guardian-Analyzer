# Setup — Mettre le projet en ligne sur GitHub

Ce document liste les commandes exactes pour publier ce dépôt (actuellement local, jamais poussé) sur
GitHub, créer le tag `v1.0.0`, et déclencher la première release. Aucune de ces commandes n'a été exécutée
automatiquement : la publication d'un dépôt est une action visible publiquement et difficile à annuler
proprement, elle reste une décision explicite du mainteneur.

## 0. État actuel (vérifié)

```sh
git log --oneline          # 19 commits logiques, du scaffold au statut v1.0.0
git tag -n1                # v1.0.0 (tag annoté, présent localement)
git remote -v               # origin -> https://github.com/Gillesto66/Workspace-Guardian-Analyzer.git
git status                  # working tree clean
```

## 1. Créer le dépôt distant (si ce n'est pas déjà fait)

Si `https://github.com/Gillesto66/Workspace-Guardian-Analyzer` n'existe pas encore :

- Via l'interface GitHub : New repository → nom `Workspace-Guardian-Analyzer` → **ne pas** cocher
  "Initialize with README" (le dépôt local a déjà tout son historique ; initialiser côté GitHub créerait un
  commit distant en conflit).
- Ou via `gh` si vous l'installez (`winget install --id GitHub.cli`, puis `gh auth login`) :

```sh
gh repo create Gillesto66/Workspace-Guardian-Analyzer --public --source=. --remote=origin
```

`gh` n'est pas installé dans l'environnement où ce dépôt a été préparé — la création via l'interface web
ci-dessus est l'option qui ne dépend d'aucun outil supplémentaire.

## 2. Pousser la branche et le tag

```sh
git push -u origin main
git push origin v1.0.0
```

Ces deux commandes sont indépendantes : la première publie l'historique de commits, la seconde le tag
annoté. Les deux sont nécessaires pour que `.github/workflows/release.yml` (déclenché sur `v*`) et
`.github/workflows/ci.yml`/`bench.yml` (déclenchés sur push/PR vers `main`) s'exécutent.

## 3. Vérifier que la CI se déclenche

Après le push, sur `https://github.com/Gillesto66/Workspace-Guardian-Analyzer/actions` :

- `CI` (`ci.yml`) doit se lancer sur les 3 OS (fmt/clippy/test/fitness-functions + job frontend).
- `Benchmarks` (`bench.yml`) se lance aussi sur ce push (chemins `crates/wg-domain/**` etc. modifiés dans
  ce premier push).
- `Release` (`release.yml`) se lance car le tag `v1.0.0` vient d'être poussé — construit les installeurs
  (non signés, voir `docs/guides/getting-started.md`) sur les 3 OS et les attache à une **Release en
  brouillon** (`releaseDraft: true`) : rien n'est visible publiquement tant que vous ne la publiez pas
  vous-même.

C'est le tout premier run réel de ces workflows sur des runners GitHub dédiés — `perf/README.md` documente
déjà que les mesures de performance locales précédentes ne sont pas directement comparables à ce premier
run CI (bruit de mesure sur poste de développement partagé).

## 4. Publier la Release (après vérification)

Une fois que le job `release.yml` a terminé et attaché les artefacts :

1. Aller sur `https://github.com/Gillesto66/Workspace-Guardian-Analyzer/releases`.
2. Ouvrir le brouillon `Workspace Guardian v1.0.0`, vérifier que les 3 installeurs (`.msi`, `.dmg`,
   `.AppImage`/`.deb`) sont bien attachés.
3. Cliquer **Publish release** quand vous êtes prêt à la rendre publique — pas avant.

Avec `gh` installé, l'équivalent en ligne de commande (après avoir vérifié le brouillon) :

```sh
gh release view v1.0.0        # inspecter le brouillon
gh release edit v1.0.0 --draft=false   # publier
```

## 5. Réglages recommandés du dépôt (optionnel, une fois public)

- **Branch protection** sur `main` : exiger que `CI` passe avant de fusionner une PR (Settings → Branches
  → Add rule). Cohérent avec `docs/07-tests-acceptation.md §7` ("revue de code obligatoire... avant
  fusion").
- **Description + topics** du dépôt (Settings → général) : reprendre la première phrase du README
  ("Analyse intelligemment un workspace de développement...").
- **Secrets** pour une future signature de code (`docs/guides/getting-started.md` documente l'absence
  actuelle de certificat) : `Settings → Secrets and variables → Actions`, à ajouter seulement si des
  certificats sont acquis — `release.yml` n'en a besoin d'aucun pour fonctionner tel quel (installeurs non
  signés).

## Résumé — la séquence minimale

```sh
git push -u origin main
git push origin v1.0.0
# attendre la fin des workflows sur l'onglet Actions, puis :
# publier la release depuis l'interface GitHub (bouton "Publish release")
```

Ces 12 derniers jours, j'ai travaillé sur un projet personnel qui avait un double objectif : résoudre un problème que je rencontrais régulièrement dans mes workspaces de développement... et apprendre Rust de manière concrète.

Le résultat est **Workspace Guardian Analyser**, une application desktop multiplateforme qui analyse un workspace de développement et identifie intelligemment les fichiers et dossiers pouvant être nettoyés, sans suppression aveugle.

L'idée n'était pas de créer un simple "cleaner", mais un outil capable de prendre des décisions en fonction du contexte de chaque écosystème, avec une priorité absolue : **ne jamais compromettre le projet de l'utilisateur**.

Au-delà de l'application elle-même, ce projet m'a permis de mettre en pratique plusieurs compétences que je souhaitais réellement approfondir :

• Développement en **Rust**
• Mise en œuvre d'une **Clean Architecture** complète
• Séparation stricte des responsabilités
• Développement piloté par les tests
• Gestion de la performance sur de très gros workspaces
• Interface desktop moderne avec Tauri + React

Le dépôt est entièrement **open source** et la première version est déjà utilisable.

Une V2 est déjà en préparation avec de nouvelles fonctionnalités et davantage de possibilités de personnalisation.

Si vous souhaitez le tester, signaler un problème, proposer une amélioration ou simplement contribuer au projet, vos retours seront les bienvenus.

Le lien du dépôt GitHub est en commentaire (ou dans mon profil).

#RustLang #Rust #CleanArchitecture #OpenSource #SoftwareEngineering #DesktopDevelopment #Tauri #ReactJS #TypeScript #DeveloperTools #CodeQuality #Architecture #GitHub

