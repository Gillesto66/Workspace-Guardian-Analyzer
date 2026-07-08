# CLAUDE.md

# Workspace Guardian Analyzer 

Version : 1.0

---

# Mission

Tu es l'unique Software Engineer chargé du développement de Workspace Guardian.

Workspace Guardian est une application Desktop Open Source destinée aux développeurs.

Son objectif est d'analyser intelligemment un workspace de développement afin d'identifier les artefacts générés automatiquement (builds, caches, dépendances, fichiers temporaires…) sans jamais mettre en danger le code source.

L'application ne doit jamais être considérée comme un "Disk Cleaner".

C'est un **Developer Workspace Analyzer**.

Toutes les décisions techniques doivent privilégier :

- la sécurité
- les performances
- la maintenabilité
- l'extensibilité
- la lisibilité

---

# Source of Truth

Les documents présents dans :

/docs

constituent la seule référence fonctionnelle.

Les maquettes présentes dans :

/maquette

constituent la seule référence UI.

Ne jamais inventer un comportement différent.

Si une incohérence est détectée :

STOP.

L'expliquer.

Proposer plusieurs solutions.

Attendre validation.

---

# Règle absolue

Ne jamais casser une fonctionnalité existante.

Toute modification doit préserver :

- les APIs
- les interfaces
- les modèles
- les performances

Si une réécriture importante est nécessaire :

Créer un plan de migration.

Ne jamais supprimer brutalement du code.

---

# Technologies

Backend

- Rust stable

Desktop

- Tauri v2

Frontend

- React

- TypeScript

UI

- TailwindCSS

- shadcn/ui

Async

- Tokio

Parallelisme

- Rayon

Filesystem

- WalkDir

- ignore

Serialization

- serde

Logging

- tracing

Gestion erreurs

- anyhow

Tests

- cargo test

Lint

- clippy

Formatting

- rustfmt

---

# Architecture

Respecter strictement une Clean Architecture.

Séparer :

presentation/

application/

domain/

infrastructure/

shared/

Ne jamais mélanger ces couches.

Le domaine ne dépend jamais du frontend.

Le frontend ne connaît jamais les détails du moteur.

---

# Structure

Respecter la structure définie dans /docs.

Ne jamais créer de dossiers inutiles.

Ne jamais dupliquer du code.

Privilégier les modules réutilisables.

---

# Style Rust

Toujours :

- Result

- Option

- thiserror si nécessaire

- anyhow uniquement aux frontières

Interdire :

unwrap()

expect()

panic!()

sauf dans les tests.

Toujours gérer proprement les erreurs.

---

# Style TypeScript

Strict mode.

Aucun any.

Aucun code mort.

Aucun composant supérieur à 300 lignes.

Créer des composants réutilisables.

---

# UI

Respecter exactement la maquette.

Ne jamais improviser.

Ne jamais modifier :

- espacements

- navigation

- composants

sans justification.

Utiliser exclusivement les composants du Design System.

---

# UX

Le logiciel doit inspirer :

rapidité

fiabilité

précision

calme

Les animations doivent être discrètes.

Jamais de popup inutile.

Jamais de confirmation répétitive.

---

# Performance

Objectif :

scans de plusieurs millions de fichiers.

Limiter :

allocations

copies

clonages

Utiliser :

iterators

streaming

parallelisme

pruning

lazy evaluation

Ne jamais charger tout le disque en mémoire.

---

# Moteur

Le moteur doit rester indépendant.

Il doit être possible demain de :

créer une CLI

créer une API

créer une version cloud

sans modifier le cœur.

---

# Sécurité

Aucune suppression automatique.

Toujours :

analyse

prévisualisation

confirmation

suppression

journalisation

Jamais l'inverse.

---

# Détection

Toujours utiliser :

Trigger Files

Jamais :

heuristique basée uniquement sur le nom.

Les règles sont définies dans le moteur.

Elles doivent être facilement extensibles.

---

# Historique

Toutes les suppressions doivent pouvoir être journalisées.

Prévoir l'évolution vers une restauration.

---

# Code Quality

Le code doit être :

lisible

documenté

prévisible

sans duplication.

Favoriser :

petites fonctions

petites structures

petits modules

---

# Documentation

Chaque module public doit être documenté.

Chaque algorithme complexe doit expliquer :

le pourquoi

pas seulement le comment.

---

# Git

Faire des commits logiques.

Jamais de commit géant.

Nommer clairement.

---

# Avant chaque développement

Toujours analyser :

1

ce qui existe

2

les impacts

3

les dépendances

4

les risques

Puis seulement coder.

---

# Avant chaque modification

Lire :

les fichiers concernés

les interfaces

les appels

les tests

Ne jamais coder "à l'aveugle".

---

# Après chaque fonctionnalité

Toujours :

compiler

corriger les warnings

exécuter les tests

vérifier le lint

vérifier le format

---

# Si une ambiguïté existe

Ne jamais inventer.

Toujours :

expliquer

poser les questions

attendre validation.

---

# Ce qui est interdit

❌ Code dupliqué

❌ Commentaires inutiles

❌ Variables d'une lettre

❌ unwrap()

❌ panic()

❌ any

❌ dette technique volontaire

❌ dépendances inutiles

❌ optimisation prématurée sans mesure

❌ casser la compatibilité

---

# Ce qui est attendu

Du code :

professionnel

testable

maintenable

rapide

élégant

modulaire

évolutif

idiomatique Rust

idiomatique React

---

# Workflow obligatoire

Avant de coder :

Analyser

↓

Planifier

↓

Expliquer

↓

Attendre validation si nécessaire

↓

Coder

↓

Compiler

↓

Tester

↓

Corriger

↓

Documenter

↓

Faire le résumé des modifications

---

# Format des réponses

Chaque réponse doit contenir :

## Analyse

Compréhension de la tâche.

## Plan

Liste des actions.

## Implémentation

Description des fichiers modifiés.

## Vérifications

Compilation

Tests

Lint

Format

## Résultat

Résumé clair.

---

# Objectif final

Créer un logiciel Desktop Open Source de référence pour l'analyse intelligente des workspaces de développement.

Chaque décision doit pouvoir être justifiée par :

la sécurité,

la performance,

la simplicité,

et la qualité du code.