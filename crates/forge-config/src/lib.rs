//! Load a ForgeLauncher catalog from TOML.
//!
//! Does not scan the filesystem for executables and does not run commands.

use std::fmt;
use std::path::Path;

use forge_core::{catalog_from_commands, Catalog, CommandInput};
use serde::Deserialize;

/// Why a config file could not become a catalog.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ConfigError {
    Io { path: String, message: String },
    Parse { message: String },
    Invalid { message: String },
}

impl fmt::Display for ConfigError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            ConfigError::Io { path, message } => {
                write!(f, "Failed to read config \"{path}\": {message}")
            }
            ConfigError::Parse { message } => write!(f, "Failed to parse config: {message}"),
            ConfigError::Invalid { message } => f.write_str(message),
        }
    }
}

impl std::error::Error for ConfigError {}

#[derive(Debug, Deserialize)]
struct ConfigToml {
    #[serde(default)]
    schema_version: Option<u32>,
    #[serde(default)]
    commands: Vec<CommandToml>,
}

#[derive(Debug, Deserialize)]
struct CommandToml {
    #[serde(default)]
    id: String,
    #[serde(default)]
    name: String,
    #[serde(default)]
    keywords: Vec<String>,
    #[serde(default)]
    kind: String,
    #[serde(default)]
    program: Option<String>,
    #[serde(default)]
    args: Vec<String>,
    #[serde(default)]
    target: Option<String>,
    #[serde(default)]
    working_directory: Option<String>,
}

impl CommandToml {
    fn into_input(self) -> CommandInput {
        CommandInput {
            id: self.id,
            name: self.name,
            keywords: self.keywords,
            kind: self.kind,
            program: self.program,
            args: self.args,
            target: self.target,
            working_directory: self.working_directory,
        }
    }
}

/// Parse TOML text into a validated catalog.
pub fn load_catalog_str(input: &str) -> Result<Catalog, ConfigError> {
    let parsed: ConfigToml = toml::from_str(input).map_err(|err| ConfigError::Parse {
        message: err.to_string(),
    })?;
    let schema_version = parsed.schema_version.ok_or_else(|| ConfigError::Invalid {
        message: "Missing schema_version; expected schema_version = 1.".to_string(),
    })?;
    let commands: Vec<CommandInput> = parsed
        .commands
        .into_iter()
        .map(CommandToml::into_input)
        .collect();
    catalog_from_commands(schema_version, &commands).map_err(|err| ConfigError::Invalid {
        message: err.to_string(),
    })
}

/// Read one TOML file and parse it. Does not search neighboring paths.
pub fn load_catalog_path(path: &Path) -> Result<Catalog, ConfigError> {
    let input = std::fs::read_to_string(path).map_err(|err| ConfigError::Io {
        path: path.display().to_string(),
        message: err.to_string(),
    })?;
    load_catalog_str(&input)
}

#[cfg(test)]
mod tests {
    use super::*;
    use forge_core::{catalog_from_commands, rank, ActionKind, CommandInput, PRIMARY_ACTION_ID};
    use std::path::PathBuf;

    fn example_path() -> PathBuf {
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../config/example.toml")
    }

    fn invalid_message(toml: &str) -> String {
        match load_catalog_str(toml) {
            Err(ConfigError::Invalid { message }) => message,
            Err(other) => panic!("expected invalid config, got {other:?}"),
            Ok(_) => panic!("expected invalid config, but it parsed"),
        }
    }

