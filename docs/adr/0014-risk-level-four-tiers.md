# ADR 0014 — `RiskLevel` étendu à quatre niveaux

## Statut

Accepté (Phase 1, docs/11-roadmap-v3.md).

## Contexte

La mission V3 (voir docs/10-audit-v3.md §12) décrit une classification des résultats à quatre niveaux —
Safe / Review Recommended / Advanced / High Risk — alors que le domaine (`wg-domain::value_objects::RiskLevel`,
livré en v1.0) n'en compte que trois : `Safe`, `Caution`, `Manual`.

Deux options ont été présentées à l'utilisateur (docs/10-audit-v3.md §12) : un simple mapping d'affichage
côté frontend (3 niveaux domaine → 4 libellés UI), ou une extension réelle du type domaine. L'utilisateur a
validé la seconde option le 2026-08-21.

Vérification préalable (avant d'implémenter) : `RiskLevel` n'est persisté nulle part sur disque aujourd'hui.
`CleanupHistoryItem` (`crates/wg-domain/src/ports/history_repository_port.rs`) ne porte pas de champ `risk`,
et `wg-infra-checkpoint` ne sérialise aucune `RiskLevel`. Les seuls points de sortie sont transitoires (IPC
Tauri, sortie CLI `wg scan`/`wg clean`, exports de rapport JSON/CSV/HTML jamais relus par l'application) —
**aucune compatibilité ascendante de données persistées n'est requise** pour ce changement.

## Décision

`RiskLevel` gagne deux variantes réelles, dans cet ordre (l'ordre de déclaration porte l'`Ord` dérivé, utilisé
par `most_restrictive`) :

```rust
pub enum RiskLevel {
    Safe,
    ReviewRecommended,  // anciennement `Caution`
    Advanced,           // nouveau
    HighRisk,           // anciennement `Manual`
}
```

- **`Caution` → `ReviewRecommended`**, **`Manual` → `HighRisk`** : renommage pur, sémantique et comportement
  de sélection inchangés (jamais pré-sélectionné, revue individuelle obligatoire dans
  `ExecuteCleanupUseCase::process_one`, dont la condition `candidate.risk != RiskLevel::Safe` reste valide
  telle quelle pour les 3 niveaux non-`Safe`).
- **`Advanced` est nouveau**, réservé aux origines dont la preuve est moins éprouvée qu'une règle
  d'écosystème Tier 1 déclarative et validée : détection Tier 2 (plugin WASM, `CandidateOrigin::PluginRule`)
  et, à partir de la Phase 7, Custom Cleanup. **Jamais assigné par une règle d'écosystème Tier 1 bundlée** —
  le schéma JSON (`rules/schema/ecosystem-rule.schema.json`) n'autorise que `safe`/`review-recommended`/
  `high-risk` pour `targets[].risk`, `advanced` n'y est délibérément pas listé.
- **Représentation sérialisée** : `#[serde(rename_all = "kebab-case")]` (`safe`, `review-recommended`,
  `advanced`, `high-risk`), remplaçant `lowercase` — choisi pour rester cohérent avec la convention déjà
  utilisée par `CleanupCategory` dans le même fichier (`build-cache`, `virtual-env`, `sql-dump`, ...).

### Reclassement de l'origine `DuplicateContent`

La détection de doublons par hash (Phase 11 V2, ADR 0010) reste classée `HighRisk` (anciennement `Manual`),
**pas** `Advanced` : c'est une détection heuristique de preuve forte (hash de contenu identique) sans lien
avec une règle personnalisée ou un plugin — sa sémantique correspond à "jamais en sélection groupée
automatique", pas à "règle moins éprouvée qu'un Tier 1".

### Reclassement de l'origine `PluginRule`

Le plugin de démonstration (`examples/wg-plugin-demo-monorepo`) et le test d'intégration associé
(`tests/integration/plugin_tier2_detection.rs`) étaient classés `Manual`en v1/v2 avec le commentaire "une
détection Tier 2 reste moins éprouvée qu'une règle Tier 1 dédiée et validée" — c'est très exactement la
définition retenue pour `Advanced`. Reclassé en `Advanced`.

## Conséquences

- Tous les call-sites Rust qui construisaient ou comparaient `RiskLevel::Caution`/`RiskLevel::Manual` ont été
  mis à jour mécaniquement (détecteurs heuristiques, `wg-testkit`, `wg-infra-fs`, `wg-application`,
  `wg-infra-report` + ses golden files, `wg-cli`, `wg-plugin-wasm`, `tests/integration/*.rs`,
  `examples/wg-plugin-demo-monorepo`).
- `wg-cli clean` : les drapeaux `--include-caution`/`--include-manual` sont renommés
  `--include-review-recommended`/`--include-advanced`/`--include-high-risk` — changement de surface CLI
  assumé (aucun script CI connu de ce dépôt n'en dépend, mode agent CLI encore récent, Phase 12 V2).
- Les 11 fichiers `rules/ecosystems/*.yaml` et le schéma JSON associé utilisent désormais
  `review-recommended`/`high-risk` au lieu de `caution`/`manual`.
- Frontend : `lib/types.ts` (`RiskLevel`), `lib/labels.ts` (nouvelle fonction `riskLabel`, mutualisée entre
  `RiskBadge` et `FiltersBar`), `components/ui/risk-badge.tsx` (4 tons, `Advanced` réutilise le token de
  couleur `primary` déjà défini dans `styles/globals.css` — aucun nouveau token introduit). Les libellés de
  risque restent en anglais non traduit, décision déjà actée en v1.0 (`docs/audit-v1.0.md` §5) — seule la
  phrase `results.individualReviewDescription` (FR/EN/ES) mentionnait littéralement "Caution/Manual" et a été
  corrigée dans les 3 dictionnaires.
- Aucune migration de données requise (voir §Contexte) — pas d'alias serde, pas de script de migration
  d'historique.
