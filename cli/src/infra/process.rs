use anyhow::{bail, Context, Result};
use std::io::Write;
use std::path::Path;
use std::process::{Command, ExitStatus, Stdio};

use crate::app::ports::{CommandOutput, CommandRunner};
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

    fn run_coach(&self, coach: &CoachConfig, prompt: &str, working_dir: &Path) -> Result<i32> {
        let status = match coach.transport {
            PromptTransport::Stdin => run_coach_stdin(coach, prompt, working_dir)?,
            PromptTransport::Arg => run_coach_arg(coach, prompt, working_dir)?,
        };

        if status.success() {
            return Ok(0);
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

fn run_coach_stdin(coach: &CoachConfig, prompt: &str, working_dir: &Path) -> Result<ExitStatus> {
    let mut child = Command::new(&coach.cmd)
        .args(&coach.args)
        .current_dir(working_dir)
        .stdin(Stdio::piped())
        .stdout(Stdio::inherit())
        .stderr(Stdio::inherit())
        .spawn()
        .with_context(|| format!("impossible de lancer le coach '{}'", coach.cmd))?;

    {
        let mut stdin = child
            .stdin
            .take()
            .ok_or_else(|| anyhow::anyhow!("stdin du processus coach indisponible"))?;
        stdin
            .write_all(prompt.as_bytes())
            .with_context(|| format!("impossible d'écrire le prompt vers '{}'", coach.cmd))?;
    }

    child
        .wait()
        .with_context(|| format!("attente du processus coach '{}' échouée", coach.cmd))
}

fn run_coach_arg(coach: &CoachConfig, prompt: &str, working_dir: &Path) -> Result<ExitStatus> {
    let mut resolved_args = Vec::with_capacity(coach.args.len() + 1);
    let mut replaced = false;
    for arg in &coach.args {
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

    Command::new(&coach.cmd)
        .args(&resolved_args)
        .current_dir(working_dir)
        .stdin(Stdio::inherit())
        .stdout(Stdio::inherit())
        .stderr(Stdio::inherit())
        .status()
        .with_context(|| format!("impossible de lancer le coach '{}'", coach.cmd))
}
