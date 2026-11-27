use anyhow::Result;
use chrono::{Local, NaiveDate};

use crate::app::ports::WorkspaceRepo;
use crate::domain::progress::{compute_status, StatusReport};

pub fn execute_status(repo: &dyn WorkspaceRepo) -> Result<StatusReport> {
    execute_status_on(repo, Local::now().date_naive())
}

pub fn execute_status_on(repo: &dyn WorkspaceRepo, today: NaiveDate) -> Result<StatusReport> {
    let roadmap = repo.load_roadmap()?;
    let progress = repo.load_progress()?;
    Ok(compute_status(&roadmap, &progress, today))
}
