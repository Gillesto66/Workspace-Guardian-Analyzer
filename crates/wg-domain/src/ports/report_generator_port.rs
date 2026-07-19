use serde::{Deserialize, Serialize};

use crate::entities::{CleanupCandidate, ScanSession};
use crate::errors::DomainError;

/// En-tête/pied de page injectable dans le rapport HTML (docs/09-roadmap-v2.md Phase 10), pour un usage
/// en contexte professionnel (rapport à destination d'une équipe). Contenu HTML de confiance : fourni par
/// l'utilisateur qui génère et ouvre son propre rapport localement, jamais transmis à un tiers par
/// l'application elle-même.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct ReportBranding {
    pub header_html: Option<String>,
    pub footer_html: Option<String>,
}

/// Génération de rapports (Phase 4+, `wg-infra-report` : JSON/CSV/HTML).
pub trait ReportGeneratorPort: Send + Sync {
    fn generate_json(
        &self,
        session: &ScanSession,
        candidates: &[CleanupCandidate],
    ) -> Result<String, DomainError>;
    fn generate_csv(&self, candidates: &[CleanupCandidate]) -> Result<String, DomainError>;
    fn generate_html(
        &self,
        session: &ScanSession,
        candidates: &[CleanupCandidate],
    ) -> Result<String, DomainError>;

    /// Additif (Phase 10) : mêmes garanties que `generate_html`, avec un en-tête/pied de page injecté.
    /// Défaut = délègue à `generate_html` (ignore `branding`) — préserve la compatibilité de tout
    /// implémenteur existant du port sans qu'il ait à connaître ce nouveau concept (Ouvert/Fermé,
    /// docs/02-architecture.md §3).
    fn generate_html_with_branding(
        &self,
        session: &ScanSession,
        candidates: &[CleanupCandidate],
        branding: &ReportBranding,
    ) -> Result<String, DomainError> {
        let _ = branding;
        self.generate_html(session, candidates)
    }
}