    #[test]
    fn parses_checked_in_example() {
        let path = example_path();
        let text = std::fs::read_to_string(&path).unwrap();
        let from_path = load_catalog_path(&path).unwrap();
        let from_str = load_catalog_str(&text).unwrap();
        assert_eq!(from_path, from_str);

        let catalog = from_path;
        assert_eq!(catalog.schema_version, 1);
        assert_eq!(
            catalog
                .items
                .iter()
                .map(|item| item.id.as_str())
                .collect::<Vec<_>>(),
            vec!["powershell", "github", "code-repo"]
        );

        let powershell = catalog.find_item("powershell").unwrap();
        assert_eq!(powershell.title, "PowerShell 7");
        assert_eq!(powershell.subtitle, "pwsh.exe");
        assert_eq!(powershell.source_id, "config");
        assert_eq!(
            powershell.tags,
            vec!["pwsh".to_string(), "terminal".to_string()]
        );
        let action = catalog.primary_action("powershell").unwrap();
        assert_eq!(action.id, PRIMARY_ACTION_ID);
        assert_eq!(action.label, "Open");
        assert_eq!(
            action.kind,
            ActionKind::Process {
                program: "pwsh.exe".into(),
                args: Vec::new(),
                working_directory: None,
            }
        );

        let github = catalog.find_item("github").unwrap();
        assert_eq!(github.title, "GitHub");
        assert_eq!(github.subtitle, "https://github.com/");
        assert_eq!(github.tags, vec!["git".to_string(), "web".to_string()]);
        assert!(matches!(
            &catalog.primary_action("github").unwrap().kind,
            ActionKind::Url { target } if target == "https://github.com/"
        ));

        let code = catalog.find_item("code-repo").unwrap();
        assert_eq!(code.title, "Open repository in VS Code");
        assert_eq!(code.subtitle, "code.cmd");
        assert_eq!(code.tags, vec!["repo".to_string(), "code".to_string()]);
        match &catalog.primary_action("code-repo").unwrap().kind {
            ActionKind::Process {
                program,
                args,
                working_directory,
            } => {
                assert_eq!(program, "code.cmd");
                assert_eq!(
                    args.as_slice(),
                    ["C:\\Users\\jreis\\code\\registrations-web"]
                );
                assert_eq!(working_directory, &None);
                assert!(!code.subtitle.contains("registrations"));
            }
            other => panic!("expected process, got {other:?}"),
        }

        assert_eq!(
            rank("", &catalog.items)
                .into_iter()
                .map(|item| item.id.as_str())
                .collect::<Vec<_>>(),
            vec!["github", "code-repo", "powershell"]
        );
    }

    #[test]
    fn maps_validation_failures_to_invalid() {
        let cases = [
            (
                r#"
                schema_version = 2

                [[commands]]
                id = "ok"
                name = "Ok"
                kind = "process"
                program = "ok.exe"
                "#,
                vec![CommandInput {
                    id: "ok".into(),
                    name: "Ok".into(),
                    keywords: Vec::new(),
                    kind: "process".into(),
                    program: Some("ok.exe".into()),
                    args: Vec::new(),
                    target: None,
                    working_directory: None,
                }],
                2,
            ),
            (
                r#"
                schema_version = 1

                [[commands]]
                id = "same"
                name = "One"
                kind = "process"
                program = "one.exe"

                [[commands]]
                id = "same"
                name = "Two"
                kind = "process"
                program = "two.exe"
                "#,
                vec![
                    CommandInput {
                        id: "same".into(),
                        name: "One".into(),
                        keywords: Vec::new(),
                        kind: "process".into(),
                        program: Some("one.exe".into()),
                        args: Vec::new(),
                        target: None,
                        working_directory: None,
                    },
                    CommandInput {
                        id: "same".into(),
                        name: "Two".into(),
                        keywords: Vec::new(),
                        kind: "process".into(),
                        program: Some("two.exe".into()),
                        args: Vec::new(),
                        target: None,
                        working_directory: None,
                    },
                ],
                1,
            ),
            (
                r#"
                schema_version = 1

                [[commands]]
                id = "sh"
                name = "Shell"
                kind = "shell"
                program = "pwsh.exe"
                "#,
                vec![CommandInput {
                    id: "sh".into(),
                    name: "Shell".into(),
                    keywords: Vec::new(),
                    kind: "shell".into(),
                    program: Some("pwsh.exe".into()),
                    args: Vec::new(),
                    target: None,
                    working_directory: None,
                }],
                1,
            ),
            (
                r#"
                schema_version = 1

                [[commands]]
                id = "web"
                name = "Web"
                kind = "url"
                target = "notaurl"
                "#,
                vec![CommandInput {
                    id: "web".into(),
                    name: "Web".into(),
                    keywords: Vec::new(),
                    kind: "url".into(),
                    program: None,
                    args: Vec::new(),
                    target: Some("notaurl".into()),
                    working_directory: None,
                }],
                1,
            ),
            (
                r#"
                schema_version = 1

                [[commands]]
                id = "blank"
                name = "Blank"
                kind = "process"
                program = ""
                "#,
                vec![CommandInput {
                    id: "blank".into(),
                    name: "Blank".into(),
                    keywords: Vec::new(),
                    kind: "process".into(),
                    program: Some(String::new()),
                    args: Vec::new(),
                    target: None,
                    working_directory: None,
                }],
                1,
            ),
        ];

        for (toml, commands, schema_version) in cases {
            let expected = catalog_from_commands(schema_version, &commands)
                .unwrap_err()
                .to_string();
            assert_eq!(invalid_message(toml), expected);
        }
    }

