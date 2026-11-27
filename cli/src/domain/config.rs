use serde::{Deserialize, Serialize};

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
    #[serde(default)]
    pub args: Vec<String>,
    #[serde(default)]
    pub transport: PromptTransport,
}

impl Default for AppConfig {
    fn default() -> Self {
        Self {
            coach: CoachConfig {
                cmd: "agy".to_string(),
                args: vec!["-p".to_string()],
                transport: PromptTransport::Stdin,
            },
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn prompt_transport_defaults_to_stdin() {
        let raw = r#"
[coach]
cmd = "agy"
args = ["-p"]
"#;
        let cfg: AppConfig = toml::from_str(raw).expect("parse config");
        assert_eq!(cfg.coach.transport, PromptTransport::Stdin);
    }

    #[test]
    fn prompt_transport_parses_stdin_and_arg() {
        let raw_stdin = r#"
[coach]
cmd = "agy"
args = ["-p"]
transport = "stdin"
"#;
        let cfg_stdin: AppConfig = toml::from_str(raw_stdin).expect("parse stdin config");
        assert_eq!(cfg_stdin.coach.transport, PromptTransport::Stdin);

        let raw_arg = r#"
[coach]
cmd = "agy"
args = ["-i"]
transport = "arg"
"#;
        let cfg_arg: AppConfig = toml::from_str(raw_arg).expect("parse arg config");
        assert_eq!(cfg_arg.coach.transport, PromptTransport::Arg);
        assert_eq!(cfg_arg.coach.args, vec!["-i"]);

        let serialized = toml::to_string(&cfg_arg).expect("serialize config");
        assert!(serialized.contains("transport = \"arg\""));
    }
}
