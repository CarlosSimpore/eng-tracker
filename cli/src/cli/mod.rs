pub mod args;
mod markdown;

use anyhow::Result;
use clap::Parser;
use std::process::ExitCode;

use crate::app::{coach, status, today, verify};
use crate::infra::fs_repo::FsWorkspaceRepo;
use crate::infra::process::StdCommandRunner;
use args::{Cli, Commands};

pub fn run() -> ExitCode {
    let cli = Cli::parse();
    match dispatch(cli) {
        Ok(code) => code,
        Err(err) => {
            eprintln!("Erreur : {err:#}");
            ExitCode::from(1)
        }
    }
}

fn dispatch(cli: Cli) -> Result<ExitCode> {
    let repo = FsWorkspaceRepo::discover(cli.root)?;
    let runner = StdCommandRunner;

    match cli.command {
        Commands::Today => {
            let out = today::execute_today(&repo)?;
            println!("Session  : {} — {}", out.session.id, out.session.title);
            println!("Semaine  : {} (Jour {})", out.session.week, out.session.day);
            println!("Pilier   : {}", out.session.pillar);
            println!("Type lab : {}", out.session.lab_type);
            println!("Objectif : {}", out.session.objective);
            println!("\nNotions clés :");
            for concept in &out.session.key_concepts {
                println!("  - {concept}");
            }
            println!("\nCritères de validation :");
            for criterion in &out.session.validation_criteria {
                println!("  - {criterion}");
            }
            println!("\nLab      : {}", out.lab_dir.display());
            if out.created_files.is_empty() {
                println!("Fichiers : squelette déjà présent");
            } else {
                println!("Créés    :");
                for path in &out.created_files {
                    println!("  + {}", path.display());
                }
            }
            Ok(ExitCode::SUCCESS)
        }

        Commands::Verify { session_id } => {
            let out = verify::execute_verify(&repo, &runner, session_id.as_deref())?;
            println!(
                "Vérification Proof-of-Work : {} — {}",
                out.session.id, out.session.title
            );
            for check in &out.checks {
                let badge = if check.passed { "[PASS]" } else { "[FAIL]" };
                println!("  {badge} {} : {}", check.name, check.detail);
            }

            if !out.passed {
                if let Some(cmd_out) = &out.command_output {
                    if !cmd_out.success {
                        if !cmd_out.stdout.trim().is_empty() {
                            eprintln!("\n--- stdout ---\n{}", cmd_out.stdout.trim_end());
                        }
                        if !cmd_out.stderr.trim().is_empty() {
                            eprintln!("\n--- stderr ---\n{}", cmd_out.stderr.trim_end());
                        }
                    }
                }
                return Ok(ExitCode::from(1));
            }

            if out.newly_completed {
                if let Some(ts) = out.completed_at {
                    println!("\nSession validée le {}", ts.format("%Y-%m-%d %H:%M UTC"));
                }
                if let Some(journal) = &out.journal_path {
                    println!("Journal mis à jour : {}", journal.display());
                }
            } else {
                println!("\nSession déjà validée précédemment (état et journal inchangés).");
            }

            if let Some(commit) = &out.commit_suggestion {
                println!("Commit suggéré     : {commit}");
            }
            Ok(ExitCode::SUCCESS)
        }

        Commands::Status => {
            let report = status::execute_status(&repo)?;
            println!("{}", report.program_title);
            println!(
                "Progression globale : {}/{} ({:.1}%)",
                report.completed_sessions, report.total_sessions, report.global_percentage
            );
            println!("Streak courant      : {} jour(s)", report.current_streak);
            println!("\nProgression par pilier :");
            for pillar in &report.pillars {
                let pct = match pillar.percentage() {
                    Some(v) => format!("{v:.1}%"),
                    None => "—".to_string(),
                };
                println!(
                    "  - {:<18} {}/{} ({})",
                    pillar.pillar.as_str(),
                    pillar.completed,
                    pillar.total,
                    pct
                );
            }
            Ok(ExitCode::SUCCESS)
        }

        Commands::Coach {
            mode,
            dry_run,
            interactive,
            print,
            raw,
            session,
        } => {
            let interactive_override = if interactive {
                Some(true)
            } else if print {
                Some(false)
            } else {
                None
            };
            let use_markdown = markdown::should_render_markdown(raw);

            let out = coach::execute_coach(
                &repo,
                &runner,
                mode.into(),
                session.as_deref(),
                dry_run,
                interactive_override,
                use_markdown,
            )?;
            if dry_run {
                print!("{}", out.prompt);
                return Ok(ExitCode::SUCCESS);
            }
            if let Some(md) = out.response_markdown.as_deref() {
                if use_markdown {
                    markdown::render_markdown(md);
                } else {
                    print!("{md}");
                }
            }
            if out.saved_lesson_path.is_some() {
                eprintln!("Cours enregistré : labs/{}/lesson.md", out.session_id);
            }
            let code = out.exit_code.unwrap_or(0);
            if code == 0 {
                Ok(ExitCode::SUCCESS)
            } else {
                Ok(ExitCode::from(u8::try_from(code).unwrap_or(1)))
            }
        }
    }
}
