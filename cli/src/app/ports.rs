use anyhow::Result;
use std::path::{Path, PathBuf};

use crate::domain::coach::{CoachMode, SourceFile};
use crate::domain::config::{AppConfig, CoachConfig};
use crate::domain::progress::Progress;
use crate::domain::roadmap::{Roadmap, Session};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ScaffoldOutcome {
    pub lab_dir: PathBuf,
    pub created_files: Vec<PathBuf>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CommandOutput {
    pub success: bool,
    pub exit_code: Option<i32>,
    pub stdout: String,
    pub stderr: String,
}

pub trait WorkspaceRepo {
    fn root_dir(&self) -> &Path;
    fn load_config(&self) -> Result<AppConfig>;
    fn load_roadmap(&self) -> Result<Roadmap>;
    fn load_progress(&self) -> Result<Progress>;
    fn save_progress(&self, progress: &Progress) -> Result<()>;
    fn lab_dir(&self, session_id: &str) -> PathBuf;
    fn ensure_lab_scaffold(&self, session: &Session) -> Result<ScaffoldOutcome>;
    fn deliverable_template(&self, session: &Session, rel_path: &str) -> Result<String>;
    fn read_lab_file(&self, session_id: &str, rel_path: &str) -> Result<Option<String>>;
    fn read_lesson(&self, session_id: &str) -> Result<Option<String>>;
    fn save_lesson(&self, session_id: &str, content: &str) -> Result<PathBuf>;
    fn collect_lab_sources(&self, session_id: &str) -> Result<Vec<SourceFile>>;
    fn read_prompt_template(&self, mode: CoachMode) -> Result<String>;
    fn read_ask_template(&self) -> Result<String>;
    fn append_journal_entry(&self, week: u32, entry: &str) -> Result<PathBuf>;
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CoachRunResult {
    pub exit_code: i32,
    pub stdout: Option<String>,
}

pub trait CommandRunner {
    fn run_in_dir(&self, cmd: &[String], working_dir: &Path) -> Result<CommandOutput>;
    fn run_coach(
        &self,
        coach: &CoachConfig,
        prompt: &str,
        working_dir: &Path,
        interactive: bool,
        capture_stdout: bool,
    ) -> Result<CoachRunResult>;
}
