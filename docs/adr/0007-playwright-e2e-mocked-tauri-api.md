# ADR 0007 — Tests E2E Playwright contre un frontend seul, backend Tauri mocké

## Statut

Accepté (Phase 5).

## Contexte

docs/07-tests-acceptation.md §5 laisse volontairement ouvert le choix d'outillage E2E, à trancher en
Phase 5 : "Playwright piloté via le support WebDriver de Tauri (ou fallback : tests fonctionnels sur le
frontend seul avec un backend Tauri mocké via `@tauri-apps/api` en mode test, si l'intégration WebDriver
s'avère instable multiplateforme — décision à trancher en Phase 5, documentée en ADR)."

Le pilotage WebDriver réel (`tauri-driver`) nécessite un binaire natif supplémentaire et un driver
spécifique par OS (`msedgedriver` Windows, `WebKitWebDriver` Linux, non disponible/maintenu de façon
homogène sur les trois plateformes cibles), en plus du binaire `desktop` compilé. C'est une dépendance
d'outillage plus lourde et plus fragile en CI multiplateforme que le fallback.

## Décision

Utiliser Playwright contre le frontend seul, servi par `vite preview`/`vite dev`, avec les appels
`@tauri-apps/api/core::invoke` et `@tauri-apps/api/event::listen` interceptés (mock) pour simuler les
réponses/événements du backend Rust. Les parcours critiques (docs/07 §5 : lancer un scan → voir la
progression → voir des candidats classés → filtrer → simuler une suppression en dry-run) sont ainsi testés
de bout en bout côté React (routage, état, rendu, interactions), sans dépendre d'un environnement
WebDriver natif par OS.

## Conséquences

- Les tests E2E ne couvrent pas la couche `src-tauri` (commandes Rust, composition root) — celle-ci est
  déjà couverte par les tests d'intégration Rust (`tests/integration/`) qui exercent les mêmes Use Cases
  contre de vrais adaptateurs.
- Portable sur les trois OS cibles sans binaire supplémentaire à installer/maintenir.
- Si l'intégration WebDriver de Tauri devient plus mature/stable, cette décision est réévaluable sans
  impact sur le code applicatif : seul le harnais de test change.
