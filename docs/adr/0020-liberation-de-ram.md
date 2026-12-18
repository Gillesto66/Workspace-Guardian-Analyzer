# ADR 0020 — Libérer de la RAM

## Statut

Accepté (V4). Modèle : `wg-domain::toolkit::memory`. Windows uniquement ; ailleurs, `Unsupported`.

## Contexte

Les « nettoyeurs de RAM » vident en boucle la mémoire de tous les processus : le chiffre baisse, puis chaque
programme relit ses pages sur le disque et le poste ralentit. WGA agit par application, sur demande ou sous
autorisation, et affiche un résultat mesuré.

## Décision

| Moyen | Mécanisme Windows | Accord |
|---|---|---|
| Veille douce | `K32EmptyWorkingSet`, mode économie (EcoQoS), priorité mémoire basse | un clic ; automatisable |
| Gel complet | `NtSuspendProcess` / `NtResumeProcess` | confirmation à chaque fois |
| Fermeture | `WM_CLOSE` aux fenêtres, attente de 5 s | confirmation à chaque fois |
| Fermeture forcée | `TerminateProcess` | seconde confirmation, distincte |

**Seule la veille douce peut être automatique.** Aucun réglage ne permet de fermer ou de geler sans accord.

### Protections

- Liste dans le domaine (`protection_for_executable`) : processus critiques de Windows, tout exécutable situé
  sous le dossier Windows, antivirus connus, `msedgewebview2`, chemin illisible. WGA et tous ses processus
  parents (terminal, éditeur) sont aussi protégés : geler le terminal empêcherait le réveil.
- Contrôle dans le Use Case **et** dans l'adaptateur, juste avant l'action.
- Seuls les processus de la session Windows courante sont listés : jamais les services.
- Un processus est désigné par PID **et** instant de création : un PID réattribué n'est jamais visé.
- Tous les processus d'une application sont ouverts avant d'agir sur le premier. Un gel partiel est défait.
- Le gel est consigné avant d'être exécuté (`memory-policy.json`) : une application gelée se réveille depuis
  l'interface ou la CLI, même après un arrêt de WGA.

### Plan intelligent

Score de 0 à 100, règles pondérées (aucune donnée d'apprentissage n'existe, et le motif doit être lisible) :

| Critère | Poids |
|---|---|
| Part de la RAM totale (maximum à 10 %) | 60 |
| Inactivité du processeur (nulle à 1 % du processeur total) | 25 |
| Sans fenêtre (1), réduite (0,7), visible (0) | 15 |

Exclues : applications protégées, au premier plan, actives (≥ 1 % du processeur total), sous 100 Mo, « jamais
proposer », déjà en veille. Objectif : seuil − 10 points. Les veilles sont retenues par score jusqu'à couvrir
le besoin (rendement estimé à 60 %) ; si elles ne suffisent pas, les plus grosses applications **fenêtrées**
deviennent des propositions de fermeture. Un processus sans fenêtre (serveur, encodeur) n'est jamais proposé
à la fermeture : il ne pourrait être arrêté que de force.

### Autorisations et surveillance

Par application : `ask` (défaut), `always` (veille automatique), `never`. Surveillance **désactivée par
défaut**, un passage par minute tant que l'application de bureau est ouverte, seuil 85 % (réglable de 50 à 95).
Au-dessus : veille des applications `always`, notification unique pour le reste du plan. Une application en
veille douce revenue au premier plan retrouve ses performances au passage suivant.

## Conséquences et limites

- `NtSuspendProcess` n'est pas documentée ; aucune alternative documentée n'existe par processus.
- Une application lancée en administrateur refuse l'accès : l'action échoue avec ce motif.
- Le gain d'une veille est temporaire si l'application est réutilisée ; l'estimation est indicative, le
  résultat affiché est mesuré.
- Une application gelée coupe ses connexions réseau à l'expiration de leurs délais.
- Regroupement par nom d'exécutable : `java.exe` regroupe tous les programmes Java.
