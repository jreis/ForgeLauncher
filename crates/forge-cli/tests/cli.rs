//! CLI integration tests. The binary is `forge`.

use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicU64, Ordering};

struct Output {
    code: i32,
    stdout: String,
    stderr: String,
}

fn forge(config: Option<&Path>, args: &[&str], dry_run: bool) -> Output {
    let mut cmd = Command::new(env!("CARGO_BIN_EXE_forge"));
    if let Some(config) = config {
        cmd.arg("--config").arg(config);
    }
    cmd.args(args);
    if dry_run {
        cmd.env("FORGE_DRY_RUN", "1");
    } else {
        cmd.env_remove("FORGE_DRY_RUN");
    }
    let out = cmd.output().expect("spawn forge");
    Output {
        code: out.status.code().unwrap_or(1),
        stdout: String::from_utf8_lossy(&out.stdout).into_owned(),
        stderr: String::from_utf8_lossy(&out.stderr).into_owned(),
    }
}

fn unique_dir(label: &str) -> PathBuf {
    static N: AtomicU64 = AtomicU64::new(0);
    let n = N.fetch_add(1, Ordering::Relaxed);
    let path = std::env::temp_dir().join(format!("forge-cli-{label}-{}-{n}", std::process::id()));
    std::fs::create_dir_all(&path).unwrap();
    path
}

fn write_config(dir: &Path, body: &str) -> PathBuf {
    let path = dir.join("config.toml");
    std::fs::write(&path, body).unwrap();
    path
}

fn sample_config(dir_target: &str) -> String {
    format!(
        r#"
schema_version = 1

[[commands]]
id = "zeta"
name = "Zeta"
keywords = ["last"]
kind = "process"
program = "/usr/bin/true"
args = []

[[commands]]
id = "alpha"
name = "Alpha"
keywords = ["first", "findme"]
kind = "process"
program = "/usr/bin/true"
args = ["--flag"]

[[commands]]
id = "beta"
name = "Beta"
keywords = ["web"]
kind = "url"
target = "https://example.com/"

[[commands]]
id = "gamma"
name = "Gamma"
keywords = ["folder"]
kind = "directory"
target = "{dir_target}"
"#
    )
}

