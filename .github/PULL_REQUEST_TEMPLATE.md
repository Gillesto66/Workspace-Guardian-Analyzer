## Résumé

<!-- Que fait cette PR et pourquoi (pas seulement le "quoi", le "pourquoi") ? -->

## Phase / doc de référence

<!-- Quelle phase de docs/06-roadmap.md, ou quel document de conception, motive ce changement ? -->

## Vérifications effectuées

- [ ] `cargo fmt --check`
- [ ] `cargo clippy --workspace --all-targets -- -D warnings`
- [ ] `cargo test --workspace`
- [ ] `cargo run -p xtask -- check-fs-boundary`
- [ ] Jalon(s) mesurable(s) concerné(s) de la roadmap vérifié(s) manuellement (préciser lequel)

## Impact architectural

- [ ] Aucune couche (`domain`/`application`/`infrastructure`) n'a été mélangée avec une autre.
- [ ] Aucune API/interface publique existante n'a été cassée sans plan de migration documenté.
