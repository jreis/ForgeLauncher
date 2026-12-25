//! Process, URL, and directory execution.
//! URL and directory opens on non-Windows hosts fail closed.

use std::path::Path;

use forge_core::{ActionKind, ExecutionResult};

/// Opens processes, URLs, and directories. Implementations must not use a shell.
pub trait Opener {
    fn spawn_process(
        &self,
        program: &str,
        args: &[String],
        working_directory: Option<&Path>,
    ) -> ExecutionResult;
    fn open_url(&self, url: &str) -> ExecutionResult;
    fn open_directory(&self, path: &Path) -> ExecutionResult;
}

/// OS launcher. On non-Windows hosts, URL and directory opens are rejected.
pub struct SystemOpener;

impl Opener for SystemOpener {
    fn spawn_process(
        &self,
        program: &str,
        args: &[String],
        working_directory: Option<&Path>,
    ) -> ExecutionResult {
        // Argument vector only. Never invoke a shell, cmd /c, or pwsh -Command.
        let mut command = std::process::Command::new(program);
        command.args(args);
        if let Some(dir) = working_directory {
            command.current_dir(dir);
        }
        match command.spawn() {
            Ok(child) => {
                // Spawn does not wait. Dropping Child does not kill the process.
                drop(child);
                ExecutionResult::success(format!("spawned {program}"))
            }
            Err(err) => ExecutionResult::failure(
                "process-spawn-failed",
                format!("process-spawn-failed: {program}: {err}"),
            ),
        }
    }

    fn open_url(&self, url: &str) -> ExecutionResult {
        open_url_system(url)
    }

    fn open_directory(&self, path: &Path) -> ExecutionResult {
        open_directory_system(path)
    }
}

/// Check safety, then call the opener. A rejected URL or directory never reaches it.
pub fn execute(kind: &ActionKind, opener: &dyn Opener) -> ExecutionResult {
    match kind {
        ActionKind::Process {
            program,
            args,
            working_directory,
        } => {
            let dir = working_directory.as_deref().map(Path::new);
            opener.spawn_process(program, args, dir)
        }
        ActionKind::Url { target } => {
            if !is_http_or_https(target) {
                return ExecutionResult::failure(
                    "invalid-url",
                    format!("invalid-url: scheme is not http or https: {target}"),
                );
            }
            opener.open_url(target)
        }
        ActionKind::Directory { path } => {
            let path = Path::new(path);
            if !path.is_dir() {
                return ExecutionResult::failure(
                    "directory-not-found",
                    format!("directory-not-found: {}", path.display()),
                );
            }
            opener.open_directory(path)
        }
    }
}

fn is_http_or_https(url: &str) -> bool {
    let Some((scheme, _)) = url.split_once(':') else {
        return false;
    };
    scheme.eq_ignore_ascii_case("http") || scheme.eq_ignore_ascii_case("https")
}

#[cfg(not(windows))]
fn open_url_system(url: &str) -> ExecutionResult {
    let _ = url;
    ExecutionResult::failure(
        "unsupported-platform",
        "unsupported-platform: opening URLs is not supported on this platform",
    )
}

#[cfg(not(windows))]
fn open_directory_system(path: &Path) -> ExecutionResult {
    let _ = path;
    ExecutionResult::failure(
        "unsupported-platform",
        "unsupported-platform: opening directories is not supported on this platform",
    )
}

#[cfg(windows)]
fn open_url_system(url: &str) -> ExecutionResult {
    use windows::core::{w, HSTRING, PCWSTR};
    use windows::Win32::Foundation::HWND;
    use windows::Win32::UI::Shell::ShellExecuteW;
    use windows::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;

    // Win32 ShellExecuteW, operation "open". A return value above 32 means success.
    // This call is cfg(windows) only and was not executed on the Linux test host.
    let file = HSTRING::from(url);
    let hwnd: Option<HWND> = None;
    let result = unsafe {
        // SAFETY: `file` is nul-terminated and lives for the call. `w!("open")` is a
        // static nul-terminated UTF-16 string. Null hwnd, parameters, and directory are allowed.
        ShellExecuteW(
            hwnd,
            w!("open"),
            PCWSTR(file.as_ptr()),
            PCWSTR::null(),
            PCWSTR::null(),
            SW_SHOWNORMAL,
        )
    };
    let code = result.0 as isize;
    if code > 32 {
        ExecutionResult::success(format!("opened {url}"))
    } else {
        ExecutionResult::failure(
            "url-open-failed",
            format!("url-open-failed: ShellExecuteW returned {code}"),
        )
    }
}

