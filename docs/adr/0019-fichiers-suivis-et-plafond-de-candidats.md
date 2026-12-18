# ADR 0019 — Fichiers suivis par Git et plafond de candidats

## Statut

Accepté (V4, correctifs de sûreté de `wg scan` / `wg clean` / scan desktop).

## Contexte

1. Le risque d'un candidat dépendait uniquement de la règle reconnue (dossier + fichier déclencheur). Un
   `node_modules`, un `.log` ou un `dist` **versionné** était donc classé `Safe`, et supprimé.
2. Seuls les 200 plus gros candidats étaient conservés, sans le dire. Les petits artefacts sûrs étaient
   évincés par les gros dossiers non reconnus ; l'aperçu ne correspondait pas à ce qui existait.

## Décision

### Suivi Git

- Port `VersionControlPort` (`wg-domain`), adaptateur `GitTrackingInspector` (`wg-infra-fs`) : un
  `git ls-files -z` par dépôt concerné, lu en flux, dépôts interrogés en parallèle.
- En fin de scan : candidat contenant des fichiers suivis → `HighRisk`, motif ajouté à la description, taille
  retirée de l'espace récupérable.
- Dépôt illisible ou Git absent → statut **inconnu** → au moins `ReviewRecommended`. Jamais « non suivi ».
- Nouvelle vérification juste avant suppression (`ExecuteCleanupUseCase`) : un candidat encore annoncé `Safe`
  ou `ReviewRecommended` qui contient des fichiers suivis est refusé, même marqué comme revu.

Le format de `.git/index` n'est pas lu directement : il a plusieurs versions, et une erreur de lecture
passerait pour « non suivi ». `core.fsmonitor` est neutralisé : un dépôt analysé n'exécute rien.

### Plafond

- 10 000 candidats, compactage en temps linéaire amorti au lieu d'une insertion triée.
- Les candidats actionnables passent avant les agrégats bruts `HighRisk`.
- `ScanOutcome.omitted_candidates` compte les candidats écartés ; la CLI l'écrit sur la sortie d'erreur et
  l'écran Résultats l'affiche.

## Mesures (dossier `MOI`, poste de test)

| | Avant | Après |
|---|---|---|
| Candidats listés | 200 | 865, 0 omis |
| Candidats `Safe` contenant des fichiers suivis | non vérifié | 0 sur 141 (contrôle indépendant par `git ls-files`) |

## Conséquences

- Sans Git installé, aucun artefact situé dans un dépôt n'est pré-sélectionné.
- Un dépôt refusé par Git (`safe.directory`) est traité comme inconnu.
