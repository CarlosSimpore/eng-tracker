use std::io::{self, IsTerminal};
use termimad::MadSkin;

pub fn should_render_markdown(raw: bool) -> bool {
    !raw && io::stdout().is_terminal()
}

pub fn render_markdown(markdown: &str) {
    let skin = MadSkin::default();
    skin.print_text(markdown);
}
