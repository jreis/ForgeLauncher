//! End-to-end checks for the headless core.
//!
//! These tests link `forge-core`, `forge-config`, and `forge-platform-win`.
//! The binary check runs `target/debug/forge` when that executable has been built.
//! It does not launch a browser or a file manager.

#[cfg(test)]
mod tests {
    use std::cell::RefCell;
    use std::path::{Path, PathBuf};
    use std::process::Command;
    use std::sync::atomic::{AtomicU64, Ordering};
    use std::time::{Duration, Instant};

    use forge_config::{load_catalog_path, ConfigError};
    use forge_core::ActionKind;
    use forge_platform_win::{execute, Opener};

    #[derive(Clone, Debug, PartialEq, Eq)]
    enum Call {
        Process {
            program: String,
            args: Vec<String>,
            working_directory: Option<PathBuf>,
        },
        Url(String),
        Directory(PathBuf),
    }

    struct RecordingOpener {
        calls: RefCell<Vec<Call>>,
    }

    impl RecordingOpener {
        fn new() -> Self {
            Self {
                calls: RefCell::new(Vec::new()),
            }
        }
    }

    impl Opener for RecordingOpener {
        fn spawn_process(
            &self,
            program: &str,
            args: &[String],
            working_directory: Option<&Path>,
        ) -> forge_core::ExecutionResult {
            self.calls.borrow_mut().push(Call::Process {
                program: program.to_string(),
                args: args.to_vec(),
                working_directory: working_directory.map(Path::to_path_buf),
            });
            forge_core::ExecutionResult::success("recorded process")
        }

        fn open_url(&self, url: &str) -> forge_core::ExecutionResult {
            self.calls.borrow_mut().push(Call::Url(url.to_string()));
            forge_core::ExecutionResult::success("recorded url")
        }

        fn open_directory(&self, path: &Path) -> forge_core::ExecutionResult {
            self.calls
                .borrow_mut()
                .push(Call::Directory(path.to_path_buf()));
            forge_core::ExecutionResult::success("recorded directory")
        }
    }

