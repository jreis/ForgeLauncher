//! Domain models, validation, and deterministic ranking.
//!
//! This crate does not read the filesystem and does not execute commands.

mod rank;
mod validate;

pub use rank::rank;
pub use validate::catalog_from_commands;

/// Schema version accepted by [`catalog_from_commands`].
pub const SUPPORTED_SCHEMA_VERSION: u32 = 1;

/// Id of the action created for each configured command.
pub const PRIMARY_ACTION_ID: &str = "run";

/// One searchable entry in a catalog.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Item {
    pub id: String,
    pub title: String,
    pub subtitle: String,
    pub source_id: String,
    pub tags: Vec<String>,
    pub actions: Vec<Action>,
}

/// Something the user can do with an [`Item`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Action {
    pub id: String,
    pub label: String,
    pub kind: ActionKind,
}

/// How an action is carried out. There is no shell kind.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ActionKind {
    Process {
        program: String,
        args: Vec<String>,
        working_directory: Option<String>,
    },
    Url {
        target: String,
    },
    Directory {
        path: String,
    },
}

/// A request to run one action of one item.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ExecutionRequest {
    pub item_id: String,
    pub action_id: String,
    pub user_arguments: Vec<String>,
}

/// Outcome of an execution attempt.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ExecutionResult {
    pub success: bool,
    pub message: String,
    pub diagnostic_code: Option<String>,
}

impl ExecutionResult {
    pub fn success(message: impl Into<String>) -> Self {
        Self {
            success: true,
            message: message.into(),
            diagnostic_code: None,
        }
    }

    pub fn failure(code: impl Into<String>, message: impl Into<String>) -> Self {
        Self {
            success: false,
            message: message.into(),
            diagnostic_code: Some(code.into()),
        }
    }
}

/// Validated set of items loaded from configuration.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Catalog {
    pub schema_version: u32,
    pub items: Vec<Item>,
}

impl Catalog {
    pub fn find_item(&self, id: &str) -> Option<&Item> {
        self.items.iter().find(|item| item.id == id)
    }

    /// The action whose id is [`PRIMARY_ACTION_ID`], if the item has one.
    pub fn primary_action(&self, item_id: &str) -> Option<&Action> {
        self.find_item(item_id)?
            .actions
            .iter()
            .find(|action| action.id == PRIMARY_ACTION_ID)
    }
}

/// One command before validation. Kind-specific fields may be absent.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CommandInput {
    pub id: String,
    pub name: String,
    pub keywords: Vec<String>,
    pub kind: String,
    pub program: Option<String>,
    pub args: Vec<String>,
    pub target: Option<String>,
    pub working_directory: Option<String>,
}

/// Why a command list was rejected.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ValidateError {
    UnsupportedSchema { found: u32 },
    DuplicateId { id: String },
    EmptyId,
    EmptyName { id: String },
    UnknownKind { id: String, kind: String },
    EmptyProgram { id: String },
    InvalidUrl { id: String, target: String },
    EmptyDirectory { id: String },
    EmptyWorkingDirectory { id: String },
}

impl std::fmt::Display for ValidateError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            ValidateError::UnsupportedSchema { found } => write!(
                f,
                "Unsupported schema version {found}; expected schema_version {SUPPORTED_SCHEMA_VERSION}."
            ),
            ValidateError::DuplicateId { id } => {
                write!(f, "Duplicate command id \"{id}\".")
            }
            ValidateError::EmptyId => write!(f, "Command id must not be empty."),
            ValidateError::EmptyName { id } => {
                write!(f, "Command \"{id}\" has an empty name.")
            }
            ValidateError::UnknownKind { id, kind } => write!(
                f,
                "Command \"{id}\" has unknown kind \"{kind}\"; expected process, url, or directory."
            ),
            ValidateError::EmptyProgram { id } => {
                write!(f, "Command \"{id}\" has an empty program.")
            }
            ValidateError::InvalidUrl { id, target } => write!(
                f,
                "Command \"{id}\" has an invalid URL \"{target}\"; expected an absolute http or https URL with a host."
            ),
            ValidateError::EmptyDirectory { id } => {
                write!(f, "Command \"{id}\" has an empty directory path.")
            }
            ValidateError::EmptyWorkingDirectory { id } => {
                write!(f, "Command \"{id}\" has an empty working directory.")
            }
        }
    }
}

