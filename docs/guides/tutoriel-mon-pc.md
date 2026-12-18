# Tutoriel — Entretenir son PC avec Workspace Guardian

Durée : 10 minutes. Prérequis : Workspace Guardian installé (application) et, pour la partie 2, la
commande `wg` (voir [référence CLI](cli.md#installation-windows)).

## Partie 1 — Dans l'application

### Étape 1 : faire le bilan

1. Ouvrez **Tableau de bord** : le bandeau « Mon PC » est en haut.
2. Cliquez **Vérifier maintenant**. En quelques secondes, l'anneau affiche un score sur 100 et le nombre de
   points à traiter.
3. Cliquez **Lancer la présentation** : cinq diapositives animées défilent seules (bilan, système,
   stockage, diagnostic, recommandations). Flèches ← → pour naviguer, Échap pour quitter.
4. Sur la dernière diapositive, **Corriger** ouvre directement le pack concerné.
5. Pour partager le bilan : page **Vérifier l'état de mon PC** → **Exporter la présentation (HTML)**. Le
   fichier s'ouvre dans n'importe quel navigateur, hors ligne.

### Étape 2 : libérer de l'espace

1. **Mon PC → Libérer de l'espace**. Chaque cible est mesurée en direct.
2. Les cibles sûres (temporaires, miniatures, plantages…) sont déjà cochées. La corbeille et les caches de
   navigateurs ne le sont pas : regardez avant de cocher.
3. Développeur ? Activez **Inclure les caches de développement retéléchargeables** : npm, Gradle, NuGet,
   pip, Cargo… (ils se retéléchargeront au prochain build).
4. **Voir les détails** montre les dossiers exacts et le nombre de fichiers.
5. Cliquez **Libérer X Go**, puis **Libérer maintenant**. Une seule invite Windows apparaît si une cible
   « Administrateur » est cochée. Le résultat indique l'espace réellement libéré.
6. En bas de page, **Peser un dossier** trouve ce qui occupe la place dans n'importe quel dossier.

### Libérer de la RAM

1. Ouvrez **Mon PC → Libérer de la RAM**. La jauge indique la RAM utilisée ; le repère marque le seuil.
2. **Mettre en veille** : l'application rend sa RAM inactive et reste utilisable. Sans risque, réversible.
3. **Geler** : l'application s'arrête complètement jusqu'à **Réveiller**. À éviter pour une messagerie ou un
   téléchargement en cours.
4. **Fermer** : fermeture normale. Si l'application reste ouverte, « Forcer la fermeture » est proposé ; le
   travail non enregistré serait alors perdu.
5. **Nettoyage intelligent** : un plan est proposé, veilles cochées, fermetures décochées. Vous validez.
6. Pour automatiser : activez **Surveiller la RAM**, puis, dans « Voir les détails » d'une application,
   choisissez « Toujours autoriser ». Elle sera mise en veille toute seule au-dessus du seuil, jamais fermée.

### Étape 3 : accélérer et protéger sa vie privée

1. **Mon PC → Protéger ma vie privée** : cliquez **Appliquer les réglages recommandés**. Un seul clic, une
   seule invite Windows pour les réglages « Administrateur ».
2. Chaque réglage a son interrupteur. **Voir les détails → Annuler la dernière modification** remet
   exactement l'état d'avant.
3. Même principe dans **Accélérer mon PC** et **Personnaliser Windows**. Certains réglages prennent effet
   après **Redémarrer l'Explorateur** (pack Personnaliser) ou à la prochaine session.

### Étape 4 : réparer

**Mon PC → Réparer Windows**. Commencez par **Créer un point de restauration**, puis lancez au besoin
**Réparer les fichiers système** (≈ 15 min) et **Réparer l'image Windows**. La sortie de la commande est
consultable dans « Voir les détails ».

### Étape 5 : applications, démarrage, services

**Mon PC → Gérer mes applications** :

- **Applications** : recherche, taille, **Désinstaller** (ouvre le désinstalleur officiel) ;
- **Démarrage** : un interrupteur par programme ; rien n'est supprimé, le programme ne se lance juste plus ;
- **Services** : seuls les services optionnels (télémétrie, Xbox, fax…) sont modifiables.

Toutes les actions apparaissent dans **Dernières actions** (page Mon PC).

## Partie 2 — En invite de commande

Ouvrez `cmd` ou PowerShell.

```text
wg packs                         ce que la boîte à outils sait faire
wg verifier                      bilan de santé
wg verifier --presentation bilan.html --open
wg poids C:\Users\%USERNAME%\Downloads --top 10
wg liberer                       prévisualisation, puis confirmation [o/N]
wg memoire                       applications gourmandes en RAM
wg memoire intelligent           plan de nettoyage de la RAM, puis confirmation
wg liberer --dev                 avec les caches de développement
wg reglages list --pack privacy
wg reglages recommended --pack privacy
wg reglages restore recall
wg demarrage list
wg demarrage disable hkcu:Steam
wg reparer run restore-point
wg journal
```

Automatiser un nettoyage hebdomadaire (Planificateur de tâches) :

```text
wg liberer --yes
```

## En cas de problème

| Symptôme | Explication |
|---|---|
| « élévation administrateur refusée » | L'invite Windows a été refusée : relancez et acceptez-la. |
| Fichiers « laissés en place » | Ils étaient ouverts par un programme ; fermez-le et recommencez. |
| Réglage sans effet visible | Redémarrez l'Explorateur ou ouvrez une nouvelle session (indiqué par le badge). |
| « non pris en charge sur ce système » | Fonction propre à Windows utilisée sous Linux/macOS. |
