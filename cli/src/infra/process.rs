use anyhow::{bail, Context, Result};
use std::io::Write;
use std::path::Path;
use std::process::{Command, ExitStatus, Stdio};

use crate::app::ports::{CoachRunResult, CommandOutput, CommandRunner};
use crate::domain::config::{CoachConfig, PromptTransport};

pub struct StdCommandRunner;

impl CommandRunner for StdCommandRunner {
    fn run_in_dir(&self, cmd: &[String], working_dir: &Path) -> Result<CommandOutput> {
        let (program, args) = cmd
            .split_first()
            .ok_or_else(|| anyhow::anyhow!("commande vide"))?;

        let output = Command::new(program)
            .args(args)
            .current_dir(working_dir)
            .output()
            .with_context(|| {
                format!(
                    "impossible d'exécuter '{}' dans '{}'",
                    program,
                    working_dir.display()
                )
            })?;

        Ok(CommandOutput {
            success: output.status.success(),
            exit_code: output.status.code(),
            stdout: String::from_utf8_lossy(&output.stdout).into_owned(),
            stderr: String::from_utf8_lossy(&output.stderr).into_owned(),
        })
    }

    fn run_coach(
        &self,
        coach: &CoachConfig,
        prompt: &str,
        working_dir: &Path,
        interactive: bool,
        capture_stdout: bool,
    ) -> Result<CoachRunResult> {
        let base_args = coach.active_args(interactive);

        let (status, stdout) = if interactive {
            // Interactive sessions require a live TTY on stdin/stdout/stderr, so the prompt goes via args.
            let status = run_coach_arg_inherit(&coach.cmd, base_args, prompt, working_dir)?;
            (status, None)
        } else {
            match coach.transport {
                PromptTransport::Stdin => {
                    run_coach_stdin(&coach.cmd, base_args, prompt, working_dir, capture_stdout)?
                }
                PromptTransport::Arg => {
                    run_coach_arg(&coach.cmd, base_args, prompt, working_dir, capture_stdout)?
                }
            }
        };

        if status.success() {
            return Ok(CoachRunResult {
                exit_code: 0,
                stdout,
            });
        }

        if let Some(out) = &stdout {
            if !out.trim().is_empty() {
                eprintln!("{out}");
            }
        }

        match status.code() {
            Some(code) => bail!("le processus coach '{}' a échoué (code {code})", coach.cmd),
            None => bail!(
                "le processus coach '{}' a été interrompu par un signal",
                coach.cmd
            ),
        }
    }
}

fn run_coach_stdin(
    cmd: &str,
    base_args: &[String],
    prompt: &str,
    working_dir: &Path,
    capture_stdout: bool,
) -> Result<(ExitStatus, Option<String>)> {
    let stdout_stdio = if capture_stdout {
        Stdio::piped()
    } else {
        Stdio::inherit()
    };

    let mut child = Command::new(cmd)
        .args(base_args)
        .current_dir(working_dir)
        .stdin(Stdio::piped())
        .stdout(stdout_stdio)
        .stderr(Stdio::inherit())
        .spawn()
        .with_context(|| format!("impossible de lancer le coach '{cmd}'"))?;

    {
        let mut stdin = child
            .stdin
            .take()
            .ok_or_else(|| anyhow::anyhow!("stdin du processus coach indisponible"))?;
        stdin
            .write_all(prompt.as_bytes())
            .with_context(|| format!("impossible d'écrire le prompt vers '{cmd}'"))?;
    }

    if capture_stdout {
        let output = child
            .wait_with_output()
            .with_context(|| format!("attente du processus coach '{cmd}' échouée"))?;
        let text = String::from_utf8_lossy(&output.stdout).into_owned();
        Ok((output.status, Some(text)))
    } else {
        let status = child
            .wait()
            .with_context(|| format!("attente du processus coach '{cmd}' échouée"))?;
        Ok((status, None))
    }
}

const MAX_ARG_PROMPT_BYTES: usize = 128 * 1024 - 1024;

fn resolve_prompt_args(base_args: &[String], prompt: &str) -> Result<Vec<String>> {
    let mut resolved_args = Vec::with_capacity(base_args.len() + 1);
    let mut replaced = false;
    for arg in base_args {
        if arg.contains("{prompt}") {
            resolved_args.push(arg.replace("{prompt}", prompt));
            replaced = true;
        } else {
            resolved_args.push(arg.clone());
        }
    }
    if !replaced {
        resolved_args.push(prompt.to_string());
    }
    for arg in &resolved_args {
        if arg.len() > MAX_ARG_PROMPT_BYTES {
            bail!(
                "le prompt ({} octets) dépasse la limite d'argument Linux (~128 Ko) ; utilisez `--dry-run`",
                arg.len()
            );
        }
    }
    Ok(resolved_args)
}

fn run_coach_arg_inherit(
    cmd: &str,
    base_args: &[String],
    prompt: &str,
    working_dir: &Path,
) -> Result<ExitStatus> {
    let resolved_args = resolve_prompt_args(base_args, prompt)?;
    Command::new(cmd)
        .args(&resolved_args)
        .current_dir(working_dir)
        .stdin(Stdio::inherit())
        .stdout(Stdio::inherit())
        .stderr(Stdio::inherit())
        .status()
        .with_context(|| format!("impossible de lancer le coach '{cmd}'"))
}

fn run_coach_arg(
    cmd: &str,
    base_args: &[String],
    prompt: &str,
    working_dir: &Path,
    capture_stdout: bool,
) -> Result<(ExitStatus, Option<String>)> {
    if !capture_stdout {
        let status = run_coach_arg_inherit(cmd, base_args, prompt, working_dir)?;
        return Ok((status, None));
    }

    let resolved_args = resolve_prompt_args(base_args, prompt)?;
    let output = Command::new(cmd)
        .args(&resolved_args)
        .current_dir(working_dir)
        .stdin(Stdio::inherit())
        .stdout(Stdio::piped())
        .stderr(Stdio::inherit())
        .output()
        .with_context(|| format!("impossible de lancer le coach '{cmd}'"))?;

    let text = String::from_utf8_lossy(&output.stdout).into_owned();
    Ok((output.status, Some(text)))
}
