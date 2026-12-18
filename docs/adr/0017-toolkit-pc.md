# ADR 0017 — Boîte à outils PC (packs d'actions) et commande `wg` étendue

- **Statut** : accepté (2026-11-27)
- **Contexte de décision** : sprint V4, demande utilisateur « intégrer les fonctionnalités de Wintoys en
  version épurée, organisées en packs nommés par l'intention, disponibles aussi en invite de commande ».

## Contexte

Workspace Guardian (WGA) analyse les workspaces de développement. Les utilisateurs veulent aussi entretenir
le poste lui-même (santé, espace, démarrage, vie privée, réparation), fonctions qu'offre Wintoys sous la
forme d'une quinzaine de pages techniques (Home, Uninstaller, Services, Startup, Optimizations, Tweaks,
Privacy, Ads, AI, Gaming, Visual, Start menu, Network troubleshoot, Store cache…).

Inventaire de Wintoys 3.0.22 installé sur le poste de test : pages listées dans `Wintoys.dll`, clés de
registre et commandes système (`powercfg`, `DISM`, `wsreset`, `SoftwareDistribution`, `DeliveryOptimization`,
`StartupApproved`, stratégies `DataCollection`, `WindowsAI`, `Dsh`…). Seule la **liste des capacités** a été
reprise ; aucun code, texte ni élément visuel de Wintoys n'est réutilisé.

## Décision

1. **Packs d'intention** plutôt que pages techniques : `check-health`, `free-space`, `speed-up`, `privacy`,
   `repair`, `personalize`, `apps`. Chaque élément reste accessible en détail via « Voir les détails ».
2. **Clean Architecture respectée** :
   - `wg-domain::toolkit` : modèles + services purs (`evaluate_health`, sélection d'espace, classement de
     tailles, dernière modification restaurable) ;
   - `wg-domain::ports::toolkit_ports` : un port par capacité + l'agrégat `ToolkitPorts` ;
   - `wg-application::use_cases::toolkit` : Use Cases et `ToolkitUseCases::new(ports)`, câblage unique ;
   - `wg-infra-toolkit` (nouvelle crate) : adaptateurs natifs, code Windows isolé sous `platform/windows/`,
     refus explicite `Unsupported` ailleurs ;
   - `wg-infra-history::JsonlToolkitJournal` : journal `toolkit-journal.jsonl` partagé CLI/desktop ;
   - `wg-infra-report::health_presentation` : présentation HTML animée autonome.
3. **Catalogues figés** : réglages (31), opérations (15) et cibles d'espace (19) sont définis dans
   l'adaptateur. Toute écriture désigne un identifiant de catalogue, jamais un chemin ou une commande
   fournis par l'appelant.
4. **Élévation UAC à la demande** (décision utilisateur) : l'application reste non administrateur ; les
   écritures `HKLM`, `sc`, `DISM`, `sfc`, vidages système sont regroupées en un script `.cmd` temporaire
   lancé une seule fois via `Start-Process -Verb RunAs` ; refus → `DomainError::ElevationDenied`.
5. **Réversibilité** : avant chaque réglage, l'état exact (valeur ou absence, existence de la clé) est
   capturé et journalisé ; `restore` le rejoue et supprime les clés créées. Les programmes au démarrage sont
   désactivés via `StartupApproved` (comme le Gestionnaire des tâches), jamais supprimés.
6. **Suppression d'espace** définitive (comme « Nettoyage de disque ») : les fichiers concernés sont
   jetables, la corbeille ne libérerait rien. Fichiers verrouillés laissés en place et comptés ; racines
   vérifiées par `is_safe_reclaim_root` ; liens et jonctions retirés sans suivre leur cible.
7. **Services** : modification limitée à une liste blanche de 17 services optionnels.

## Conséquences

- Nouvelles dépendances : `sysinfo 0.37` (features `system`, `disk` ; 0.40 exige rustc 1.95), `winreg`
  (déjà présent), `windows-sys` (features `Win32_UI_Shell`, `Win32_Globalization`).
- `DomainError` gagne `Unsupported`, `ElevationDenied`, `UnknownItem`, `CommandFailed` (aucun `match`
  exhaustif existant à migrer).
- La CLI gagne 10 commandes avec alias français ; l'application desktop gagne la route `/toolkit`.
- Hors périmètre volontaire : désinstallation forcée d'applications système, modification de services
  hors liste blanche, nettoyage de registre « orphelin » (gain nul, risque réel).
