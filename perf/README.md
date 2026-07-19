# Baselines de performance

Ce dossier contient l'historique de référence des benchmarks non-régressifs (docs/07-tests-acceptation.md
§4.3, ADR 0006). Un fichier JSON par OS de CI :

- `baselines/windows-latest.json`
- `baselines/ubuntu-latest.json`
- `baselines/macos-latest.json`

## Format (historique append-only depuis la Phase 7)

Chaque fichier est un **tableau**, un élément par exécution acceptée, dans l'ordre chronologique. Une
exécution n'écrase jamais les précédentes : elle ajoute un nouveau point.

```json
[
  {
    "preset": "large",
    "entries_scanned": 988591,
    "duration_ms": 3194.6783,
    "entries_per_second": 309449.3113751078,
    "peak_memory_bytes": 833961984,
    "recorded_at": "2026-01-12T10:00:00Z"
  }
]
```

`peak_memory_bytes` mesure le processus entier (voir la note de portée dans `xtask/src/bench_scan.rs`) —
il inclut l'arbre synthétique matérialisé par `InMemoryFileSystem`, proportionnel au preset par
construction, pas isolément le moteur de scan/agrégation. **Un seuil de régression appliqué à cette valeur
ne peut donc porter que sur un preset comparé à lui-même** ("`large` n'a pas régressé par rapport à son
propre dernier `large`"), jamais sur la revendication du doc 06 Phase 7 ("mémoire résidente bornée
indépendamment du nombre total de fichiers") — cette dernière se vérifie via `--dhat` (ci-dessous), qui
mesure l'empreinte réellement allouée par le moteur plutôt que celle, très différente, du double de test
qui simule le disque.

## Historique rétroactif (Phases 1-6)

Le dépôt Git de ce projet n'a été initialisé qu'à l'entrée en Phase 7 : aucun commit, et donc aucune
exécution de `bench-scan` capturée en continu, n'existe pour les Phases 1 à 6, malgré leur implémentation
complète. Le seul point de données réel antérieur à cette page est celui déjà présent dans
`perf/baselines/windows-latest.json` avant cette migration (preset `large`, ~3.2 s pour 988 591 entrées),
conservé tel quel comme premier élément de l'historique plutôt que jeté. Le jalon de doc 06 Phase 7
("l'historique de `perf/baselines/*.json` couvre à ce stade au moins 6 exécutions significatives, une par
phase depuis la Phase 1") **ne peut donc pas être honnêtement satisfait rétroactivement** : reconstruire
ces points de données a posteriori reviendrait à fabriquer des mesures qui n'ont jamais eu lieu. Ce que
contient ce dossier est un historique réel démarrant à la Phase 7, pas une reconstitution des 6 phases
précédentes — voir aussi `docs/06-roadmap.md` (note en regard du jalon concerné) et le résumé de release
v1.0 pour la même mise en garde.

**Bruit de mesure sur poste de développement** : tous les points enregistrés avant le tout premier run
réel de `bench.yml` sur les runners GitHub Actions (`windows-latest`/`ubuntu-latest`/`macos-latest`
officiels) ont été mesurés sur une machine de développement partagée, pas sur un runner CI dédié. Un même
preset `large` mesuré plusieurs fois de suite sur cette machine a montré une variance de plusieurs
centaines de pour cent (charge concurrente, cache disque, autres processus) — bien au-delà du seuil de
régression de 10 %. Ce n'est pas une régression du moteur : `--update-baseline` a été utilisé
consciemment pour ces points de départ, précisément parce qu'une comparaison stricte contre un point unique
et bruité aurait été trompeuse. Le premier run réel de `bench.yml` après le premier push établira la
véritable référence pour chaque OS ; un écart important entre les points "poste de développement" ci-dessus
et ce premier run CI est attendu et ne doit pas être interprété comme une régression de code.

## Régénérer un baseline

```sh
cargo run -p xtask -- bench-scan --preset large
# ou plusieurs presets en un seul appel :
cargo run -p xtask -- bench-scan --preset small,medium,large
```

Si aucun point n'existe pour ce preset sur l'OS courant, ce résultat devient son premier point d'historique.
S'il en existe déjà, le nouveau résultat est comparé au **dernier** point du même preset : une régression de
durée > 10 % fait échouer la commande (sans être enregistrée).

## Mettre à jour un baseline volontairement

Après une optimisation ou un changement d'architecture assumé qui modifie légitimement la performance :

```sh
cargo run -p xtask -- bench-scan --preset <nom> --update-baseline
```

Cette commande **ajoute** un nouveau point même en cas de régression apparente — elle n'écrase et ne
supprime jamais un point existant. Toute mise à jour doit passer par une PR dédiée et documentée expliquant
pourquoi la performance a changé — jamais un commit silencieux mélangé à une autre fonctionnalité
(docs/07 §4.3).

## Profilage mémoire portable (`--dhat`, Phase 7)

`peak_memory_bytes` (ci-dessus) dépend de l'OS et mesure le processus entier. Pour une mesure portable de
l'empreinte réellement **allouée** par le moteur (indépendante du double de test simulant le disque), un
binaire dédié compilé avec le profilage mémoire activé :

```sh
cargo run -p xtask --features dhat-heap -- bench-scan --preset large --dhat
```

Produit `dhat-heap.json` dans le répertoire courant, à inspecter via
[dh_view.html](https://nnethercote.github.io/dh_view/dh_view.html). Le choix de l'allocateur global se fait
à la compilation (feature Cargo), jamais au runtime — c'est pourquoi `--dhat` exige ce build spécifique et
refuse explicitement de démarrer sans lui plutôt que de mesurer silencieusement rien.

## Détection de doublons par contenu (`--dedup-min-size-mb`, Phase 11)

`duplicate_detection` (docs/adr/0010) est désactivée par défaut : un run `bench-scan` normal ne la mesure
jamais. `--dedup-min-size-mb <N>` l'active pour ce run avec un seuil de taille de `N` Mio, pour comparer
explicitement son coût CPU à la baseline — comme `--dhat`, un run avec ce flag n'alimente jamais
`perf/baselines/*.json` (ce n'est pas une caractéristique du moteur que la baseline de régression doit
surveiller, seulement un coût opt-in mesuré à la demande) :

```sh
cargo run -p xtask --release -- bench-scan --preset medium --dedup-min-size-mb 50
```

**Comparaison mesurée (poste de développement partagé, même mise en garde que ci-dessus — voir "Bruit de
mesure")**, preset `medium` (98 980 entrées, fichiers de 0 à 5 Mio) :

| Configuration | Durée | Débit | Écart vs baseline |
|---|---|---|---|
| Baseline (déduplication désactivée) | 4363.0 ms | 22 686 entrées/s | — |
| Déduplication activée, seuil 50 Mio (défaut production) | 4424.6 ms | 22 371 entrées/s | +1.4 % |
| Déduplication activée, seuil 1 Mio (agressif, ~80 % des fichiers éligibles) | 4555.1 ms | 21 729 entrées/s | +4.4 % |

Au seuil par défaut (50 Mio), quasiment aucun fichier de ce preset synthétique n'est assez gros pour être
hashé — l'écart mesuré est dans le bruit. Même au seuil agressif de 1 Mio (nettement en dessous du défaut,
choisi ici spécifiquement pour stresser le mécanisme), le surcoût reste faible : la résolution de doublons
elle-même (table de hashs, regroupement en fin de parcours) est bon marché, le vrai coût du jalon Phase 11
("lire chaque fichier éligible dans son intégralité") est un coût d'E/S réel de `RealFileSystem` que ce
benchmark en mémoire ne peut pas honnêtement mesurer — voir la note ci-dessous.

**Ce que ce chiffre ne mesure pas.** `InMemoryFileSystem` (utilisé par ce benchmark, comme tous les presets
`bench-scan`) simule un fichier sans contenu explicite par un hash dérivé de sa seule taille
(`format!("implicit-zero-content:{{size}}")`), jamais par l'allocation et le hachage réel d'un tampon de la
taille du fichier — un premier essai avec cette dernière approche, mesuré durant le développement de la
Phase 11, a donné **425.5 secondes** au lieu de ~4.5 secondes au seuil de 1 Mio (allouer et hasher des
dizaines de milliers de tampons de plusieurs Mio chacun a un coût réel, même en mémoire). Corrigé avant ce
tableau : la version actuelle isole la mesure sur le coût de bookkeeping (table de hashs, résolution de fin
de parcours), jamais sur un coût d'allocation artificiel qu'un vrai disque ne paierait pas de cette façon.
Le coût d'E/S réel (lire chaque fichier candidat dans son intégralité depuis un disque réel, via
`RealFileSystem`) reste, lui, non mesuré par ce banc synthétique — cohérent avec la portée déjà documentée
de `peak_memory_bytes` ci-dessus : ce banc mesure le moteur et son overhead, pas la vitesse d'un disque réel.

## Simuler une charge de système de fichiers réseau (Phase 7)

`InMemoryFileSystem` accepte une latence artificielle par entrée visitée (équivalent readdir/stat) :

```sh
cargo run -p xtask -- bench-scan --preset small --network-latency-micros 500
```

Utile pour valider la concurrence et la réactivité du moteur indépendamment de la vitesse d'un disque réel
(docs/07-tests-acceptation.md §4.2) — pertinent à échelle `small`/`medium` uniquement. À `large`/`xlarge`,
même quelques dizaines de microsecondes par entrée représenteraient des minutes, voire des heures,
d'exécution : ce flag n'est pas un estimateur de débit réseau réaliste à ces échelles, seulement un outil de
validation de la robustesse de la concurrence à petite échelle. Aucun partage SMB/NFS réel n'est nécessaire
ni créé par ce mécanisme.
