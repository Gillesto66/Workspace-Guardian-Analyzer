//! Use Case de reprise (Phase 7, docs/03-arborescence.md ; docs/01-risques-cas-limites.md §7) : wrapper fin
//! autour de `ScanWorkspaceUseCase` qui positionne les options de reprise, plutôt que de dupliquer la
//! logique de scan elle-même (CLAUDE.md interdit tout code dupliqué). Existe comme fichier dédié pour que
//! chaque appelant (CLI, Tauri) déclenche une reprise explicitement, sans avoir à se souvenir de positionner
//! correctement `ScanOptions.resume`/`enable_checkpointing` lui-même.

use std::path::PathBuf;
use std::sync::Arc;

use wg_domain::entities::ScanOptions;
use wg_domain::ports::ScanEventSink;
use wg_domain::CancellationToken;

use crate::errors::ApplicationResult;
use crate::use_cases::{ScanOutcome, ScanWorkspaceUseCase};

pub struct ResumeScanUseCase {
    scan_workspace: Arc<ScanWorkspaceUseCase>,
}

impl ResumeScanUseCase {
    pub fn new(scan_workspace: Arc<ScanWorkspaceUseCase>) -> Self {
        Self { scan_workspace }
    }

    /// Reprend un scan sur ces racines si un point de reprise existe (sinon, repart proprement de zéro
    /// tout en activant le checkpointing pour cette tentative) — voir
    /// `ScanWorkspaceUseCase::resolve_resume_plan`.
    pub async fn execute(
        &self,
        roots: Vec<PathBuf>,
        options: ScanOptions,
        cancellation: CancellationToken,
        progress_sink: Option<Arc<dyn ScanEventSink>>,
    ) -> ApplicationResult<ScanOutcome> {
        let options = ScanOptions {
            resume: true,
            enable_checkpointing: true,
            ..options
        };

        self.scan_workspace
            .execute_with_progress(roots, options, cancellation, progress_sink)
            .await
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Arc as StdArc;

    use wg_domain::ports::{FileSystemPort, RulesRepositoryPort};
    use wg_domain::rules::RuleSet;
    use wg_domain::DomainError;
    use wg_testkit::in_memory_fs::InMemoryFileSystem;

    use super::*;

    struct BundledOnlyRules;

    impl RulesRepositoryPort for BundledOnlyRules {
        fn load_rule_set(&self) -> Result<RuleSet, DomainError> {
            Ok(RuleSet::default())
        }

        fn reload(&self) -> Result<RuleSet, DomainError> {
            Ok(RuleSet::default())
        }
    }

    #[tokio::test]
    async fn resuming_without_any_prior_checkpoint_scans_from_scratch_successfully() {
        let fs = InMemoryFileSystem::new();
        fs.insert_file("root/readme.md", 10);
        let file_system: StdArc<dyn FileSystemPort> = StdArc::new(fs);
        let scan_workspace = StdArc::new(ScanWorkspaceUseCase::new(
            file_system,
            StdArc::new(BundledOnlyRules),
        ));
        let resume_scan = ResumeScanUseCase::new(scan_workspace);

        let outcome = resume_scan
            .execute(
                vec![PathBuf::from("root")],
                ScanOptions::default(),
                CancellationToken::new(),
                None,
            )
            .await
            .expect("resuming without a checkpoint repository must still complete the scan");

        assert_eq!(outcome.session.stats.files_scanned, 1);
    }
}
