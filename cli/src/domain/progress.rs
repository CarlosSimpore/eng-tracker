use chrono::{DateTime, NaiveDate, Utc};
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};

use super::roadmap::{Pillar, Roadmap};

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct CompletedSession {
    pub session_id: String,
    pub completed_at: DateTime<Utc>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq, Eq)]
pub struct Progress {
    #[serde(default)]
    pub completed: Vec<CompletedSession>,
}

impl Progress {
    pub fn is_completed(&self, session_id: &str) -> bool {
        self.completed
            .iter()
            .any(|entry| entry.session_id == session_id)
    }

    pub fn mark_completed(&mut self, session_id: &str, completed_at: DateTime<Utc>) -> bool {
        if self.is_completed(session_id) {
            return false;
        }
        self.completed.push(CompletedSession {
            session_id: session_id.to_string(),
            completed_at,
        });
        true
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct PillarProgress {
    pub pillar: Pillar,
    pub completed: usize,
    pub total: usize,
}

impl PillarProgress {
    pub fn percentage(&self) -> Option<f64> {
        if self.total == 0 {
            None
        } else {
            Some((self.completed as f64 / self.total as f64) * 100.0)
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct StatusReport {
    pub program_title: String,
    pub completed_sessions: usize,
    pub total_sessions: usize,
    pub global_percentage: f64,
    pub pillars: Vec<PillarProgress>,
    pub current_streak: u32,
}

pub fn calculate_streak(dates: &[NaiveDate], today: NaiveDate) -> u32 {
    let day_set: HashSet<NaiveDate> = dates.iter().copied().collect();
    if day_set.is_empty() {
        return 0;
    }

    let mut cursor = if day_set.contains(&today) {
        today
    } else if let Some(yesterday) = today.pred_opt() {
        if day_set.contains(&yesterday) {
            yesterday
        } else {
            return 0;
        }
    } else {
        return 0;
    };

    let mut streak = 0;
    while day_set.contains(&cursor) {
        streak += 1;
        match cursor.pred_opt() {
            Some(prev) => cursor = prev,
            None => break,
        }
    }
    streak
}

pub fn compute_status(roadmap: &Roadmap, progress: &Progress, today: NaiveDate) -> StatusReport {
    let mut counts: HashMap<Pillar, (usize, usize)> = HashMap::new();
    for session in &roadmap.sessions {
        let entry = counts.entry(session.pillar).or_insert((0, 0));
        entry.1 += 1;
        if progress.is_completed(&session.id) {
            entry.0 += 1;
        }
    }

    let total_sessions = roadmap.sessions.len();
    let completed_sessions = roadmap
        .sessions
        .iter()
        .filter(|session| progress.is_completed(&session.id))
        .count();

    let global_percentage = if total_sessions == 0 {
        0.0
    } else {
        (completed_sessions as f64 / total_sessions as f64) * 100.0
    };

    let pillars = Pillar::ALL
        .iter()
        .map(|&pillar| {
            let (completed, total) = counts.get(&pillar).copied().unwrap_or((0, 0));
            PillarProgress {
                pillar,
                completed,
                total,
            }
        })
        .collect();

    let completion_dates: Vec<NaiveDate> = progress
        .completed
        .iter()
        .map(|item| item.completed_at.date_naive())
        .collect();

    let current_streak = calculate_streak(&completion_dates, today);

    StatusReport {
        program_title: roadmap.program.title.clone(),
        completed_sessions,
        total_sessions,
        global_percentage,
        pillars,
        current_streak,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::roadmap::{LabType, ProgramMeta, Session, VerificationSpec};
    use chrono::TimeZone;

    fn d(year: i32, month: u32, day: u32) -> NaiveDate {
        NaiveDate::from_ymd_opt(year, month, day).expect("valid test date")
    }

    #[test]
    fn calculate_streak_handles_today_yesterday_gaps_and_duplicates() {
        let today = d(2026, 11, 27);
        assert_eq!(calculate_streak(&[], today), 0);

        assert_eq!(calculate_streak(&[d(2026, 11, 27)], today), 1);

        // Alive if last completion was yesterday
        assert_eq!(
            calculate_streak(&[d(2026, 11, 26), d(2026, 11, 25)], today),
            2
        );

        // Multiple completions on the same day count once
        assert_eq!(
            calculate_streak(
                &[
                    d(2026, 11, 27),
                    d(2026, 11, 27),
                    d(2026, 11, 26),
                    d(2026, 11, 24)
                ],
                today
            ),
            2
        );

        // Broken if last completion was 2 days ago
        assert_eq!(calculate_streak(&[d(2026, 11, 25)], today), 0);
    }

    #[test]
    fn compute_status_aggregates_global_and_pillars() {
        let session = |id: &str, pillar: Pillar| Session {
            id: id.to_string(),
            week: 1,
            day: 1,
            pillar,
            lab_type: LabType::Rust,
            title: id.to_string(),
            objective: "obj".to_string(),
            key_concepts: vec![],
            validation_criteria: vec![],
            verification: VerificationSpec {
                deliverables: vec!["pseudocode.md".to_string()],
                min_non_template_lines: 5,
                test_command: None,
                commit_type: None,
            },
        };

        let roadmap = Roadmap {
            program: ProgramMeta {
                title: "Prog".to_string(),
                duration_weeks: 12,
            },
            phases: vec![],
            sessions: vec![
                session("s01_d01", Pillar::CsAlgo),
                session("s01_d02", Pillar::CsAlgo),
                session("s01_d03", Pillar::Math),
            ],
        };

        let mut progress = Progress::default();
        let ts = Utc.with_ymd_and_hms(2026, 11, 27, 10, 0, 0).unwrap();
        assert!(progress.mark_completed("s01_d01", ts));
        assert!(!progress.mark_completed("s01_d01", ts));

        let report = compute_status(&roadmap, &progress, d(2026, 11, 27));
        assert_eq!(report.completed_sessions, 1);
        assert_eq!(report.total_sessions, 3);
        assert!((report.global_percentage - 33.333_333).abs() < 0.01);
        assert_eq!(report.current_streak, 1);
        assert_eq!(report.pillars.len(), 6);

        let cs = report
            .pillars
            .iter()
            .find(|p| p.pillar == Pillar::CsAlgo)
            .expect("cs_algo present");
        assert_eq!((cs.completed, cs.total), (1, 2));
    }
}
