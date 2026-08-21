# ADR 0015 — System Plus : périmètre Windows uniquement, preuve croisée obligatoire

## Statut

Accepté (Phase 6, docs/11-roadmap-v3.md).

## Contexte

La mission V3 §2.B/§9 introduit un mode "System Plus" détectant les résidus d'applications, avec une
exigence centrale : "le moteur doit rechercher des preuves avant toute classification" — jamais une
suppression basée sur le seul nom d'un dossier. La mission demande aussi explicitement de "commencer avec
un périmètre volontairement limité" plutôt que de tenter une couverture large immédiatement.

## Décision

- **Windows uniquement pour cette première catégorie de preuve.** Linux/macOS renvoient une liste vide
  (`wg-infra-system-residues::platform::fallback`) plutôt qu'une détection non vérifiée — l'absence de
  source fiable d'applications installées sur ces OS dans ce périmètre ferait de "aucune correspondance"
  une fausse preuve d'absence, contraire à la mission.
- **Une seule catégorie de preuve** : dossiers de premier niveau sous `%LOCALAPPDATA%`/`%APPDATA%` dont le
  nom ne correspond à aucune application recensée dans les ruches registre `Uninstall` standard (HKLM,
  HKLM\WOW6432Node, HKCU). Comparaison par nom (`DisplayName`) ou par nom du dossier d'installation
  (`InstallLocation`), insensible à la casse et aux espaces de bord uniquement — jamais une correspondance
  floue plus large, qui masquerait de vrais résidus derrière un faux positif de correspondance.
- **Séparation I/O/logique stricte** (même principe que `rules_engine`) : `SystemResidueDetectorPort`
  expose deux méthodes d'énumération brute (`list_candidate_folders`, `list_installed_applications`),
  jamais de classification côté port. La mise en correspondance est une fonction pure du domaine
  (`services::system_residues::cross_reference`), testable sans aucun accès disque/registre.
- **Classification toujours `ReviewRecommended`, jamais `Safe`.** Une absence de correspondance dans les
  ruches `Uninstall` n'est jamais une preuve suffisante d'absence de valeur pour l'utilisateur (mission
  V3 §2.B : "jamais prétendre offrir un nettoyage sans risque").
- **`winreg`** (nouvelle dépendance, `wg-infra-system-residues` uniquement, `cfg(windows)`) plutôt qu'un
  appel direct des API Win32 brutes via `windows-sys` (déjà utilisé dans `wg-infra-fs`, mais seulement pour
  des appels ponctuels — `GetDriveTypeW`, `DeviceIoControl` — pas pour l'énumération de sous-clés/valeurs de
  longueur variable, qui exigerait une gestion manuelle non triviale de `ERROR_MORE_DATA` et du
  redimensionnement de tampon). Lecture seule, jamais d'écriture registre.
- **Réutilisation intégrale de `CleanupCandidate`** : un résidu est un `CandidateOrigin::SystemResidue`
  comme n'importe quel autre candidat, jamais un modèle parallèle — hérite gratuitement de la sélection, de
  l'historique, des rapports, et du pipeline de suppression (`ExecuteCleanupUseCase`,
  `CleanupConfirmationDialog`) déjà éprouvés.

## Conséquences

- Nouvelle crate `wg-infra-system-residues`, nouveau port domaine, nouveau service pur, nouveau Use Case
  `ScanSystemResiduesUseCase`, nouvelle commande Tauri `scan_system_residues`, nouvel écran `SystemPlusPage`
  (route `/system-plus`).
- **Code Windows non vérifié par compilation dans l'environnement où il a été écrit** (pas d'accès à un
  toolchain `x86_64-pc-windows-msvc` ni à un registre réel) — `cargo check`/`cargo test -p
  wg-infra-system-residues` sur poste Windows reste requis avant toute release.
- Linux/macOS restent un second temps explicitement prévu par la roadmap (XDG, gestionnaires de paquets),
  pas un oubli — voir docs/11-roadmap-v3.md Phase 6.
