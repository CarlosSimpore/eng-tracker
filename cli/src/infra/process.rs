use anyhow::{bail, Context, Result};
use std::path::Path;
use std::process::{Command, Stdio};

use crate::app::ports::{CommandOutput, CommandRunner};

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
        cmd: &str,
        args: &[String],
        prompt: &str,
        working_dir: &Path,
    ) -> Result<i32> {
        let mut resolved_args = Vec::with_capacity(args.len() + 1);
        let mut replaced = false;
        for arg in args {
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

        let status = Command::new(cmd)
            .args(&resolved_args)
            .current_dir(working_dir)
            .stdin(Stdio::inherit())
            .stdout(Stdio::inherit())
            .stderr(Stdio::inherit())
            .status()
            .with_context(|| format!("impossible de lancer le coach '{cmd}'"))?;

        match status.code() {
            Some(code) => Ok(code),
            None => bail!("le processus coach '{cmd}' a été interrompu par un signal"),
        }
    }
}
