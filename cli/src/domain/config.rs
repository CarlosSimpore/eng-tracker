use serde::{Deserialize, Serialize};

use super::coach::CoachMode;

#[derive(Debug, Clone, Copy, Default, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum PromptTransport {
    #[default]
    Stdin,
    Arg,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct AppConfig {
    pub coach: CoachConfig,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct CoachConfig {
    pub cmd: String,
    #[serde(default = "default_print_args")]
    pub print_args: Vec<String>,
    #[serde(default = "default_interactive_args")]
    pub interactive_args: Vec<String>,
    #[serde(default = "default_interactive_modes")]
    pub interactive_modes: Vec<CoachMode>,
    #[serde(default)]
    pub transport: PromptTransport,
}

impl CoachConfig {
    pub fn is_interactive_mode(&self, mode: CoachMode, override_flag: Option<bool>) -> bool {
        override_flag.unwrap_or_else(|| self.interactive_modes.contains(&mode))
    }

    pub fn active_args(&self, interactive: bool) -> &[String] {
        if interactive {
            &self.interactive_args
        } else {
            &self.print_args
        }
    }
}

fn default_print_args() -> Vec<String> {
    vec!["-p".to_string()]
}

fn default_interactive_args() -> Vec<String> {
    vec!["-i".to_string()]
}

fn default_interactive_modes() -> Vec<CoachMode> {
    vec![CoachMode::Quiz]
}

impl Default for AppConfig {
    fn default() -> Self {
        Self {
            coach: CoachConfig {
                cmd: "agy".to_string(),
                print_args: default_print_args(),
                interactive_args: default_interactive_args(),
                interactive_modes: default_interactive_modes(),
                transport: PromptTransport::Stdin,
            },
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn coach_config_uses_sensible_defaults_when_fields_omitted() {
        let raw = r#"
[coach]
cmd = "agy"
"#;
        let cfg: AppConfig = toml::from_str(raw).expect("parse minimal config");
        assert_eq!(cfg.coach.print_args, vec!["-p"]);
        assert_eq!(cfg.coach.interactive_args, vec!["-i"]);
        assert_eq!(cfg.coach.interactive_modes, vec![CoachMode::Quiz]);
        assert_eq!(cfg.coach.transport, PromptTransport::Stdin);
    }

    #[test]
    fn coach_config_resolves_interactive_mode_and_override() {
        let cfg = AppConfig::default().coach;
        assert!(cfg.is_interactive_mode(CoachMode::Quiz, None));
        assert!(!cfg.is_interactive_mode(CoachMode::Lesson, None));
        assert!(cfg.is_interactive_mode(CoachMode::Lesson, Some(true)));
        assert!(!cfg.is_interactive_mode(CoachMode::Quiz, Some(false)));

        assert_eq!(cfg.active_args(false), &["-p"]);
        assert_eq!(cfg.active_args(true), &["-i"]);
    }

    #[test]
    fn prompt_transport_parses_stdin_and_arg() {
        let raw_arg = r#"
[coach]
cmd = "agy"
print_args = ["--model", "gemini-pro-orchestrator-neon", "-p"]
interactive_args = ["--model", "gemini-pro-orchestrator-neon", "-i"]
interactive_modes = ["quiz", "socratic"]
transport = "arg"
"#;
        let cfg_arg: AppConfig = toml::from_str(raw_arg).expect("parse arg config");
        assert_eq!(cfg_arg.coach.transport, PromptTransport::Arg);
        assert_eq!(
            cfg_arg.coach.interactive_modes,
            vec![CoachMode::Quiz, CoachMode::Socratic]
        );
    }
}
