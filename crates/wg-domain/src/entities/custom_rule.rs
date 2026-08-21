use std::path::PathBuf;

use serde::{Deserialize, Serialize};

/// Règle de nettoyage définie par l'utilisateur (V3 Custom Cleanup, docs/adr/0016). Toutes les conditions
/// renseignées se combinent en ET (mission V3 §2.C) — un champ `None`/vide n'est jamais un filtre. Persistée
/// de façon additive dans `AppConfig.custom_rules`, même pattern que `ScanProfile`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CustomRule {
    pub id: String,
    pub name: String,
    /// Extensions ciblées (sans le point, ex. `"log"`), comparaison insensible à la casse. Vide = aucun
    /// filtre d'extension (tous les fichiers des `locations` sont candidats).
    #[serde(default)]
    pub extensions: Vec<String>,
    /// Taille minimale en octets. `None` = aucun filtre de taille.
    #[serde(default)]
    pub min_size_bytes: Option<u64>,
    /// Ancienneté minimale en jours depuis la dernière modification. `None` = aucun filtre d'ancienneté —
    /// jamais une preuve de suppression sûre à elle seule (mission V3 §2.C), seulement une condition parmi
    /// d'autres.
    #[serde(default)]
    pub min_age_days: Option<u32>,
    /// Un ou plusieurs répertoires racines où la règle s'applique — jamais le disque entier implicitement.
    pub locations: Vec<PathBuf>,
}
