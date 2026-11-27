use anyhow::{bail, Result};

use crate::app::ports::{CommandRunner, WorkspaceRepo};
use crate::domain::coach::{assemble_coach_prompt, CoachMode};
use crate::domain::error::DomainError;

#[derive(Debug, Clone)]
pub struct CoachOutput {
    pub session_id: String,
    pub mode: CoachMode,
    pub prompt: String,
    pub exit_code: Option<i32>,
}

pub fn execute_coach(
    repo: &dyn WorkspaceRepo,
    runner: &dyn CommandRunner,
    mode: CoachMode,
    session_id: Option<&str>,
    dry_run: bool,
) -> Result<CoachOutput> {
    let config = repo.load_config()?;
    let roadmap = repo.load_roadmap()?;
    let progress = repo.load_progress()?;

    let session = match session_id {
        Some(id) => roadmap
            .find_session(id)
            .ok_or_else(|| DomainError::SessionNotFound(id.to_string()))?,
        None => roadmap
            .next_unvalidated(&progress)
            .ok_or(DomainError::AllSessionsCompleted)?,
    };

    let template = repo.read_prompt_template(mode)?;
    let pseudocode = repo.read_lab_file(&session.id, "pseudocode.md")?;
    let sources = repo.collect_lab_sources(&session.id)?;

    let prompt = assemble_coach_prompt(&template, session, pseudocode.as_deref(), &sources);

    let exit_code = if dry_run {
        None
    } else {
        if config.coach.cmd.trim().is_empty() {
            bail!("`coach.cmd` ne peut pas être vide dans config.toml");
        }
        let code = runner.run_coach(
            &config.coach.cmd,
            &config.coach.args,
            &prompt,
            repo.root_dir(),
        )?;
        Some(code)
    };

    Ok(CoachOutput {
        session_id: session.id.clone(),
        mode,
        prompt,
        exit_code,
    })
}
