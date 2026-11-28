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

pub fn assemble_ask_prompt(
    template: &str,
    session: &Session,
    lesson_content: &str,
    question: Option<&str>,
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

    out.push_str("\n---\n\n## Leçon enregistrée (`lesson.md`)\n\n");
    out.push_str(lesson_content.trim());
    out.push('\n');

    if let Some(q) = question.map(str::trim).filter(|q| !q.is_empty()) {
        out.push_str("\n---\n\n## Question initiale de l'apprenant\n\n");
        out.push_str(q);
        out.push('\n');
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

pub fn sanitize_latex_for_terminal(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    let mut active_fence: Option<(char, usize)> = None;

    for (idx, line) in input.split('\n').enumerate() {
        if idx > 0 {
            out.push('\n');
        }

        if let Some((fence_char, fence_len)) = active_fence {
            out.push_str(line);
            if is_closing_fence(line, fence_char, fence_len) {
                active_fence = None;
            }
            continue;
        }

        if let Some((fence_char, fence_len)) = parse_opening_fence(line) {
            active_fence = Some((fence_char, fence_len));
            out.push_str(line);
            continue;
        }

        sanitize_inline_line(line, &mut out);
    }

    out
}

fn parse_opening_fence(line: &str) -> Option<(char, usize)> {
    let trimmed = line.strip_prefix("   ").or_else(|| {
        line.strip_prefix("  ")
            .or_else(|| line.strip_prefix(' '))
            .or(Some(line))
    })?;
    let trimmed = trimmed.trim_start_matches(' ');
    let first = trimmed.chars().next()?;
    if first != '`' && first != '~' {
        return None;
    }
    let count = trimmed.chars().take_while(|&c| c == first).count();
    if count >= 3 {
        let rest = &trimmed[count * first.len_utf8()..];
        if first == '`' && rest.contains('`') {
            return None;
        }
        Some((first, count))
    } else {
        None
    }
}

fn is_closing_fence(line: &str, fence_char: char, min_len: usize) -> bool {
    let trimmed = line.trim();
    let count = trimmed.chars().take_while(|&c| c == fence_char).count();
    count >= min_len && count * fence_char.len_utf8() == trimmed.len()
}

fn sanitize_inline_line(line: &str, out: &mut String) {
    let bytes = line.as_bytes();
    let mut i = 0;
    let mut text_start = 0;

    while i < bytes.len() {
        if bytes[i] == b'`' {
            let tick_start = i;
            while i < bytes.len() && bytes[i] == b'`' {
                i += 1;
            }
            let tick_len = i - tick_start;

            if let Some(close_start) = find_closing_backticks(bytes, i, tick_len) {
                if tick_start > text_start {
                    out.push_str(&sanitize_latex_segment(&line[text_start..tick_start]));
                }
                let close_end = close_start + tick_len;
                out.push_str(&line[tick_start..close_end]);
                i = close_end;
                text_start = i;
            }
        } else {
            let ch_len = line[i..].chars().next().map_or(1, char::len_utf8);
            i += ch_len;
        }
    }

    if text_start < line.len() {
        out.push_str(&sanitize_latex_segment(&line[text_start..]));
    }
}

fn find_closing_backticks(bytes: &[u8], mut pos: usize, target_len: usize) -> Option<usize> {
    while pos < bytes.len() {
        if bytes[pos] == b'`' {
            let start = pos;
            while pos < bytes.len() && bytes[pos] == b'`' {
                pos += 1;
            }
            if pos - start == target_len {
                return Some(start);
            }
        } else {
            pos += 1;
        }
    }
    None
}

fn sanitize_latex_segment(segment: &str) -> String {
    let mut out = String::with_capacity(segment.len());
    let mut i = 0;

    while i < segment.len() {
        let rest = &segment[i..];

        if rest.starts_with("$$") {
            i += 2;
            continue;
        }
        if rest.starts_with('$') {
            i += 1;
            continue;
        }

        if let Some(after_slash) = rest.strip_prefix('\\') {
            if let Some(next_ch) = after_slash.chars().next() {
                match next_ch {
                    ',' | ';' | ':' | '!' => {
                        let prev_space = out.ends_with(' ');
                        let after_cmd = &after_slash[next_ch.len_utf8()..];
                        let next_space = after_cmd.starts_with(' ');
                        if !prev_space && !next_space && !out.is_empty() && !after_cmd.is_empty() {
                            out.push(' ');
                        } else if prev_space && next_space {
                            out.pop();
                        }
                        i += 1 + next_ch.len_utf8();
                        continue;
                    }
                    ' ' => {
                        if !out.ends_with(' ') {
                            out.push(' ');
                        }
                        i += 2;
                        continue;
                    }
                    '{' | '}' | '%' => {
                        out.push(next_ch);
                        i += 2;
                        continue;
                    }
                    c if c.is_ascii_alphabetic() => {
                        let cmd_len = after_slash
                            .chars()
                            .take_while(char::is_ascii_alphabetic)
                            .map(char::len_utf8)
                            .sum::<usize>();
                        let cmd = &after_slash[..cmd_len];
                        let after_cmd = &after_slash[cmd_len..];

                        if cmd == "frac" {
                            if let Some((num, rem1)) = extract_braced_arg(after_cmd) {
                                if let Some((den, rem2)) = extract_braced_arg(rem1) {
                                    let num_clean = sanitize_latex_segment(num);
                                    let den_clean = sanitize_latex_segment(den);
                                    out.push('(');
                                    out.push_str(num_clean.trim());
                                    out.push_str(") / (");
                                    out.push_str(den_clean.trim());
                                    out.push(')');
                                    i = segment.len() - rem2.len();
                                    continue;
                                }
                            }
                        } else if matches!(cmd, "text" | "mathrm" | "mathbf" | "operatorname") {
                            if let Some((inner, rem)) = extract_braced_arg(after_cmd) {
                                out.push_str(&sanitize_latex_segment(inner));
                                i = segment.len() - rem.len();
                                continue;
                            }
                        } else if cmd == "sqrt" {
                            if let Some((inner, rem)) = extract_braced_arg(after_cmd) {
                                out.push_str("√(");
                                out.push_str(sanitize_latex_segment(inner).trim());
                                out.push(')');
                                i = segment.len() - rem.len();
                                continue;
                            }
                            out.push('√');
                            i += 1 + cmd_len;
                            continue;
                        } else if cmd == "mathbb" {
                            if let Some((inner, rem)) = extract_braced_arg(after_cmd) {
                                let mapped = match inner.trim() {
                                    "N" => Some("ℕ"),
                                    "R" => Some("ℝ"),
                                    "Z" => Some("ℤ"),
                                    "Q" => Some("ℚ"),
                                    "C" => Some("ℂ"),
                                    _ => None,
                                };
                                if let Some(sym) = mapped {
                                    out.push_str(sym);
                                    i = segment.len() - rem.len();
                                    continue;
                                }
                            }
                        } else if let Some(sym) = map_latex_command(cmd) {
                            out.push_str(sym);
                            i += 1 + cmd_len;
                            continue;
                        }
                    }
                    _ => {}
                }
            }
        }

        if let Some((mapped, consumed)) = match_super_or_subscript(rest) {
            out.push_str(mapped);
            i += consumed;
            continue;
        }

        if let Some(ch) = rest.chars().next() {
            out.push(ch);
            i += ch.len_utf8();
        } else {
            break;
        }
    }

    out
}

fn extract_braced_arg(input: &str) -> Option<(&str, &str)> {
    let trimmed = input.trim_start_matches(' ');
    if !trimmed.starts_with('{') {
        return None;
    }

    let mut depth = 0usize;
    for (idx, ch) in trimmed.char_indices() {
        match ch {
            '{' => depth += 1,
            '}' => {
                depth = depth.saturating_sub(1);
                if depth == 0 {
                    return Some((&trimmed[1..idx], &trimmed[idx + 1..]));
                }
            }
            _ => {}
        }
    }
    None
}

fn match_super_or_subscript(rest: &str) -> Option<(&'static str, usize)> {
    const MAPPINGS: &[(&str, &str)] = &[
        ("^{2}", "²"),
        ("^2", "²"),
        ("^{3}", "³"),
        ("^3", "³"),
        ("^{n}", "ⁿ"),
        ("^n", "ⁿ"),
        ("_{0}", "₀"),
        ("_0", "₀"),
        ("_{1}", "₁"),
        ("_1", "₁"),
        ("_{2}", "₂"),
        ("_2", "₂"),
    ];

    for (pat, rep) in MAPPINGS {
        if rest.starts_with(pat) {
            return Some((rep, pat.len()));
        }
    }
    None
}

fn map_latex_command(cmd: &str) -> Option<&'static str> {
    match cmd {
        "Theta" => Some("Θ"),
        "theta" => Some("θ"),
        "Omega" => Some("Ω"),
        "omega" => Some("ω"),
        "Sigma" => Some("Σ"),
        "sigma" => Some("σ"),
        "Phi" => Some("Φ"),
        "phi" | "varphi" => Some("φ"),
        "alpha" => Some("α"),
        "beta" => Some("β"),
        "lambda" => Some("λ"),
        "Lambda" => Some("Λ"),
        "delta" => Some("δ"),
        "Delta" => Some("Δ"),
        "epsilon" | "varepsilon" => Some("ε"),
        "mu" => Some("μ"),
        "pi" => Some("π"),
        "iff" | "Longleftrightarrow" | "Leftrightarrow" => Some("⇔"),
        "implies" | "Rightarrow" => Some("⇒"),
        "to" | "rightarrow" => Some("→"),
        "le" | "leq" => Some("≤"),
        "ge" | "geq" => Some("≥"),
        "neq" | "ne" => Some("≠"),
        "approx" => Some("≈"),
        "in" => Some("∈"),
        "notin" => Some("∉"),
        "forall" => Some("∀"),
        "exists" => Some("∃"),
        "land" => Some("∧"),
        "lor" => Some("∨"),
        "neg" | "lnot" => Some("¬"),
        "cdot" => Some("·"),
        "times" => Some("×"),
        "pm" => Some("±"),
        "sum" => Some("∑"),
        "prod" => Some("∏"),
        "partial" => Some("∂"),
        "nabla" => Some("∇"),
        "infty" => Some("∞"),
        "log" => Some("log"),
        "left" | "right" => Some(""),
        "quad" => Some("  "),
        "qquad" => Some("    "),
        _ => None,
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

    #[test]
    fn assemble_ask_prompt_handles_optional_initial_question() {
        let session = sample_session();
        let lesson = "# Cours\n\nContenu de la leçon";

        let without_q = assemble_ask_prompt("# Ask Template", &session, lesson, None);
        assert!(without_q.contains("# Ask Template"));
        assert!(without_q.contains("s01_d01 — Big-O"));
        assert!(without_q.contains("Contenu de la leçon"));
        assert!(!without_q.contains("Question initiale de l'apprenant"));

        let empty_q = assemble_ask_prompt("# Ask Template", &session, lesson, Some("   "));
        assert!(!empty_q.contains("Question initiale de l'apprenant"));

        let with_q = assemble_ask_prompt(
            "# Ask Template",
            &session,
            lesson,
            Some("Pourquoi Θ(n log n) ?"),
        );
        assert!(with_q.contains("Question initiale de l'apprenant"));
        assert!(with_q.contains("Pourquoi Θ(n log n) ?"));
    }
}
