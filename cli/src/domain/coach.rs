use serde::{Deserialize, Serialize};
use std::fmt::Write as _;

use super::roadmap::Session;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CoachMode {
    Lesson,
    Quiz,
    Socratic,
    ReviewSolid,
    BreakDesign,
}

impl CoachMode {
    pub fn template_filename(self) -> &'static str {
        match self {
            Self::Lesson => "lesson.md",
            Self::Quiz => "quiz.md",
            Self::Socratic => "socratic.md",
            Self::ReviewSolid => "review_solid.md",
            Self::BreakDesign => "break_design.md",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Lesson => "lesson",
            Self::Quiz => "quiz",
            Self::Socratic => "socratic",
            Self::ReviewSolid => "review_solid",
            Self::BreakDesign => "break_design",
        }
    }

    pub fn includes_lab_context(self) -> bool {
        match self {
            Self::Lesson | Self::Quiz => false,
            Self::Socratic | Self::ReviewSolid | Self::BreakDesign => true,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SourceFile {
    pub relative_path: String,
    pub content: String,
}

pub fn assemble_coach_prompt(
    mode: CoachMode,
    template: &str,
    session: &Session,
    pseudocode: Option<&str>,
    sources: &[SourceFile],
) -> String {
    let mut out = String::new();
    out.push_str(template.trim());
    out.push_str("\n\n---\n\n");

    let _ = writeln!(
        out,
        "## Session courante : {} — {}",
        session.id, session.title
    );
    let _ = writeln!(out, "- **Semaine** : {}", session.week);
    let _ = writeln!(out, "- **Pilier** : {}", session.pillar);
    let _ = writeln!(out, "- **Type de lab** : {}", session.lab_type);
    let _ = writeln!(out, "- **Objectif** : {}", session.objective);

    out.push_str("\n### Notions clés\n");
    for concept in &session.key_concepts {
        let _ = writeln!(out, "- {concept}");
    }

    out.push_str("\n### Critères de validation\n");
    for criterion in &session.validation_criteria {
        let _ = writeln!(out, "- {criterion}");
    }

    if !mode.includes_lab_context() {
        return out;
    }

    out.push_str("\n---\n\n## Contenu de `pseudocode.md`\n\n");
    match pseudocode {
        Some(content) => {
            out.push_str("```markdown\n");
            out.push_str(content.trim_end());
            out.push_str("\n```\n");
        }
        None => {
            out.push_str("_Aucun fichier `pseudocode.md` trouvé pour cette session._\n");
        }
    }

    out.push_str("\n---\n\n## Fichiers du lab\n\n");
    if sources.is_empty() {
        out.push_str("_Aucun fichier source trouvé dans le dossier du lab._\n");
    } else {
        for file in sources {
            let lang = fence_lang(&file.relative_path);
            let _ = writeln!(out, "### `{}`\n", file.relative_path);
            let _ = writeln!(out, "```{lang}");
            out.push_str(file.content.trim_end());
            out.push_str("\n```\n\n");
        }
    }

    out
}

fn fence_lang(path: &str) -> &'static str {
    if path.ends_with(".rs") {
        "rust"
    } else if path.ends_with(".py") {
        "python"
    } else if path.ends_with(".toml") {
        "toml"
    } else if path.ends_with(".md") {
        "markdown"
    } else {
        ""
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::roadmap::{LabType, Pillar, VerificationSpec};

    fn sample_session() -> Session {
        Session {
            id: "s01_d01".to_string(),
            week: 1,
            day: 1,
            pillar: Pillar::CsAlgo,
            lab_type: LabType::Rust,
            title: "Big-O".to_string(),
            objective: "Maîtriser Big-O".to_string(),
            key_concepts: vec!["Notation Big-O".to_string()],
            validation_criteria: vec!["Tests passent".to_string()],
            verification: VerificationSpec {
                deliverables: vec!["pseudocode.md".to_string()],
                min_non_template_lines: 5,
                test_command: None,
                commit_type: None,
            },
        }
    }

    #[test]
    fn lesson_and_quiz_omit_lab_context() {
        let session = sample_session();
        let sources = vec![SourceFile {
            relative_path: "src/lib.rs".to_string(),
            content: "pub fn secret() {}".to_string(),
        }];

        for mode in [CoachMode::Lesson, CoachMode::Quiz] {
            let prompt =
                assemble_coach_prompt(mode, "# Template", &session, Some("my pseudo"), &sources);
            assert!(prompt.contains("Maîtriser Big-O"));
            assert!(prompt.contains("Notation Big-O"));
            assert!(!prompt.contains("my pseudo"));
            assert!(!prompt.contains("src/lib.rs"));
            assert!(!prompt.contains("pub fn secret()"));
        }
    }

    #[test]
    fn review_modes_include_lab_context() {
        let session = sample_session();
        let sources = vec![SourceFile {
            relative_path: "src/lib.rs".to_string(),
            content: "pub fn solve() {}".to_string(),
        }];

        for mode in [
            CoachMode::Socratic,
            CoachMode::ReviewSolid,
            CoachMode::BreakDesign,
        ] {
            let prompt =
                assemble_coach_prompt(mode, "# Template", &session, Some("my pseudo"), &sources);
            assert!(prompt.contains("my pseudo"));
            assert!(prompt.contains("src/lib.rs"));
            assert!(prompt.contains("pub fn solve()"));
        }
    }
}