impl std::error::Error for ValidateError {}

#[cfg(test)]
mod tests {
    use super::*;

    fn command(
        id: &str,
        name: &str,
        kind: &str,
        program: Option<&str>,
        target: Option<&str>,
    ) -> CommandInput {
        CommandInput {
            id: id.to_string(),
            name: name.to_string(),
            keywords: Vec::new(),
            kind: kind.to_string(),
            program: program.map(str::to_string),
            args: Vec::new(),
            target: target.map(str::to_string),
            working_directory: None,
        }
    }

    fn item(id: &str, title: &str, tags: &[&str]) -> Item {
        Item {
            id: id.to_string(),
            title: title.to_string(),
            subtitle: String::new(),
            source_id: "config".to_string(),
            tags: tags.iter().map(|tag| (*tag).to_string()).collect(),
            actions: Vec::new(),
        }
    }

    fn ids<'a>(items: &[&'a Item]) -> Vec<&'a str> {
        items.iter().map(|item| item.id.as_str()).collect()
    }

    #[test]
    fn accepts_process_url_and_directory_without_checking_paths() {
        let commands = vec![
            CommandInput {
                id: "edit".into(),
                name: "Editor".into(),
                keywords: vec!["code".into()],
                kind: "process".into(),
                program: Some("code.cmd".into()),
                args: vec!["--wait".into(), "file.txt".into()],
                target: None,
                working_directory: Some("C:\\work".into()),
            },
            command("web", "Web", "url", None, Some("https://example.com/docs")),
            command(
                "folder",
                "Folder",
                "directory",
                None,
                Some("C:\\this\\does\\not\\need\\to\\exist"),
            ),
        ];

        let catalog = catalog_from_commands(SUPPORTED_SCHEMA_VERSION, &commands).unwrap();
        assert_eq!(catalog.schema_version, SUPPORTED_SCHEMA_VERSION);
        assert!(catalog.find_item("missing").is_none());
        assert!(catalog.primary_action("missing").is_none());

        let edit = catalog.find_item("edit").unwrap();
        assert_eq!(edit.title, "Editor");
        assert_eq!(edit.subtitle, "code.cmd");
        assert_eq!(edit.source_id, "config");
        assert_eq!(edit.tags, vec!["code".to_string()]);
        assert!(!edit.subtitle.contains("--wait"));
        assert_eq!(
            catalog.primary_action("edit"),
            Some(&Action {
                id: PRIMARY_ACTION_ID.to_string(),
                label: "Open".to_string(),
                kind: ActionKind::Process {
                    program: "code.cmd".into(),
                    args: vec!["--wait".into(), "file.txt".into()],
                    working_directory: Some("C:\\work".into()),
                },
            })
        );

        let web = catalog.find_item("web").unwrap();
        assert_eq!(web.subtitle, "https://example.com/docs");
        assert!(matches!(
            &web.actions[0].kind,
            ActionKind::Url { target } if target == "https://example.com/docs"
        ));

        let folder = catalog.find_item("folder").unwrap();
        assert_eq!(folder.subtitle, "C:\\this\\does\\not\\need\\to\\exist");
        assert!(matches!(
            &folder.actions[0].kind,
            ActionKind::Directory { path } if path == "C:\\this\\does\\not\\need\\to\\exist"
        ));
    }

    #[test]
    fn rejects_duplicate_ids() {
        let commands = vec![
            command("same", "One", "process", Some("one.exe"), None),
            command("same", "Two", "process", Some("two.exe"), None),
        ];
        let err = catalog_from_commands(1, &commands).unwrap_err();
        assert_eq!(err, ValidateError::DuplicateId { id: "same".into() });
        assert!(err.to_string().contains("same"));
    }

    #[test]
    fn rejects_unknown_kind() {
        let err = catalog_from_commands(
            1,
            &[command("sh", "Shell", "shell", Some("pwsh.exe"), None)],
        )
        .unwrap_err();
        assert_eq!(
            err,
            ValidateError::UnknownKind {
                id: "sh".into(),
                kind: "shell".into(),
            }
        );
        let message = err.to_string();
        assert!(message.contains("sh"));
        assert!(message.contains("shell"));
        assert!(message.contains("process"));
    }

    #[test]
    fn rejects_malformed_urls() {
        let rejected = [
            "",
            "notaurl",
            "github.com",
            "ftp://example.com",
            "file:///tmp",
            "http://",
            "https://",
            "https:///missing-host",
            "javascript:alert(1)",
            "http://example.com/has space",
            "http://example.com:99999",
            "//example.com",
        ];
        for target in rejected {
            let err = catalog_from_commands(1, &[command("web", "Web", "url", None, Some(target))])
                .unwrap_err();
            assert_eq!(
                err,
                ValidateError::InvalidUrl {
                    id: "web".into(),
                    target: target.into(),
                }
            );
            let message = err.to_string();
            assert!(message.contains("web"), "{message}");
            assert!(message.contains(target), "{message}");
        }

        let err =
            catalog_from_commands(1, &[command("web", "Web", "url", None, None)]).unwrap_err();
        assert_eq!(
            err,
            ValidateError::InvalidUrl {
                id: "web".into(),
                target: String::new(),
            }
        );
    }

    #[test]
    fn accepts_absolute_http_and_https_urls() {
        let accepted = [
            "https://github.com/",
            "http://localhost",
            "https://example.com:8443/a/b?x=1#y",
            "http://127.0.0.1:8080",
            "HTTP://Example.COM/Path",
            "http://[::1]/",
            "https://user:pass@example.com/docs",
        ];
        for target in accepted {
            let catalog =
                catalog_from_commands(1, &[command("web", "Web", "url", None, Some(target))])
                    .unwrap_or_else(|err| panic!("{target}: {err}"));
            assert_eq!(catalog.items[0].subtitle, target);
        }
    }

    #[test]
    fn rejects_empty_program() {
        for program in [None, Some("")] {
            let err =
                catalog_from_commands(1, &[command("blank", "Blank", "process", program, None)])
                    .unwrap_err();
            assert_eq!(err, ValidateError::EmptyProgram { id: "blank".into() });
            assert!(err.to_string().contains("blank"));
        }
    }

    #[test]
    fn rejects_bad_schema_version() {
        for found in [0, 2] {
            let err = catalog_from_commands(
                found,
                &[command("ok", "Ok", "process", Some("ok.exe"), None)],
            )
            .unwrap_err();
            assert_eq!(err, ValidateError::UnsupportedSchema { found });
            let message = err.to_string();
            assert!(message.contains(&found.to_string()));
            assert!(message.contains('1'));
        }
    }

    #[test]
    fn rejects_empty_identity_directory_and_working_directory() {
        let empty_id =
            catalog_from_commands(1, &[command("", "Name", "process", Some("a.exe"), None)])
                .unwrap_err();
        assert_eq!(empty_id, ValidateError::EmptyId);

        let empty_name =
            catalog_from_commands(1, &[command("id", "", "process", Some("a.exe"), None)])
                .unwrap_err();
        assert_eq!(empty_name, ValidateError::EmptyName { id: "id".into() });
        assert!(empty_name.to_string().contains("id"));

        for target in [None, Some("")] {
            let err = catalog_from_commands(1, &[command("dir", "Dir", "directory", None, target)])
                .unwrap_err();
            assert_eq!(err, ValidateError::EmptyDirectory { id: "dir".into() });
        }

        let mut process = command("edit", "Edit", "process", Some("code.cmd"), None);
        process.working_directory = Some(String::new());
        let err = catalog_from_commands(1, &[process]).unwrap_err();
        assert_eq!(
            err,
            ValidateError::EmptyWorkingDirectory { id: "edit".into() }
        );
        assert!(err.to_string().contains("edit"));
    }

    #[test]
    fn rank_orders_exact_prefix_substring_then_subsequence() {
        let items = vec![
            item("subsequence", "gait", &[]),
            item("substring", "zz git zz", &[]),
            item("mixed", "gait extra", &["xx git yy"]),
            item("prefix", "github docs", &[]),
            item("exact", "git", &[]),
            item("miss", "tig", &[]),
        ];
        assert_eq!(
            ids(&rank("git", &items)),
            vec!["exact", "prefix", "mixed", "substring", "subsequence"]
        );
    }

    #[test]
    fn rank_is_case_insensitive() {
        let items = vec![
            item("gh", "GitHub", &[]),
            item("term", "Notes", &["PWSH"]),
            item("no", "Other", &["zzz"]),
        ];
        assert_eq!(ids(&rank("GITHUB", &items)), vec!["gh"]);
        assert_eq!(ids(&rank("github", &items)), vec!["gh"]);
        assert_eq!(ids(&rank("pwsh", &items)), vec!["term"]);
        assert_eq!(ids(&rank("PwSh", &items)), vec!["term"]);
        assert!(rank("NO-SUCH", &items).is_empty());
    }

    #[test]
    fn rank_matches_keywords_and_keeps_the_best_tier() {
        let items = vec![
            item("early-prefix", "git-tool", &[]),
            item("keyword-exact", "zebra", &["git"]),
            item("editor", "Editor", &["vscode"]),
        ];
        assert_eq!(
            ids(&rank("git", &items)),
            vec!["keyword-exact", "early-prefix"]
        );
        assert_eq!(ids(&rank("vscode", &items)), vec!["editor"]);
        assert_eq!(ids(&rank("VSCode", &items)), vec!["editor"]);
    }

    #[test]
    fn empty_query_returns_every_item_sorted_by_name_then_id() {
        let items = vec![
            item("aaa", "zeta", &[]),
            item("zzz", "alpha", &[]),
            item("m", "Alpha", &[]),
            item("b", "alpha", &["unrelated"]),
            item("mid", "middle", &[]),
        ];
        // alpha/b, alpha/m, alpha/zzz, middle/mid, zeta/aaa
        let expected = vec!["b", "m", "zzz", "mid", "aaa"];
        assert_eq!(ids(&rank("", &items)), expected);
        assert_eq!(ids(&rank("   ", &items)), expected);
        assert_eq!(ids(&rank(" \n\t ", &items)), expected);
        assert_eq!(rank("", &items).len(), items.len());
    }

    #[test]
    fn tie_break_is_lowercased_name_then_id() {
        let items = vec![
            item("aaa", "zeta", &["key"]),
            item("zzz", "alpha", &["key"]),
            item("m", "Alpha", &["KEY"]),
            item("b", "alpha", &["key"]),
        ];
        assert_eq!(ids(&rank("key", &items)), vec!["b", "m", "zzz", "aaa"]);
    }

    #[test]
    fn subsequence_must_stay_in_one_field_and_in_order() {
        let items = vec![
            item("split", "gi", &["t"]),
            item("ordered", "gait", &[]),
            item("reversed", "tig", &[]),
        ];
        assert_eq!(ids(&rank("git", &items)), vec!["ordered"]);
    }

    #[test]
    fn execution_result_constructors_set_success_and_code() {
        let ok = ExecutionResult::success("launched");
        assert!(ok.success);
        assert_eq!(ok.message, "launched");
        assert_eq!(ok.diagnostic_code, None);

        let err = ExecutionResult::failure("process-spawn-failed", "denied");
        assert!(!err.success);
        assert_eq!(err.message, "denied");
        assert_eq!(err.diagnostic_code.as_deref(), Some("process-spawn-failed"));
    }
}
