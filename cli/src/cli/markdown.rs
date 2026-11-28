use std::io::{self, IsTerminal};
use termimad::crossterm::style::{Attribute, Color};
use termimad::{gray, Alignment, CompoundStyle, FmtText, MadSkin, StyledChar};

pub use crate::domain::coach::sanitize_latex_for_terminal;

const MAX_RENDER_WIDTH: usize = 100;

pub fn should_render_markdown(raw: bool) -> bool {
    !raw && io::stdout().is_terminal()
}

pub fn format_markdown_ansi(markdown: &str) -> String {
    let cleaned = sanitize_latex_for_terminal(markdown);
    let skin = build_dark_skin();
    let (cols, _) = termimad::terminal_size();
    let width = if cols == 0 {
        MAX_RENDER_WIDTH
    } else {
        usize::from(cols).min(MAX_RENDER_WIDTH)
    };
    let formatted = FmtText::from(&skin, &cleaned, Some(width));
    format!("{formatted}")
}

pub fn render_markdown(markdown: &str) {
    println!("{}", format_markdown_ansi(markdown));
}

fn build_dark_skin() -> MadSkin {
    let mut skin = MadSkin::default_dark();

    skin.headers[0].set_fg(Color::Cyan);
    skin.headers[0].add_attr(Attribute::Bold);
    skin.headers[0].align = Alignment::Left;

    skin.headers[1].set_fg(Color::Yellow);
    skin.headers[1].add_attr(Attribute::Bold);

    skin.headers[2].set_fg(Color::Green);
    skin.headers[2].add_attr(Attribute::Bold);

    skin.code_block.set_fgbg(gray(21), gray(3));
    skin.code_block.left_margin = 2;
    skin.code_block.right_margin = 2;

    skin.inline_code = CompoundStyle::new(Some(Color::Yellow), Some(gray(4)), Default::default());
    skin.quote_mark = StyledChar::new(
        CompoundStyle::new(Some(Color::Cyan), None, Attribute::Bold.into()),
        '▐',
    );
    skin.bullet = StyledChar::from_fg_char(Color::Cyan, '•');
    skin.horizontal_rule = StyledChar::from_fg_char(gray(8), '─');

    skin
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn converts_common_latex_expressions_to_unicode() {
        let input = "Complexité : $$\\Theta(n \\log n)$$ \\iff \\forall n \\ge n_0, R(n) = \\frac{T(2n)}{T(n)} \\in \\mathbb{R}, x^2 + y^3.";
        let cleaned = sanitize_latex_for_terminal(input);
        assert_eq!(
            cleaned,
            "Complexité : Θ(n log n) ⇔ ∀ n ≥ n₀, R(n) = (T(2n)) / (T(n)) ∈ ℝ, x² + y³."
        );
    }

    #[test]
    fn converts_log2_text_sqrt_and_latex_spacing() {
        let input = "$\\log_2(n) \\, + \\; \\sqrt{n} \\text{ étapes} \\neq \\infty$";
        let cleaned = sanitize_latex_for_terminal(input);
        assert_eq!(cleaned, "log₂(n) + √(n)  étapes ≠ ∞");
    }

    #[test]
    fn preserves_fenced_code_blocks_and_inline_code_verbatim() {
        let input = "\
Avant `$HOME` et `\\n` et `\\Theta(n)`.

```bash
echo \"$HOME\"
printf '\\n\\Theta\\frac{a}{b}'
```

Après : $\\Theta(n \\log n)$ et $\\alpha \\le \\beta$.";

        let cleaned = sanitize_latex_for_terminal(input);
        assert!(cleaned.contains("Avant `$HOME` et `\\n` et `\\Theta(n)`."));
        assert!(cleaned.contains("echo \"$HOME\""));
        assert!(cleaned.contains("printf '\\n\\Theta\\frac{a}{b}'"));
        assert!(cleaned.contains("Après : Θ(n log n) et α ≤ β."));
    }
}
