# Politique de sécurité

Workspace Guardian manipule des opérations de suppression de fichiers sur le poste de l'utilisateur : toute
faille touchant la sélection des cibles, la validation, ou le moteur de règles a un impact direct et
potentiellement destructeur (voir [docs/01-risques-cas-limites.md §8](docs/01-risques-cas-limites.md)).

## Signaler une vulnérabilité

**Ne pas ouvrir d'issue publique pour une vulnérabilité de sécurité.**

Envoyer un rapport détaillé (scénario de reproduction, impact estimé, version concernée) à l'adresse de
divulgation responsable du projet. Un accusé de réception est visé sous 72 heures, et un correctif ou un
plan de mitigation communiqué sous 30 jours pour les vulnérabilités de sévérité haute/critique.

## Périmètre couvert

- Contournement du `HARD_DENYLIST` (`.git`, `.hg`, `.svn`, `.jj`, `.ssh`, `.gnupg`) par une règle bundled ou
  utilisateur.
- Suppression sans passage par l'écran de validation explicite.
- Suppression en mode dry-run affectant réellement le disque.
- Élévation de privilèges implicite (le logiciel ne doit jamais contourner un refus de permission).
- Vulnérabilités dans les dépendances directes (suivies via `cargo-deny`/`deny.toml`).

## Hors périmètre

- Bugs fonctionnels sans impact sécurité (à signaler via une issue GitHub classique).
