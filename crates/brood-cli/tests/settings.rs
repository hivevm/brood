//! `brood settings` lists, sets, and takes back the user's settings, and the other commands hold to
//! them.
//!
//! Verifies: API-settings-kept-in-one-file

use std::path::PathBuf;
use std::process::Command;

/// A home of the test's own.
struct Home(PathBuf);

impl Home {
    fn new(case: &str) -> Self {
        let home = std::env::temp_dir().join(format!("brood-set-{case}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&home);
        std::fs::create_dir_all(home.join(".config/brood")).unwrap();
        Self(home)
    }

    /// Runs `brood <args>` without an engine, and returns whether it passed, its standard output,
    /// and its standard error.
    fn brood(&self, args: &[&str]) -> (bool, String, String) {
        let output = Command::new(env!("CARGO_BIN_EXE_brood"))
            .args(args)
            .env("HOME", &self.0)
            .env_remove("XDG_CONFIG_HOME")
            .env_remove("OTEL_SDK_DISABLED")
            .env_remove("OTEL_EXPORTER_OTLP_ENDPOINT")
            .env("DOCKER_HOST", "unix:///nonexistent/brood.sock")
            .output()
            .expect("run brood");
        let text = |bytes| String::from_utf8(bytes).unwrap();
        (
            output.status.success(),
            text(output.stdout),
            text(output.stderr),
        )
    }

    fn write(&self, text: &str) {
        std::fs::write(self.0.join(".config/brood/settings.json"), text).unwrap();
    }
}

impl Drop for Home {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// The value and the origin `listed` shows for `key`.
fn row(listed: &str, key: &str) -> Vec<String> {
    let row = listed.lines().find(|l| l.starts_with(key));
    let row = row.unwrap_or_else(|| panic!("no {key} in {listed}"));
    row.split_whitespace().skip(1).map(String::from).collect()
}

#[test]
fn settings_are_listed_set_and_taken_back() {
    let home = Home::new("list");
    let (ok, listed, _) = home.brood(&["settings"]);
    assert!(ok);
    assert_eq!(row(&listed, "start.claude"), ["true", "built-in"]);
    assert_eq!(row(&listed, "start.cloneInto"), ["-", "built-in"]);
    let (ok, listed, _) = home.brood(&["settings", "start.claude", "false"]);
    assert!(ok);
    assert_eq!(row(&listed, "start.claude"), ["false", "file"]);
    let (ok, listed, _) = home.brood(&["settings", "--unset", "start.claude"]);
    assert!(ok);
    assert_eq!(row(&listed, "start.claude"), ["true", "built-in"]);
    let (ok, _, stderr) = home.brood(&["settings", "start.claude", "maybe"]);
    assert!(!ok && stderr.contains("true or false"), "{stderr}");
    let (ok, _, stderr) = home.brood(&["settings", "start.claude"]);
    assert!(!ok && stderr.contains("<VALUE>"), "{stderr}");
}

#[test]
fn each_command_that_reads_a_faulty_file_names_it_before_the_engine() {
    let home = Home::new("fault");
    home.write(r#"{ "start.claude": "yes" }"#);
    for args in [&["up", "/tmp"] as &[&str], &["serve"], &["settings"]] {
        let (ok, _, stderr) = home.brood(args);
        assert!(!ok, "{args:?}");
        assert!(
            stderr.contains("settings.json") && stderr.contains("start.claude"),
            "{args:?}: {stderr}"
        );
    }
}

#[test]
fn an_unknown_key_is_named_once() {
    let home = Home::new("unknown");
    home.write(r#"{ "later.key": 1 }"#);
    let (ok, _, stderr) = home.brood(&["settings"]);
    assert!(ok);
    assert_eq!(stderr.matches("later.key").count(), 1, "{stderr}");
}