    fn unique_dir(label: &str) -> PathBuf {
        static N: AtomicU64 = AtomicU64::new(0);
        let n = N.fetch_add(1, Ordering::Relaxed);
        let dir =
            std::env::temp_dir().join(format!("forge-harness-{label}-{}-{n}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn write_catalog(label: &str, body: &str) -> PathBuf {
        let path = unique_dir(label).join("config.toml");
        std::fs::write(&path, body).unwrap();
        path
    }

    #[test]
    fn loads_process_url_and_directory_catalog() {
        let path = write_catalog(
            "load",
            r#"
schema_version = 1

[[commands]]
id = "proc"
name = "Touch"
keywords = ["marker"]
kind = "process"
program = "/usr/bin/true"
args = ["--flag"]

[[commands]]
id = "web"
name = "GitHub"
keywords = ["git", "web"]
kind = "url"
target = "https://github.com/"

[[commands]]
id = "docs"
name = "Docs"
keywords = ["files"]
kind = "directory"
target = "/tmp/forge-harness-not-created"
"#,
        );

        let catalog = load_catalog_path(&path).unwrap_or_else(|err| panic!("load failed: {err:?}"));
        assert_eq!(catalog.schema_version, 1);
        assert_eq!(catalog.items.len(), 3);

        let proc = catalog.find_item("proc").expect("process item");
        assert_eq!(proc.source_id, "config");
        assert_eq!(proc.title, "Touch");
        assert_eq!(proc.subtitle, "/usr/bin/true");
        assert_eq!(proc.tags, vec!["marker".to_string()]);
        let action = catalog.primary_action("proc").expect("process action");
        assert_eq!(action.id, forge_core::PRIMARY_ACTION_ID);
        assert_eq!(action.label, "Open");
        match &action.kind {
            ActionKind::Process {
                program,
                args,
                working_directory,
            } => {
                assert_eq!(program, "/usr/bin/true");
                assert_eq!(args.as_slice(), ["--flag"]);
                assert!(working_directory.is_none());
            }
            other => panic!("expected process, got {other:?}"),
        }

        let web = catalog.find_item("web").expect("url item");
        assert_eq!(web.subtitle, "https://github.com/");
        assert_eq!(web.tags, vec!["git".to_string(), "web".to_string()]);
        match &catalog.primary_action("web").unwrap().kind {
            ActionKind::Url { target } => assert_eq!(target, "https://github.com/"),
            other => panic!("expected url, got {other:?}"),
        }

        let docs = catalog.find_item("docs").expect("directory item");
        assert_eq!(docs.subtitle, "/tmp/forge-harness-not-created");
        match &catalog.primary_action("docs").unwrap().kind {
            ActionKind::Directory { path } => {
                assert_eq!(path, "/tmp/forge-harness-not-created");
                assert!(!Path::new(path).exists());
            }
            other => panic!("expected directory, got {other:?}"),
        }
    }

    #[test]
    fn ranks_exact_match_before_subsequence() {
        let path = write_catalog(
            "rank",
            r#"
schema_version = 1

[[commands]]
id = "sub"
name = "axbyc"
keywords = ["other"]
kind = "url"
target = "https://example.com/sub"

[[commands]]
id = "noise"
name = "zzzz"
keywords = ["unrelated"]
kind = "url"
target = "https://example.com/noise"

[[commands]]
id = "exact"
name = "abc"
keywords = ["zzz"]
kind = "url"
target = "https://example.com/exact"
"#,
        );
        let catalog = load_catalog_path(&path).unwrap_or_else(|err| panic!("load failed: {err:?}"));
        let ranked = forge_core::rank("abc", &catalog.items);
        let ids: Vec<&str> = ranked.iter().map(|item| item.id.as_str()).collect();
        assert_eq!(ids, vec!["exact", "sub"]);
    }

    #[test]
    fn duplicate_ids_fail() {
        let path = write_catalog(
            "dup",
            r#"
schema_version = 1

[[commands]]
id = "dup"
name = "One"
keywords = []
kind = "url"
target = "https://example.com/one"

[[commands]]
id = "dup"
name = "Two"
keywords = []
kind = "url"
target = "https://example.com/two"
"#,
        );
        let err = load_catalog_path(&path).expect_err("duplicate ids must fail");
        match err {
            ConfigError::Invalid { message } => {
                assert!(
                    message.contains("dup"),
                    "duplicate diagnostic should name the id, got {message}"
                );
            }
            other => panic!("expected invalid catalog, got {other:?}"),
        }
    }

    #[test]
    fn javascript_url_does_not_call_opener() {
        let opener = RecordingOpener::new();
        let result = execute(
            &ActionKind::Url {
                target: "javascript:alert(1)".into(),
            },
            &opener,
        );
        assert!(!result.success);
        assert_eq!(result.diagnostic_code.as_deref(), Some("invalid-url"));
        assert!(opener.calls.borrow().is_empty());
    }

    #[test]
    fn missing_directory_does_not_call_opener() {
        let opener = RecordingOpener::new();
        let missing = unique_dir("missing-parent").join("does-not-exist");
        assert!(!missing.exists());
        let result = execute(
            &ActionKind::Directory {
                path: missing.display().to_string(),
            },
            &opener,
        );
        assert!(!result.success);
        assert_eq!(
            result.diagnostic_code.as_deref(),
            Some("directory-not-found")
        );
        assert!(
            opener.calls.borrow().is_empty(),
            "opener was called: {:?}",
            opener.calls.borrow()
        );
    }

    #[test]
    fn execute_through_library_records_process_arguments() {
        // Library stand-in for FORGE_DRY_RUN: validate and dispatch through `execute`
        // and a recording opener, never SystemOpener, and never a shell string.
        let opener = RecordingOpener::new();
        let result = execute(
            &ActionKind::Process {
                program: "/usr/bin/true".into(),
                args: vec!["--flag".into(), "value".into()],
                working_directory: None,
            },
            &opener,
        );
        assert!(result.success, "{}", result.message);
        assert_eq!(
            opener.calls.borrow().as_slice(),
            &[Call::Process {
                program: "/usr/bin/true".into(),
                args: vec!["--flag".into(), "value".into()],
                working_directory: None,
            }]
        );

        let opener = RecordingOpener::new();
        let result = execute(
            &ActionKind::Url {
                target: "https://example.com/forge".into(),
            },
            &opener,
        );
        assert!(result.success, "{}", result.message);
        assert_eq!(
            opener.calls.borrow().as_slice(),
            &[Call::Url("https://example.com/forge".into())]
        );
    }

    fn forge_binary() -> PathBuf {
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../target/debug/forge")
    }

    #[test]
    fn forge_binary_touch_and_url_dry_run() {
        let bin = forge_binary();
        assert!(
            bin.is_file(),
            "forge binary missing at {} — build forge-cli before this test",
            bin.display()
        );
        assert!(
            Path::new("/usr/bin/touch").is_file(),
            "/usr/bin/touch is required for the process fixture"
        );

        let dir = unique_dir("binary");
        let marker = dir.join("marker");
        let config = dir.join("config.toml");
        let toml = format!(
            "\
schema_version = 1

[[commands]]
id = \"marker\"
name = \"Touch marker\"
keywords = [\"touch\"]
kind = \"process\"
program = \"/usr/bin/touch\"
args = [\"{}\"]

[[commands]]
id = \"web\"
name = \"Example\"
keywords = [\"web\"]
kind = \"url\"
target = \"https://example.com/\"
",
            marker.display()
        );
        std::fs::write(&config, toml).unwrap();
        assert!(!marker.exists());

        let output = Command::new(&bin)
            .args(["--config", config.to_str().unwrap(), "run", "marker"])
            .env_clear()
            .output()
            .expect("spawn forge");
        assert!(
            output.status.success(),
            "forge run failed: status={} stdout={} stderr={}",
            output.status,
            String::from_utf8_lossy(&output.stdout),
            String::from_utf8_lossy(&output.stderr)
        );
        let stdout = String::from_utf8_lossy(&output.stdout);
        assert!(
            !stdout.starts_with("dry-run:"),
            "clean environment still dry-ran: {stdout}"
        );

        let deadline = Instant::now() + Duration::from_secs(2);
        while !marker.exists() && Instant::now() < deadline {
            std::thread::sleep(Duration::from_millis(20));
        }
        assert!(marker.is_file(), "marker file was not created");

        let output = Command::new(&bin)
            .args(["--config", config.to_str().unwrap(), "run", "web"])
            .env_clear()
            .env("FORGE_DRY_RUN", "1")
            .output()
            .expect("spawn forge dry-run");
        let stdout = String::from_utf8_lossy(&output.stdout);
        assert_eq!(
            output.status.code(),
            Some(0),
            "dry-run failed: stdout={stdout} stderr={}",
            String::from_utf8_lossy(&output.stderr)
        );
        assert!(stdout.starts_with("dry-run: url "), "stdout={stdout:?}");
    }
}