#[test]
fn list_prints_catalog_order() {
    let dir = unique_dir("list");
    let config = write_config(&dir, &sample_config("/tmp"));
    let out = forge(Some(&config), &["list"], false);
    assert_eq!(out.code, 0, "{}", out.stderr);
    assert_eq!(
        out.stdout,
        "\
zeta\tZeta\tprocess\t/usr/bin/true
alpha\tAlpha\tprocess\t/usr/bin/true
beta\tBeta\turl\thttps://example.com/
gamma\tGamma\tdirectory\t/tmp
"
    );
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn search_prints_ranked_matches_only() {
    let dir = unique_dir("search");
    let config = write_config(&dir, &sample_config("/tmp"));
    let out = forge(Some(&config), &["search", "FINDme"], false);
    assert_eq!(out.code, 0, "{}", out.stderr);
    assert_eq!(out.stdout, "alpha\tAlpha\tprocess\t/usr/bin/true\n");

    let none = forge(Some(&config), &["search", "nomatch"], false);
    assert_eq!(none.code, 0, "{}", none.stderr);
    assert_eq!(none.stdout, "");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn empty_search_lists_every_command_in_rank_order() {
    let dir = unique_dir("search-empty");
    let config = write_config(&dir, &sample_config("/tmp"));
    let out = forge(Some(&config), &["search", ""], false);
    assert_eq!(out.code, 0, "{}", out.stderr);
    assert_eq!(
        out.stdout,
        "\
alpha\tAlpha\tprocess\t/usr/bin/true
beta\tBeta\turl\thttps://example.com/
gamma\tGamma\tdirectory\t/tmp
zeta\tZeta\tprocess\t/usr/bin/true
"
    );
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn run_url_on_this_host_is_unsupported() {
    let dir = unique_dir("url");
    let config = write_config(&dir, &sample_config("/tmp"));
    let out = forge(Some(&config), &["run", "beta"], false);
    assert_eq!(out.code, 1, "stdout={} stderr={}", out.stdout, out.stderr);
    assert!(
        out.stdout.contains("unsupported-platform"),
        "{}",
        out.stdout
    );
    assert!(!out.stdout.contains("dry-run:"));
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn run_directory_on_this_host_is_unsupported() {
    let dir = unique_dir("dir");
    let target = dir.join("folder");
    std::fs::create_dir_all(&target).unwrap();
    let config = write_config(&dir, &sample_config(&target.display().to_string()));
    let out = forge(Some(&config), &["run", "gamma"], false);
    assert_eq!(out.code, 1, "stdout={} stderr={}", out.stdout, out.stderr);
    assert!(
        out.stdout.contains("unsupported-platform"),
        "{}",
        out.stdout
    );
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn run_missing_directory_is_directory_not_found() {
    let dir = unique_dir("missing-dir");
    let missing = dir.join("no-such-directory");
    let config = write_config(&dir, &sample_config(&missing.display().to_string()));
    let out = forge(Some(&config), &["run", "gamma"], false);
    assert_eq!(out.code, 1, "stdout={} stderr={}", out.stdout, out.stderr);
    assert!(out.stdout.contains("directory-not-found"), "{}", out.stdout);
    assert!(!out.stdout.contains("unsupported-platform"));
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn javascript_url_is_rejected_at_config_load() {
    let dir = unique_dir("js");
    let config = write_config(
        &dir,
        r#"
schema_version = 1

[[commands]]
id = "evil"
name = "Evil"
keywords = []
kind = "url"
target = "javascript:alert(1)"
"#,
    );
    let out = forge(Some(&config), &["run", "evil"], false);
    assert_eq!(out.code, 2, "stdout={} stderr={}", out.stdout, out.stderr);
    assert!(!out.stdout.contains("dry-run:"));
    assert!(
        !out.stderr.is_empty(),
        "stderr should explain the config error"
    );
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn dry_run_prints_process_line_and_does_not_spawn() {
    let dir = unique_dir("dry");
    let marker = dir.join("should-not-exist");
    let config = write_config(
        &dir,
        &format!(
            r#"
schema_version = 1

[[commands]]
id = "touch"
name = "Touch"
keywords = []
kind = "process"
program = "/usr/bin/touch"
args = ["{}"]
"#,
            marker.display()
        ),
    );
    let out = forge(Some(&config), &["run", "touch"], true);
    assert_eq!(out.code, 0, "stdout={} stderr={}", out.stdout, out.stderr);
    assert_eq!(
        out.stdout,
        format!("dry-run: process /usr/bin/touch {}\n", marker.display())
    );
    assert!(
        !marker.exists(),
        "dry-run must not spawn touch at {}",
        marker.display()
    );
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn dry_run_missing_directory_fails_before_the_line() {
    let dir = unique_dir("dry-dir");
    let missing = dir.join("absent");
    let config = write_config(&dir, &sample_config(&missing.display().to_string()));
    let out = forge(Some(&config), &["run", "gamma"], true);
    assert_eq!(out.code, 1, "stdout={} stderr={}", out.stdout, out.stderr);
    assert!(out.stdout.contains("directory-not-found"), "{}", out.stdout);
    assert!(!out.stdout.contains("dry-run:"));
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn run_touch_spawns_argument_vector() {
    let touch = Path::new("/usr/bin/touch");
    assert!(touch.is_file(), "/usr/bin/touch is required for this test");
    let dir = unique_dir("touch");
    let marker = dir.join("created");
    let config = write_config(
        &dir,
        &format!(
            r#"
schema_version = 1

[[commands]]
id = "touch"
name = "Touch"
keywords = []
kind = "process"
program = "/usr/bin/touch"
args = ["{}"]
"#,
            marker.display()
        ),
    );
    let out = forge(Some(&config), &["run", "touch"], false);
    assert_eq!(out.code, 0, "stdout={} stderr={}", out.stdout, out.stderr);
    let created = wait_for_file(&marker);
    assert!(created, "touch did not create {}", marker.display());
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn help_and_usage_exit_codes() {
    let help = forge(None, &["-h"], false);
    assert_eq!(help.code, 0, "{}", help.stderr);
    assert!(help.stdout.contains("list"));
    assert!(help.stdout.contains("search"));
    assert!(help.stdout.contains("run"));

    let none = forge(None, &[], false);
    assert_eq!(none.code, 2);
    assert!(none.stdout.contains("Usage:"));

    let unknown = forge(None, &["--bogus"], false);
    assert_eq!(unknown.code, 2);
    assert!(unknown.stderr.contains("unknown flag"));
}

#[test]
fn missing_default_config_exits_2() {
    let dir = unique_dir("xdg");
    let mut cmd = Command::new(env!("CARGO_BIN_EXE_forge"));
    cmd.arg("list")
        .env("XDG_CONFIG_HOME", &dir)
        .env_remove("FORGE_DRY_RUN");
    let out = cmd.output().expect("spawn forge");
    assert_eq!(out.status.code(), Some(2));
    let stderr = String::from_utf8_lossy(&out.stderr);
    assert!(stderr.contains("config error"), "{stderr}");
    let _ = std::fs::remove_dir_all(&dir);
}

fn wait_for_file(path: &Path) -> bool {
    for _ in 0..50 {
        if path.is_file() {
            return true;
        }
        std::thread::sleep(std::time::Duration::from_millis(40));
    }
    path.is_file()
}
