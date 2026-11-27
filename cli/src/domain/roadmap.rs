use serde::Deserialize;
use std::collections::HashSet;
use std::fmt;

use super::progress::Progress;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Pillar {
    CsAlgo,
    Math,
    AiEngineering,
    Architecture,
    FullstackIot,
    ProductBranding,
}

impl Pillar {
    pub const ALL: [Self; 6] = [
        Self::CsAlgo,
        Self::Math,
        Self::AiEngineering,
        Self::Architecture,
        Self::FullstackIot,
        Self::ProductBranding,
    ];

    pub fn as_str(self) -> &'static str {
        match self {
            Self::CsAlgo => "cs_algo",
            Self::Math => "math",
            Self::AiEngineering => "ai_engineering",
            Self::Architecture => "architecture",
            Self::FullstackIot => "fullstack_iot",
            Self::ProductBranding => "product_branding",
        }
    }
}

impl fmt::Display for Pillar {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum LabType {
    Rust,
    Python,
    Markdown,
}

impl fmt::Display for LabType {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let label = match self {
            Self::Rust => "rust",
            Self::Python => "python",
            Self::Markdown => "markdown",
        };
        f.write_str(label)
    }
}

#[derive(Debug, Clone, Deserialize, PartialEq, Eq)]
pub struct ProgramMeta {
    pub title: String,
    pub duration_weeks: u32,
}

#[derive(Debug, Clone, Deserialize, PartialEq, Eq)]
pub struct Phase {
    pub id: String,
    pub name: String,
    pub weeks: Vec<u32>,
    pub pillars: Vec<Pillar>,
    pub focus: String,
}

#[derive(Debug, Clone, Deserialize, PartialEq, Eq)]
pub struct VerificationSpec {
    pub deliverables: Vec<String>,
    pub min_non_template_lines: usize,
    #[serde(default)]
    pub test_command: Option<Vec<String>>,
    #[serde(default)]
    pub commit_type: Option<String>,
}

#[derive(Debug, Clone, Deserialize, PartialEq, Eq)]
pub struct Session {
    pub id: String,
    pub week: u32,
    pub day: u32,
    pub pillar: Pillar,
    pub lab_type: LabType,
    pub title: String,
    pub objective: String,
    pub key_concepts: Vec<String>,
    pub validation_criteria: Vec<String>,
    pub verification: VerificationSpec,
}

#[derive(Debug, Clone, Deserialize, PartialEq, Eq)]
pub struct Roadmap {
    pub program: ProgramMeta,
    #[serde(default)]
    pub phases: Vec<Phase>,
    pub sessions: Vec<Session>,
}

impl Roadmap {
    pub fn next_unvalidated<'a>(&'a self, progress: &Progress) -> Option<&'a Session> {
        self.sessions
            .iter()
            .find(|session| !progress.is_completed(&session.id))
    }

    pub fn find_session<'a>(&'a self, id: &str) -> Option<&'a Session> {
        self.sessions.iter().find(|session| session.id == id)
    }
}

pub fn count_non_template_lines(content: &str, template: &str) -> usize {
    let template_lines: HashSet<&str> = template
        .lines()
        .map(str::trim)
        .filter(|line| !line.is_empty())
        .collect();

    content
        .lines()
        .map(str::trim)
        .filter(|line| {
            !line.is_empty()
                && !line.starts_with('#')
                && !line.starts_with("<!--")
                && !line.ends_with("-->")
                && *line != "---"
                && !template_lines.contains(line)
        })
        .count()
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::Utc;

    fn sample_session(id: &str, pillar: Pillar, lab_type: LabType) -> Session {
        Session {
            id: id.to_string(),
            week: 1,
            day: 1,
            pillar,
            lab_type,
            title: format!("Title {id}"),
            objective: "Objective".to_string(),
            key_concepts: vec!["c1".to_string()],
            validation_criteria: vec!["v1".to_string()],
            verification: VerificationSpec {
                deliverables: vec!["pseudocode.md".to_string()],
                min_non_template_lines: 3,
                test_command: None,
                commit_type: Some("feat".to_string()),
            },
        }
    }

    #[test]
    fn next_unvalidated_skips_completed_sessions() {
        let roadmap = Roadmap {
            program: ProgramMeta {
                title: "Test".to_string(),
                duration_weeks: 12,
            },
            phases: vec![],
            sessions: vec![
                sample_session("s01_d01", Pillar::CsAlgo, LabType::Rust),
                sample_session("s01_d02", Pillar::Math, LabType::Python),
            ],
        };

        let mut progress = Progress::default();
        assert_eq!(
            roadmap.next_unvalidated(&progress).map(|s| s.id.as_str()),
            Some("s01_d01")
        );

        progress.mark_completed("s01_d01", Utc::now());
        assert_eq!(
            roadmap.next_unvalidated(&progress).map(|s| s.id.as_str()),
            Some("s01_d02")
        );

        progress.mark_completed("s01_d02", Utc::now());
        assert!(roadmap.next_unvalidated(&progress).is_none());
    }

    #[test]
    fn count_non_template_lines_ignores_boilerplate_and_headings() {
        let template = "# s01_d01\n\n## Problème\n<!-- note -->\n\n## Pseudo-code\n---\n";
        assert_eq!(count_non_template_lines(template, template), 0);

        let filled = format!(
            "{template}\nEntrée: tableau trié\nSortie: index ou None\nInvariant: lo <= hi\n"
        );
        assert_eq!(count_non_template_lines(&filled, template), 3);
    }
}
