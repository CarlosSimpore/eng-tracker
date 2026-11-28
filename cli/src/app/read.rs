use anyhow::{bail, Result};

use crate::app::ports::WorkspaceRepo;
use crate::domain::error::DomainError;
use crate::domain::roadmap::Session;

#[derive(Debug, Clone)]
pub struct ReadOutput {
    pub session: Session,
    pub content: String,
}

pub fn execute_read(repo: &dyn WorkspaceRepo, session_id: Option<&str>) -> Result<ReadOutput> {
    let roadmap = repo.load_roadmap()?;
    let progress = repo.load_progress()?;

    let session = match session_id {
        Some(id) => roadmap
            .find_session(id)
            .ok_or_else(|| DomainError::SessionNotFound(id.to_string()))?
            .clone(),
        None => roadmap
            .next_unvalidated(&progress)
            .ok_or(DomainError::AllSessionsCompleted)?
            .clone(),
    };

    let Some(content) = repo.read_lesson(&session.id)? else {
        bail!(
            "Aucune leçon enregistrée pour {}. Lancez d'abord : track coach lesson",
            session.id
        );
    };

    Ok(ReadOutput { session, content })
}
