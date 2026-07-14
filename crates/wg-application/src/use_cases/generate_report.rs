//! Use Case de génération de rapport (Phase 4, docs/06-roadmap.md) : dernier maillon du pipeline
//! Scan → Analyse → Agrégation → Classification → Rapport. Ne connaît que `ReportGeneratorPort`
//! (domaine) — ignore totalement quel format concret est produit derrière (JSON/CSV/HTML,
//! `wg-infra-report`).

use std::sync::Arc;

use wg_domain::entities::{CleanupCandidate, ScanSession};
use wg_domain::ports::ReportGeneratorPort;

use crate::errors::ApplicationResult;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ReportFormat {
    Json,
    Csv,
    Html,
}

pub struct GenerateReportUseCase {
    report_generator: Arc<dyn ReportGeneratorPort>,
}

impl GenerateReportUseCase {
    pub fn new(report_generator: Arc<dyn ReportGeneratorPort>) -> Self {
        Self { report_generator }
    }

    pub fn execute(
        &self,
        format: ReportFormat,
        session: &ScanSession,
        candidates: &[CleanupCandidate],
    ) -> ApplicationResult<String> {
        let report = match format {
            ReportFormat::Json => self.report_generator.generate_json(session, candidates)?,
            ReportFormat::Csv => self.report_generator.generate_csv(candidates)?,
            ReportFormat::Html => self.report_generator.generate_html(session, candidates)?,
        };
        Ok(report)
    }
}
