# Identité visuelle — Workspace Guardian

## Brief

- **Pour qui** : développeurs et utilisateurs avancés sous Windows (puis Linux/macOS), sur poste de travail.
- **Promesse** : savoir précisément ce qui encombre son poste et ses workspaces, et le corriger sans
  jamais risquer son code ni son système.
- **Preuves** : détection par fichiers déclencheurs, chaque action prévisualisée, journalisée, réversible.
- **Émotion visée** : rapide, fiable, calme.
- **Univers** : arborescences de fichiers, nœuds, protection, diagnostic.
- **Anti-références** : « nettoyeurs » agressifs (balais, éclairs, compteurs rouges), cadenas, bouclier
  générique sans idée.

## Direction

Design System existant conservé (décision utilisateur, 2026-11-27) : tokens `globals.css`, Geist /
JetBrains Mono, composants shadcn/ui. Les écrans « Mon PC » n'introduisent aucune valeur en dur ; un seul
composant ajouté (`Switch`). Animations : entrée en cascade (600 ms), jauges qui se remplissent, anneau de
score — toutes neutralisées par `prefers-reduced-motion`.

## Logo

Symbole : **un bouclier dans lequel est découpée une arborescence de workspace** (racine, tronc, deux
branches) ; le dernier nœud est un anneau autour d'un **point vert** — l'espace récupéré, le poste en forme.
L'arborescence est un négatif (`fill-rule: evenodd`) : elle reste lisible en blanc, en noir et sur la
couleur de marque. Logotype « Workspace Guardian » en Space Grotesk 700 (licence OFL), vectorisé.

Trois pistes ont été étudiées (`assets/brand/pistes/planche-pistes.png`) : logotype « WG. », monogramme
« WG » en tuile, symbole + nom. Retenue : symbole + nom, la seule qui exprime le métier (arborescence
protégée) et reste reconnaissable à 16 px.

| Rôle | Couleur |
|---|---|
| Principale | `#005AC2` (contraste 6,5:1 sur blanc) |
| Accent | `#00A572` / `#4EDEA3` sur sombre |
| Neutre foncé | `#0B1326` |

Fichiers : `assets/brand/` (`logo.svg`, `logo-clair.svg`, `symbole.svg`, `favicon.svg`) et le kit complet
`assets/brand/kit/` (PNG 600/2000, versions blanche et noire, favicons, icônes d'application, visuels
réseaux sociaux, `planche-controle.png`). Icônes de l'application Tauri régénérées depuis le symbole.

L'enregistrement de la marque se vérifie auprès de l'office compétent (OAPI, INPI, OMPI) ; aucune
recherche d'antériorité n'a été faite.
