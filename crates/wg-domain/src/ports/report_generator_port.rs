use crate::entities::{CleanupCandidate, ScanSession};
use crate::errors::DomainError;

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
}
