use std::fmt::Write as _;

use super::roadmap::Session;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CoachMode {
    Socratic,
    ReviewSolid,
    BreakDesign,
}

impl CoachMode {
    pub fn template_filename(self) -> &'static str {
        match self {
            Self::Socratic => "socratic.md",
            Self::ReviewSolid => "review_solid.md",
            Self::BreakDesign => "break_design.md",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Socratic => "socratic",
            Self::ReviewSolid => "review_solid",
            Self::BreakDesign => "break_design",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SourceFile {
    pub relative_path: String,
    pub content: String,
}

pub fn assemble_coach_prompt(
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
