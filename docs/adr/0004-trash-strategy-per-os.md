# ADR 0004 — Stratégie de corbeille système par OS

## Statut

Accepté (Phase 0, implémentation en Phase 6).

## Contexte

Aucune suppression ne doit être irréversible par défaut (docs/00 §"Sécurité", docs/01 §8). Chaque OS expose
une API de corbeille différente : Recycle Bin (Shell API Windows), `.Trash` (macOS), spécification XDG
Trash (Linux/GNOME/KDE). Réimplémenter ces trois intégrations à la main serait une source de bugs et de
dette de maintenance disproportionnée par rapport à la valeur ajoutée.

## Décision

Définir un port `TrashPort` dans `wg-domain` (docs/04 §7), implémenté en Phase 6 par `wg-infra-trash` via la
crate `trash`, qui encapsule déjà les trois API natives. `TrashPort::is_available_for` permet de détecter en
amont l'indisponibilité d'une corbeille pour un chemin donné (ex. certains volumes réseau, FAT sur clé USB)
et de basculer vers une confirmation textuelle explicite de suppression définitive plutôt qu'une corbeille
supposée à tort disponible.

## Conséquences

- Le cœur (`wg-domain`/`wg-application`) ne connaît jamais l'API native sous-jacente, seulement le contrat
  `TrashPort` — remplaçable demain (ex. intégration entreprise différente) sans toucher au domaine.
- `InMemoryFileSystem` (`wg-testkit`) implémente aussi `TrashPort` en simulant le déplacement, permettant de
  tester le pipeline de suppression sans jamais toucher un vrai système de fichiers ni une vraie corbeille.
- La validation QA manuelle par OS (restauration effective depuis la corbeille système) reste une procédure
  documentée non automatisable en CI standard (docs/06 Phase 6).