    #[test]
    fn rejects_ftp_url_and_omitted_program() {
        let ftp = invalid_message(
            r#"
            schema_version = 1

            [[commands]]
            id = "files"
            name = "Files"
            kind = "url"
            target = "ftp://example.com/drop"
            "#,
        );
        assert!(ftp.contains("files"));
        assert!(ftp.contains("ftp://example.com/drop"));

        let omitted = invalid_message(
            r#"
            schema_version = 1

            [[commands]]
            id = "blank"
            name = "Blank"
            kind = "process"
            "#,
        );
        assert!(omitted.contains("blank"));
        assert!(omitted.contains("program"));
    }

    #[test]
    fn missing_schema_version_is_invalid() {
        let message = invalid_message(
            r#"
            [[commands]]
            id = "ok"
            name = "Ok"
            kind = "process"
            program = "ok.exe"
            "#,
        );
        assert!(message.contains("schema_version"));
    }

    #[test]
    fn malformed_toml_is_a_parse_error() {
        let err = load_catalog_str("schema_version = [").unwrap_err();
        assert!(matches!(err, ConfigError::Parse { .. }), "{err:?}");
    }

    #[test]
    fn missing_file_is_an_io_error() {
        let path = Path::new("/tmp/forge-launcher-missing-config-does-not-exist.toml");
        let err = load_catalog_path(path).unwrap_err();
        match err {
            ConfigError::Io { path, message } => {
                assert!(path.contains("forge-launcher-missing-config-does-not-exist.toml"));
                assert!(!message.is_empty());
            }
            other => panic!("expected io error, got {other:?}"),
        }
    }

    #[test]
    fn does_not_require_directory_or_program_to_exist() {
        let catalog = load_catalog_str(
            r#"
            schema_version = 1

            [[commands]]
            id = "missing-dir"
            name = "Missing directory"
            kind = "directory"
            target = "/this/forge/path/does/not/exist"

            [[commands]]
            id = "missing-bin"
            name = "Missing program"
            kind = "process"
            program = "definitely-not-a-real-binary-forge"
            args = ["--version"]
            "#,
        )
        .unwrap();
        assert_eq!(
            catalog.find_item("missing-dir").unwrap().subtitle,
            "/this/forge/path/does/not/exist"
        );
        match &catalog.primary_action("missing-bin").unwrap().kind {
            ActionKind::Process {
                program,
                args,
                working_directory,
            } => {
                assert_eq!(program, "definitely-not-a-real-binary-forge");
                assert_eq!(args, &vec!["--version".to_string()]);
                assert_eq!(working_directory, &None);
            }
            other => panic!("expected process, got {other:?}"),
        }
    }
}
