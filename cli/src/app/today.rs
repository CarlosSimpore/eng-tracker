use anyhow::Result;
use std::path::PathBuf;

use crate::app::ports::WorkspaceRepo;
use crate::domain::error::DomainError;
use crate::domain::roadmap::Session;

#[derive(Debug, Clone)]
pub struct TodayOutput {
    pub session: Session,
    pub lab_dir: PathBuf,
    pub created_files: Vec<PathBuf>,
}

pub fn execute_today(repo: &dyn WorkspaceRepo) -> Result<TodayOutput> {
    let roadmap = repo.load_roadmap()?;
    let progress = repo.load_progress()?;

    let session = roadmap
        .next_unvalidated(&progress)
        .ok_or(DomainError::AllSessionsCompleted)?
        .clone();

    let scaffold = repo.ensure_lab_scaffold(&session)?;

    Ok(TodayOutput {
        session,
        lab_dir: scaffold.lab_dir,
        created_files: scaffold.created_files,
    })
}
