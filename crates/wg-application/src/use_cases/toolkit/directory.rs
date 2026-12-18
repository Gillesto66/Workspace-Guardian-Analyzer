//! "Peser un répertoire" : délègue le parcours à l'adaptateur, puis classe les enfants.

use std::path::Path;
use std::sync::Arc;

use wg_domain::ports::DirectorySizePort;
use wg_domain::toolkit::directory_size::{rank_children, DirectorySizeReport};

use crate::errors::ApplicationResult;

pub struct MeasureDirectoryUseCase {
    directory_size: Arc<dyn DirectorySizePort>,
}

impl MeasureDirectoryUseCase {
    pub fn new(directory_size: Arc<dyn DirectorySizePort>) -> Self {
        Self { directory_size }
    }

    pub async fn execute(&self, root: &Path, top: usize) -> ApplicationResult<DirectorySizeReport> {
        let mut report = self.directory_size.measure(root).await?;
        report.children = rank_children(std::mem::take(&mut report.children), top);
        Ok(report)
    }
}
