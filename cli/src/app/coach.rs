use anyhow::{bail, Result};
use std::path::PathBuf;

use crate::app::ports::{CommandRunner, WorkspaceRepo};
use crate::domain::coach::{assemble_coach_prompt, sanitize_latex_for_terminal, CoachMode};
use crate::domain::error::DomainError;

#[derive(Debug, Clone)]
pub struct CoachOutput {
    pub session_id: String,
    pub mode: CoachMode,
    pub interactive: bool,
    pub prompt: String,
    pub response_markdown: Option<String>,
    pub saved_lesson_path: Option<PathBuf>,
    pub exit_code: Option<i32>,
}

pub fn execute_coach(
    repo: &dyn WorkspaceRepo,
    runner: &dyn CommandRunner,
    mode: CoachMode,
    session_id: Option<&str>,
    dry_run: bool,
    interactive_override: Option<bool>,
    render_markdown: bool,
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
    let (pseudocode, sources) = if mode.includes_lab_context() {
        (
            repo.read_lab_file(&session.id, "pseudocode.md")?,
            repo.collect_lab_sources(&session.id)?,
        )
    } else {
        (None, Vec::new())
    };

    let prompt = assemble_coach_prompt(mode, &template, session, pseudocode.as_deref(), &sources);
    let interactive = config.coach.is_interactive_mode(mode, interactive_override);

    if dry_run {
        return Ok(CoachOutput {
            session_id: session.id.clone(),
            mode,
            interactive,
            prompt,
            response_markdown: None,
            saved_lesson_path: None,
            exit_code: None,
        });
    }

    if config.coach.cmd.trim().is_empty() {
        bail!("`coach.cmd` ne peut pas être vide dans config.toml");
    }

    let capture_stdout = !interactive && (render_markdown || mode == CoachMode::Lesson);
    let run_result = runner.run_coach(
        &config.coach,
        &prompt,
        repo.root_dir(),
        interactive,
        capture_stdout,
    )?;

    let (response_markdown, saved_lesson_path) = match (mode, run_result.stdout) {
        (CoachMode::Lesson, Some(content)) => {
            let cleaned = sanitize_latex_for_terminal(&content);
            let saved_path = repo.save_lesson(&session.id, &cleaned)?;
            (Some(cleaned), Some(saved_path))
        }
        (_, other) => (other, None),
    };

    Ok(CoachOutput {
        session_id: session.id.clone(),
        mode,
        interactive,
        prompt,
        response_markdown,
        saved_lesson_path,
        exit_code: Some(run_result.exit_code),
    })
}
