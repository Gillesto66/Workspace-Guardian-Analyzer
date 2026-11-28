//! Adaptateur `ReportGeneratorPort` (docs/06-roadmap.md Phase 4) : export JSON, CSV, rapport HTML
//! autonome. Ne fait aucune I/O disque lui-même — produit des `String` en mémoire, laissant à l'appelant
//! (Use Case, CLI) le choix de les écrire ou non (cohérent avec le mode dry-run, docs/02 §9).

mod csv_report;
pub mod health_presentation;
mod html_report;
mod json_report;
mod labels;

use wg_domain::entities::{CleanupCandidate, ScanSession};
use wg_domain::errors::DomainError;
use wg_domain::ports::{ReportBranding, ReportGeneratorPort};

pub struct ReportGenerator;

impl Default for ReportGenerator {
    fn default() -> Self {
        Self::new()
    }
}

impl ReportGenerator {
    pub fn new() -> Self {
        Self
    }
}

impl ReportGeneratorPort for ReportGenerator {
    fn generate_json(
        &self,
        session: &ScanSession,
        candidates: &[CleanupCandidate],
    ) -> Result<String, DomainError> {
        json_report::generate(session, candidates)
    }

    fn generate_csv(&self, candidates: &[CleanupCandidate]) -> Result<String, DomainError> {
        Ok(csv_report::generate(candidates))
    }

    fn generate_html(
        &self,
        session: &ScanSession,
        candidates: &[CleanupCandidate],
    ) -> Result<String, DomainError> {
        html_report::generate(session, candidates)
    }

    fn generate_html_with_branding(
        &self,
        session: &ScanSession,
        candidates: &[CleanupCandidate],
        branding: &ReportBranding,
    ) -> Result<String, DomainError> {
        html_report::generate_with_branding(session, candidates, branding)
    }
}
