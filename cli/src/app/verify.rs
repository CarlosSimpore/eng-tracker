use anyhow::{bail, Result};
use chrono::{DateTime, Utc};
use std::fmt::Write as _;
use std::path::PathBuf;

use crate::app::ports::{CommandOutput, CommandRunner, WorkspaceRepo};
use crate::domain::error::DomainError;
use crate::domain::roadmap::{count_non_template_lines, Session};

const MIN_SECONDARY_MARKDOWN_LINES: usize = 5;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CheckResult {
    pub name: String,
    pub passed: bool,
    pub detail: String,
}

#[derive(Debug, Clone)]
pub struct VerifyOutput {
    pub session: Session,
    pub passed: bool,
    pub checks: Vec<CheckResult>,
    pub command_output: Option<CommandOutput>,
    pub newly_completed: bool,
    pub completed_at: Option<DateTime<Utc>>,
    pub journal_path: Option<PathBuf>,
    pub commit_suggestion: Option<String>,
}

pub fn execute_verify(
    repo: &dyn WorkspaceRepo,
    runner: &dyn CommandRunner,
    session_id: Option<&str>,
) -> Result<VerifyOutput> {
    execute_verify_at(repo, runner, session_id, Utc::now())
}

pub fn execute_verify_at(
    repo: &dyn WorkspaceRepo,
    runner: &dyn CommandRunner,
    session_id: Option<&str>,
    now: DateTime<Utc>,
) -> Result<VerifyOutput> {
    let roadmap = repo.load_roadmap()?;
    let mut progress = repo.load_progress()?;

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

    let lab_dir = repo.lab_dir(&session.id);
    if !lab_dir.exists() {
        bail!(
            "le dossier du lab '{}' n'existe pas. Lancez d'abord `track today`.",
            lab_dir.display()
        );
    }

    let mut checks = Vec::new();
    for deliverable in &session.verification.deliverables {
        let content = repo.read_lab_file(&session.id, deliverable)?;
        match content {
            None => checks.push(CheckResult {
                name: format!("Livrable `{deliverable}`"),
                passed: false,
                detail: "fichier manquant".to_string(),
            }),
            Some(text) if deliverable == "pseudocode.md" => {
                let template = repo.deliverable_template(&session, deliverable)?;
                let lines = count_non_template_lines(&text, &template);
                let required = session.verification.min_non_template_lines;
                checks.push(CheckResult {
                    name: format!("Livrable `{deliverable}`"),
                    passed: lines >= required,
                    detail: format!("{lines} ligne(s) hors template (minimum requis : {required})"),
                });
            }
            Some(text) if deliverable.ends_with(".md") => {
                let template = repo.deliverable_template(&session, deliverable)?;
                let lines = count_non_template_lines(&text, &template);
                let required = MIN_SECONDARY_MARKDOWN_LINES;
                checks.push(CheckResult {
                    name: format!("Livrable `{deliverable}`"),
                    passed: lines >= required,
                    detail: format!("{lines} ligne(s) hors template (minimum requis : {required})"),
                });
            }
            Some(text) => {
                let non_empty = text.lines().any(|line| !line.trim().is_empty());
                checks.push(CheckResult {
                    name: format!("Livrable `{deliverable}`"),
                    passed: non_empty,
                    detail: if non_empty {
                        "présent et non vide".to_string()
                    } else {
                        "fichier vide".to_string()
                    },
                });
            }
        }
    }

    let mut command_output = None;
    if let Some(cmd) = &session.verification.test_command {
        if cmd.is_empty() {
            bail!(
                "test_command vide dans roadmap.toml pour la session '{}'",
                session.id
            );
        }
        let output = runner.run_in_dir(cmd, &lab_dir)?;
        let cmd_label = cmd.join(" ");
        checks.push(CheckResult {
            name: format!("Tests (`{cmd_label}`)"),
            passed: output.success,
            detail: if output.success {
                "succès (code 0)".to_string()
            } else {
                format!(
                    "échec (code {})",
                    output
                        .exit_code
                        .map_or_else(|| "signal".to_string(), |c| c.to_string())
                )
            },
        });
        command_output = Some(output);
    }

    let all_passed = checks.iter().all(|c| c.passed);
    if !all_passed {
        return Ok(VerifyOutput {
            session,
            passed: false,
            checks,
            command_output,
            newly_completed: false,
            completed_at: None,
            journal_path: None,
            commit_suggestion: None,
        });
    }

    let newly_completed = progress.mark_completed(&session.id, now);
    let mut journal_path = None;
    if newly_completed {
        repo.save_progress(&progress)?;
        let entry = format_journal_entry(&session, &checks, now);
        journal_path = Some(repo.append_journal_entry(session.week, &entry)?);
    }

    let commit_suggestion = Some(format_commit_suggestion(&session));

    Ok(VerifyOutput {
        session,
        passed: true,
        checks,
        command_output,
        newly_completed,
        completed_at: Some(now),
        journal_path,
        commit_suggestion,
    })
}

fn format_journal_entry(
    session: &Session,
    checks: &[CheckResult],
    completed_at: DateTime<Utc>,
) -> String {
    let mut entry = String::new();
    let date_str = completed_at.format("%Y-%m-%d %H:%M UTC");
    let _ = writeln!(
        entry,
        "## {} — {} ({})",
        session.id, session.title, date_str
    );
    let _ = writeln!(entry, "- **Pilier** : `{}`", session.pillar);
    let _ = writeln!(entry, "- **Objectif** : {}", session.objective);
    entry.push_str("- **Preuves vérifiées** :\n");
    for check in checks {
        let _ = writeln!(entry, "  - {} : {}", check.name, check.detail);
    }
    entry.push('\n');
    entry
}

fn format_commit_suggestion(session: &Session) -> String {
    let commit_type = session
        .verification
        .commit_type
        .as_deref()
        .unwrap_or("feat");
    let summary = session.title.to_lowercase();
    format!("{commit_type}({}): validate {summary}", session.id)
}