#[cfg(windows)]
fn open_directory_system(path: &Path) -> ExecutionResult {
    // explorer.exe with the directory as one argument. No shell.
    match std::process::Command::new("explorer.exe").arg(path).spawn() {
        Ok(child) => {
            drop(child);
            ExecutionResult::success(format!("opened {}", path.display()))
        }
        Err(err) => ExecutionResult::failure(
            "directory-open-failed",
            format!("directory-open-failed: {}: {err}", path.display()),
        ),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::RefCell;
    use std::path::PathBuf;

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
        ) -> ExecutionResult {
            self.calls.borrow_mut().push(Call::Process {
                program: program.to_string(),
                args: args.to_vec(),
                working_directory: working_directory.map(Path::to_path_buf),
            });
            ExecutionResult::success("recorded process")
        }

        fn open_url(&self, url: &str) -> ExecutionResult {
            self.calls.borrow_mut().push(Call::Url(url.to_string()));
            ExecutionResult::success("recorded url")
        }

        fn open_directory(&self, path: &Path) -> ExecutionResult {
            self.calls
                .borrow_mut()
                .push(Call::Directory(path.to_path_buf()));
            ExecutionResult::success("recorded directory")
        }
    }

    fn temp_root() -> PathBuf {
        std::env::temp_dir().join(format!("forge-platform-win-{}", std::process::id()))
    }

    #[test]
    fn rejects_bad_url_scheme_without_calling_opener() {
        let opener = RecordingOpener::new();
        for target in [
            "javascript:alert(1)",
            "file:///etc/passwd",
            "ftp://example.com/",
            "not a url",
            "",
        ] {
            let result = execute(
                &ActionKind::Url {
                    target: target.to_string(),
                },
                &opener,
            );
            assert!(!result.success, "{target}");
            assert_eq!(result.diagnostic_code.as_deref(), Some("invalid-url"));
        }
        assert!(opener.calls.borrow().is_empty());
    }

    #[test]
    fn opens_http_and_https_urls() {
        let opener = RecordingOpener::new();
        for target in [
            "https://example.com/",
            "http://example.com/a",
            "HTTPS://example.com/upper",
        ] {
            let result = execute(
                &ActionKind::Url {
                    target: target.to_string(),
                },
                &opener,
            );
            assert!(result.success, "{target}");
        }
        assert_eq!(
            opener.calls.borrow().as_slice(),
            &[
                Call::Url("https://example.com/".into()),
                Call::Url("http://example.com/a".into()),
                Call::Url("HTTPS://example.com/upper".into()),
            ]
        );
    }

    #[test]
    fn rejects_missing_directory_without_calling_opener() {
        let opener = RecordingOpener::new();
        let missing = temp_root().join("does-not-exist");
        let _ = std::fs::remove_dir_all(&missing);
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
        assert!(opener.calls.borrow().is_empty());
    }

    #[test]
    fn rejects_file_path_as_directory_without_calling_opener() {
        let opener = RecordingOpener::new();
        let root = temp_root();
        std::fs::create_dir_all(&root).unwrap();
        let file = root.join("a-file");
        std::fs::write(&file, b"x").unwrap();
        let result = execute(
            &ActionKind::Directory {
                path: file.display().to_string(),
            },
            &opener,
        );
        assert!(!result.success);
        assert_eq!(
            result.diagnostic_code.as_deref(),
            Some("directory-not-found")
        );
        assert!(opener.calls.borrow().is_empty());
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn opens_existing_directory() {
        let opener = RecordingOpener::new();
        let root = temp_root().join("real-dir");
        std::fs::create_dir_all(&root).unwrap();
        let result = execute(
            &ActionKind::Directory {
                path: root.display().to_string(),
            },
            &opener,
        );
        assert!(result.success);
        assert_eq!(
            opener.calls.borrow().as_slice(),
            &[Call::Directory(root.clone())]
        );
        let _ = std::fs::remove_dir_all(temp_root());
    }

    #[test]
    fn process_passes_argument_vector_and_working_directory() {
        let opener = RecordingOpener::new();
        let result = execute(
            &ActionKind::Process {
                program: "tool".into(),
                args: vec!["one".into(), "two".into()],
                working_directory: Some("/tmp".into()),
            },
            &opener,
        );
        assert!(result.success);
        assert_eq!(
            opener.calls.borrow().as_slice(),
            &[Call::Process {
                program: "tool".into(),
                args: vec!["one".into(), "two".into()],
                working_directory: Some(PathBuf::from("/tmp")),
            }]
        );
    }

    #[test]
    fn spawn_failure_uses_process_spawn_failed() {
        let result = SystemOpener.spawn_process("/no/such/forge-launcher-program", &[], None);
        assert!(!result.success);
        assert_eq!(
            result.diagnostic_code.as_deref(),
            Some("process-spawn-failed")
        );
    }

    #[cfg(not(windows))]
    #[test]
    fn system_opener_rejects_url_and_directory_on_this_host() {
        let url = SystemOpener.open_url("https://example.com/");
        assert!(!url.success);
        assert_eq!(url.diagnostic_code.as_deref(), Some("unsupported-platform"));

        let dir = SystemOpener.open_directory(Path::new("/tmp"));
        assert!(!dir.success);
        assert_eq!(dir.diagnostic_code.as_deref(), Some("unsupported-platform"));
    }
}
