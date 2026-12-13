# HoM Tracker (GW2 -> GW3)

Application desktop **pur Rust (`egui` / `eframe`)** pour suivre en quasi-direct l'évolution du **Panthéon des Hauts Faits (Hall of Monuments)** de *Guild Wars 2* vers *Guild Wars 3*, gérer tes favoris/objectifs, et recevoir des recommandations sur les activités les plus rapides à prioriser.

## Architecture (Clean Architecture + DDD)

Le projet est organisé en **Cargo workspace à 4 crates** respectant strictement la règle de dépendance (le domaine ne dépend d'aucun framework, ni d'HTTP, ni d'egui, ni de Win32) :

```text
hom-tracker/
├── data/hom_catalog.json         # Catalogue curé des 102 objectifs (mappings 2-couches, durées, tags, astuces)
└── crates/
    ├── hom-domain/               # Cœur métier pur (Value Objects, Entities, Aggregate Root, PriorityEngine, Ports)
    ├── hom-application/          # Cas d'usage (sync, favoris, objectifs, mode démo, calcul du plan de focus)
    ├── hom-infrastructure/       # Adaptateurs (API GW2 v2 via rustls, MumbleLink Win32, stockage JSON atomique)
    └── hom-desktop/              # Composition root + UI desktop egui + worker non bloquant
```

### Résolution 2-couches de l'API GW2 v2
Dans l'API officielle `api.guildwars2.com/v2`, le groupe Panthéon (`A36040F2-3C38-4378-A065-E7D3C96D5194`) expose des succès « revendication » à 3 états (`0` non fini, `1` **à revendiquer en jeu**, `2` validé), tandis que la progression détaillée (`current / max`) vit dans les succès sous-jacents. `hom-tracker` croise automatiquement les deux couches pour afficher :
- des alertes **« À revendiquer en jeu »** ;
- la vraie barre de progression (`x / max`, `%`) ;
- un moteur de priorité (`PriorityEngine`) qui exploite la **marge par catégorie** (ex. 35 requis sur 53 en Fondamentaux) et le contexte **MumbleLink** en temps réel.

## Légalité (CGU ArenaNet)
- **API GW2 v2** : clé en lecture seule (`account`, `progression`), polling respectueux (180 s par défaut).
- **MumbleLink** : lecture seule de la mémoire partagée officielle exposée par GW2 (aucune injection DLL, aucune modification du client).

## Lancer le projet

```powershell
cargo run --release
```

## Tests & lints

```powershell
cargo test --workspace
cargo clippy --workspace --all-targets
```
