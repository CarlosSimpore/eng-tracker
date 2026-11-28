use anyhow::{bail, Result};

use crate::app::ports::{CommandRunner, WorkspaceRepo};
use crate::domain::coach::assemble_ask_prompt;
use crate::domain::error::DomainError;
use crate::domain::roadmap::Session;

#[derive(Debug, Clone)]
pub struct AskOutput {
    pub session: Session,
    pub prompt: String,
    pub exit_code: Option<i32>,
}

pub fn execute_ask(
    repo: &dyn WorkspaceRepo,
    runner: &dyn CommandRunner,
    session_id: Option<&str>,
    question: Option<&str>,
    dry_run: bool,
) -> Result<AskOutput> {
    let config = repo.load_config()?;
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

    let Some(lesson_content) = repo.read_lesson(&session.id)? else {
        bail!(
            "Aucune leçon enregistrée pour {}. Lancez d'abord : track coach lesson",
            session.id
        );
    };

    let template = repo.read_ask_template()?;
    let prompt = assemble_ask_prompt(&template, &session, &lesson_content, question);

    if dry_run {
        return Ok(AskOutput {
            session,
            prompt,
            exit_code: None,
        });
    }

    if config.coach.cmd.trim().is_empty() {
        bail!("`coach.cmd` ne peut pas être vide dans config.toml");
    }

    let run_result = runner.run_coach(&config.coach, &prompt, repo.root_dir(), true, false)?;

    Ok(AskOutput {
        session,
        prompt,
        exit_code: Some(run_result.exit_code),
    })
}
