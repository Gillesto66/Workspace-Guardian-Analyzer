# Guide — Ajouter un écosystème sans toucher au cœur

Ce guide s'adresse à un contributeur qui veut faire reconnaître un nouveau langage/build-system par
Workspace Guardian (ex. un 12e écosystème après les 11 déjà livrés en v1 — docs/05-moteur-regles.md §8).

**Objectif du jalon Phase 2** (docs/06-roadmap.md) : suivre ce seul guide, sans modifier une ligne dans
`crates/wg-domain` ni `crates/wg-infra-rules`, en moins d'une heure.

## 1. Ce que vous allez créer

Un unique fichier YAML déclaratif : `rules/ecosystems/<votre_id>.yaml`. C'est tout. Aucune recompilation
du moteur n'est nécessaire — le fichier est embarqué automatiquement au prochain build
(`include_str!` dans `crates/wg-infra-rules/src/embedded.rs` liste les fichiers bundled ; voir §5 si vous
contribuez au dépôt officiel plutôt qu'à une règle personnelle).

## 2. Anatomie d'une règle

```yaml
ecosystem:
  id: mon_ecosystem          # snake_case, ^[a-z][a-z0-9_]*$ — unique, sert de clé de fusion
  name: "Mon Écosystème"      # nom lisible affiché dans l'UI
  version: 1                  # entier >= 1

triggers:
  - file: mon-fichier.toml    # nom exact, ou pattern glob simple (ex. "*.myext")
  # - file: autre-fichier.json  # plusieurs triggers alternatifs possibles ; un seul suffit à activer la règle

targets:
  - id: cache_build            # snake_case, ^[a-z][a-z0-9_]*$ — unique au sein de cette règle
    pattern: .mon-cache        # chemin relatif au dossier où le trigger a été trouvé
    kind: directory             # "directory" ou "file"
    risk: safe                  # "safe" | "review-recommended" | "high-risk" (docs/04 §2) — "advanced" existe aussi mais n'est jamais assigné par une règle d'écosystème
    category: build-cache       # voir §3 pour la liste complète
    description: "Cache de build, régénérable via `mon-outil build`"
```

### Champs — sémantique et contraintes (voir aussi `rules/schema/ecosystem-rule.schema.json`)

| Champ | Obligatoire | Contrainte |
|---|---|---|
| `ecosystem.id` | oui | `^[a-z][a-z0-9_]*$`, unique — sert de clé de fusion bundled/utilisateur |
| `ecosystem.name` | oui | non vide |
| `ecosystem.version` | oui | entier >= 1 |
| `triggers[].file` | au moins un | nom exact ou glob simple (`*.ext`) |
| `targets[].id` | oui | `^[a-z][a-z0-9_]*$`, unique dans cette règle |
| `targets[].pattern` | oui | chemin relatif au dossier du trigger (peut être imbriqué, ex. `vendor/bundle`) |
| `targets[].kind` | oui | `directory` ou `file` — un target `compile_commands.json` (C/C++) est `file` |
| `targets[].risk` | oui | `safe` (régénérable quasi certain), `review-recommended` (à vérifier), `high-risk` (jamais en sélection groupée) — `advanced` existe au niveau domaine mais est réservé aux plugins/Custom Cleanup, jamais à une règle d'écosystème |
| `targets[].category` | oui | `dependencies`, `build-cache`, `virtual-env`, `logs`, `archive`, `video-media`, `database-file`, `sql-dump`, `iso-image`, `large-binary`, `other` |
| `targets[].description` | oui | non vide, affichée à l'utilisateur |

## 3. Garde-fou non désactivable (à connaître, pas à contourner)

Un `target.pattern` qui toucherait `.git`, `.hg`, `.svn`, `.jj`, `.ssh` ou `.gnupg` (à n'importe quel
niveau du chemin) est **silencieusement ignoré par le moteur**, quelle que soit la règle
(`wg-domain::services::rules_engine::HARD_DENYLIST`, docs/05-moteur-regles.md §4). Ce n'est pas
contournable — inutile d'essayer, et inutile de vous en soucier pour un écosystème légitime.

## 4. Valider votre règle localement

```sh
cargo run -p xtask -- validate-rules-schema
```

Cette commande valide **tous** les fichiers `rules/ecosystems/*.yaml` (le vôtre inclus) contre les mêmes
contraintes que le schéma JSON, sans lancer l'application. Une erreur de format s'affiche avec le chemin du
fichier et un message clair.

## 5. Tester la reconnaissance de bout en bout (optionnel mais recommandé)

Créez une fixture minimale (répertoire réel) reproduisant votre trigger + au moins une cible, et ajoutez un
test au style de `tests/integration/ecosystem_fixtures_golden.rs` :

```sh
mkdir -p tests/fixtures/ecosystems/mon_ecosystem/.mon-cache
echo "contenu" > tests/fixtures/ecosystems/mon_ecosystem/mon-fichier.toml
printf '0123456789abcdef' > tests/fixtures/ecosystems/mon_ecosystem/.mon-cache/placeholder
```

Puis ajoutez une fonction `scan_mon_ecosystem_project()` dans `tests/integration/ecosystem_fixtures_golden.rs`
(copiez une fonction existante, ex. `scan_php_project`, et adaptez `ecosystem_id`/`fixture_dir_name`/
`ExpectedTarget`). Lancez :

```sh
cargo test -p wg-integration-tests --test ecosystem_fixtures_golden
```

## 6. Où déposer votre règle

- **Contribution au dépôt officiel** (nouvel écosystème bundled, disponible pour tout le monde dès
  l'installation) : ajoutez `rules/ecosystems/<id>.yaml`, puis ajoutez une ligne
  `include_str!("../../../rules/ecosystems/<id>.yaml")` dans `crates/wg-infra-rules/src/embedded.rs`
  (§`BUNDLED_YAML`) — c'est la seule modification de code nécessaire, purement mécanique (une ligne, pas de
  logique), pour que votre règle soit embarquée dans le binaire. Ouvrez une Pull Request.
- **Règle personnelle** (pas de modification du dépôt, effet immédiat sans recompilation) : déposez le même
  fichier YAML dans votre répertoire de configuration utilisateur
  (`~/.config/workspace-guardian/rules/` sur Linux, `%APPDATA%/workspace-guardian/rules/` sur Windows,
  `~/Library/Application Support/workspace-guardian/rules/` sur macOS). Elle est fusionnée au prochain
  scan (rechargement à chaud, docs/05-moteur-regles.md §6) — aucune recompilation, aucun redémarrage.
  Un id identique à une règle bundled **écrase** cette dernière ; un id différent s'ajoute.

## 7. Erreurs fréquentes

- **Oublier `kind: file` pour une cible qui n'est pas un dossier** (ex. un fichier de métadonnées généré) —
  le moteur ne fera pas d'erreur, mais l'UI (Phase 5) affichera la mauvaise icône/action.
- **Cibler un nom trop générique** (ex. `env`, `build`) sans réfléchir au risque — préférez
  `review-recommended` à `safe` si le dossier peut légitimement contenir des artefacts commités
  intentionnellement
  (docs/01-risques-cas-limites.md §5, cf. la règle `dist` de Node.js).
- **Pattern imbriqué mal résolu** : `pattern` est toujours relatif au dossier où le *trigger* a été trouvé,
  jamais à un sous-dossier découvert entre-temps.
