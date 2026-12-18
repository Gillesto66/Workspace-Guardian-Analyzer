# 12 — Boîte à outils PC « Mon PC » (V4)

Décision d'architecture : [ADR 0017](adr/0017-toolkit-pc.md). Mode d'emploi : [tutoriel](guides/tutoriel-mon-pc.md),
[référence CLI](guides/cli.md).

## 1. Objectif

Offrir les capacités d'entretien d'un outil comme Wintoys, mais :

- **nommées par l'intention** (« Libérer de l'espace ») et non par la technique (« Registre », « Services ») ;
- **épurées** : une action principale par écran, le détail technique derrière « Voir les détails » ;
- **sûres** : prévisualisation, une seule confirmation, journalisation, restauration ;
- **scriptables** : chaque pack existe aussi en ligne de commande (`wg`).

## 2. Correspondance Wintoys → packs WGA

| Wintoys | Pack WGA | Contenu |
|---|---|---|
| Home (tuiles système) | Vérifier l'état de mon PC | Score /100, 8 contrôles, présentation animée, export HTML |
| Optimizations (nettoyage), Store cache | Libérer de l'espace | Temp, miniatures, plantages, corbeille, navigateurs, Windows Update, optimisation de distribution, rapports d'erreurs, caches de développement ; DISM component cleanup, hibernation |
| — (absent de Wintoys) | Libérer de la RAM | Veille, gel, fermeture par application, plan intelligent avec autorisations ([ADR 0020](adr/0020-liberation-de-ram.md)) |
| Gaming, Visual, Performance, Startup | Accélérer mon PC | Mode Jeu, Game DVR, délais menus/démarrage, effets visuels, transparence, arrière-plan, planification GPU, plans d'alimentation, optimisation des disques |
| Privacy, Ads, AI | Protéger ma vie privée | ID publicitaire, expériences personnalisées, suggestions, écran de verrouillage, notifications d'astuces, recherche Bing, frappe, voix, télémétrie, historique d'activité, Recall, Copilot, widgets |
| Network troubleshoot, Health | Réparer Windows | Point de restauration, SFC, DISM RestoreHealth, Defender, pare-feu, DNS, réseau, Store |
| Tweaks, Start menu | Personnaliser Windows | Extensions, fichiers cachés, Fin de tâche, menu contextuel complet, barre à gauche, Ce PC, Explorateur compact, mode sombre, chemins longs, mode développeur, redémarrage de l'Explorateur |
| Uninstaller, Services, Startup | Gérer mes applications | Applications bureau + Store, programmes au démarrage, services optionnels |

Ajouts propres à WGA : **caches de développement retéléchargeables** (npm, Yarn, pnpm, Gradle, Maven,
NuGet, pip, Cargo, Go, Playwright), **peser un répertoire**, **chemins longs** et **mode développeur**,
**journal partagé** CLI/desktop avec restauration exacte.

## 3. Santé : règles de notation

Score = 100 − pénalités (avertissement −8, critique −20). Un contrôle non mesurable vaut « Inconnu » et ne
pénalise jamais.

| Contrôle | Avertissement | Critique | Pack correcteur |
|---|---|---|---|
| Espace libre disque système | < 20 % | < 10 % | Libérer de l'espace |
| Mémoire utilisée | ≥ 80 % | ≥ 90 % | Libérer de la RAM |
| Temps depuis redémarrage | ≥ 7 jours | — | — |
| Programmes au démarrage actifs | ≥ 10 | ≥ 20 | Accélérer |
| Espace récupérable | ≥ 2 Go | ≥ 10 Go | Libérer de l'espace |
| Antivirus actif | — | désactivé | Réparer |
| Pare-feu actif (tous profils) | désactivé | — | Réparer |
| Redémarrage en attente | oui | — | — |

Notes : ≥ 90 excellent, ≥ 75 bon, ≥ 55 moyen, sinon mauvais. Les recommandations sont regroupées par pack
(un pack n'est proposé qu'une fois, avec la liste des contrôles qu'il corrige).

## 4. Sécurité

Chaîne obligatoire : **analyse → prévisualisation → confirmation → exécution → journal**.

- Catalogues figés côté moteur ; identifiants inconnus refusés avant toute action.
- Une seule invite UAC par action utilisateur (lot élevé).
- Réglages réversibles à l'identique (`wg tweak restore`, bouton « Annuler la dernière modification »).
- Démarrage : désactivation via `StartupApproved`, rien n'est supprimé.
- Services : liste blanche de 17 services optionnels.
- Désinstallation : toujours le désinstalleur officiel de l'éditeur.
- Espace : racines vérifiées, liens jamais suivis, fichiers verrouillés laissés en place.

## 5. Interface

Route `/toolkit` (« Mon PC ») : bandeau de santé + 7 cartes de pack + dernières actions. Le tableau de
bord (`/`) reçoit le même bandeau au-dessus de la zone d'analyse de workspace (aucune fonctionnalité
existante modifiée). Vues : `/toolkit/health`, `/toolkit/free-space`, `/toolkit/pack/:pack`,
`/toolkit/apps`. Design System existant (tokens, `Button`, `Checkbox`, `Dialog`, nouveau `Switch`
shadcn/Radix). Animations discrètes, neutralisées par `prefers-reduced-motion`.

## 6. Vérification

| Niveau | Contenu |
|---|---|
| Domaine | notation, regroupement des recommandations, restauration, garde-fous de chemins |
| Application | lots refusés si un identifiant est inconnu, journalisation, liste blanche de services |
| Infrastructure (réel, Windows) | registre HKCU aller-retour, PowerShell encodé, corbeille, mesure parallèle, purge (lecture seule, fichiers verrouillés), décodage UTF-16/OEM |
| CLI | `assert_cmd` : packs, alias, `size --json`, refus d'un pack inconnu, `free` sans `--yes` |
| Frontend | parité des dictionnaires FR/EN/ES, e2e Playwright sur fixtures issues de vraies sorties `wg --json` |
