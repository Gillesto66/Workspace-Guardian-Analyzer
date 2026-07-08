# 00 — Analyse du besoin

## 1. Vision

**Workspace Guardian** est un logiciel desktop multiplateforme (Windows, Linux, macOS) qui analyse les
espaces de travail des développeurs (répertoires de projets, monorepos, dossiers `~/dev`, `~/code`, etc.)
pour identifier de manière **contextuelle** — et non aveugle — les fichiers et dossiers qui peuvent être
supprimés en toute sécurité pour libérer de l'espace disque : caches de build, dépendances régénérables,
environnements virtuels, fichiers temporaires, gros binaires oubliés, logs, dumps, archives, etc.

La différence fondamentale avec un "disk cleaner" générique : Workspace Guardian **comprend ce qu'est un
projet** avant de proposer quoi que ce soit. Un `node_modules` n'est proposé au nettoyage que parce qu'un
`package.json` l'accompagne à la racine du projet — jamais par simple pattern de nom de dossier isolé.

## 2. Utilisateurs cibles

| Profil | Besoin principal | Sensibilité |
|---|---|---|
| Développeur freelance / solo | Libérer de l'espace sur un laptop, plusieurs dizaines de projets actifs/inactifs | Ne veut rien casser, peu de temps à consacrer au ménage |
| Ingénieur dans une grosse organisation | Nettoyer un poste avec des monorepos > 500 Go, CI locale, multiples toolchains | Exigences de sécurité, permissions restreintes, disques réseau |
| Mainteneur / contributeur open source | Nettoyer de nombreux clones de repos tiers (langages hétérogènes) | Doit reconnaître des écosystèmes très variés |
| Équipe DevOps / plateforme interne | Auditer l'espace disque de postes de développement à grande échelle, scripting/CI | Besoin d'un mode CLI/headless, export exploitable |

## 3. Proposition de valeur

1. **Détection contextuelle, pas heuristique de nom seul.** Un dossier `dist` n'est un candidat que si un
   fichier déclencheur reconnu (`package.json`, `pubspec.yaml`, etc.) le rattache à un écosystème connu et
   à une règle explicite qui le désigne comme artefact régénérable.
2. **Zéro suppression automatique.** Le logiciel ne fait jamais que *recommander* ; l'utilisateur valide
   explicitement, dossier par dossier ou par lot, avant toute suppression, elle-même passant par la
   corbeille système quand c'est possible.
3. **Performance extrême.** Conçu pour des workspaces de plusieurs To et plusieurs millions de fichiers,
   avec une empreinte mémoire bornée (pas de chargement intégral de l'arbre en mémoire), un scan
   parallèle, annulable instantanément, et repris possible.
4. **Extensibilité par design.** Ajouter un nouvel écosystème (un nouveau langage, un nouveau
   build-system) ne doit jamais nécessiter de modifier le cœur de l'application — uniquement déclarer une
   nouvelle règle (fichier de configuration déclaratif), voire un plugin pour des cas avancés.
5. **Transparence et auditabilité.** Historique des nettoyages, exports JSON/CSV, rapport HTML,
   journalisation complète, mode simulation (dry-run) permettant de vérifier l'effet avant d'agir.

## 4. Périmètre fonctionnel (résumé)

- Scan d'un ou plusieurs répertoires racines, avec exclusions permanentes configurables.
- Détection d'écosystèmes via fichiers déclencheurs (trigger files) → recommandations de cibles associées.
- Détection heuristique indépendante des écosystèmes (archives, vidéos, logs, bases SQLite, dumps SQL,
  ISO, gros binaires), seuils configurables.
- Pipeline : Scan → Analyse → Agrégation → Classification → Rapport → Validation utilisateur → Suppression.
- Estimation de l'espace récupérable, statistiques, comparaison avant/après.
- Recherche, filtres, tri, favoris, exclusions permanentes.
- Mode simulation (dry-run) qui exécute tout le pipeline sans jamais toucher au disque.
- Export JSON, CSV, rapport HTML.
- Historique persistant des nettoyages effectués (ou simulés).
- Suppression sécurisée : confirmation explicite, corbeille système si disponible, journalisation complète.

## 5. Hors périmètre (v1)

- Suppression définitive contournant la corbeille (pourra être une option avancée explicite en v2, jamais
  par défaut).
- Synchronisation multi-postes / cloud.
- Détection de doublons de fichiers par contenu (dé-duplication) — candidat naturel pour une v2, mentionné
  dans la roadmap comme extension future mais pas requis dans le besoin initial.
- Analyse de dépendances de sécurité (CVE) des `node_modules`/`vendor` — hors sujet, Workspace Guardian
  s'occupe d'espace disque, pas d'audit de sécurité des dépendances.

## 6. Contraintes non-fonctionnelles clés

| Contrainte | Exigence |
|---|---|
| Échelle | Workspaces > 2 To, plusieurs millions de fichiers |
| Mémoire | Empreinte mémoire bornée, indépendante du nombre total de fichiers (bornée par la profondeur/largeur de l'arbre en cours d'exploration, pas par sa taille totale) |
| Réactivité | Annulation d'un scan quasi instantanée (cible : < 200 ms perçus) |
| Robustesse | Aucun crash sur permissions refusées, liens symboliques cycliques, systèmes de fichiers réseau, fichiers verrouillés |
| Sécurité | Aucune suppression sans confirmation explicite ; réversibilité via corbeille système quand disponible |
| Portabilité | Windows 10+/11, principales distributions Linux (glibc), macOS 12+ (Intel & Apple Silicon) |
| Extensibilité | Nouvel écosystème = nouveau fichier de règles déclaratif, sans recompilation ni modification du cœur |

## 7. Définition du succès (v1.0)

- Le logiciel scanne un workspace réel de plusieurs centaines de Go en quelques secondes à quelques
  dizaines de secondes selon le nombre de fichiers, avec un mémoire résidente stable.
- Les recommandations sur un panel de projets représentatifs (Node, Rust, Python, PHP, Dart/Flutter, Go,
  Java/Gradle-Maven, C/C++ CMake) sont correctes à 100 % sur les jeux de test (aucun faux positif
  dangereux, aucun faux négatif sur les cas canoniques).
- Aucune suppression n'a jamais lieu sans un écran de validation explicite affichant la liste précise des
  chemins et la taille totale concernée.
- Un contributeur externe peut ajouter le support d'un nouvel écosystème en suivant un guide, sans toucher
  au code Rust du cœur, en moins d'une heure.
