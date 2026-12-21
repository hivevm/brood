//! `brood settings` lists, sets, and takes back the user's settings, and the other commands hold to
//! them.
//!
//! Verifies: API-settings-hold-without-restart SEC-logins-sourced-per-program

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
        let mut command = Command::new(env!("CARGO_BIN_EXE_brood"));
        // The variables that win over a setting, as a host that runs Claude Code often sets them.
        for name in [
            "XDG_CONFIG_HOME",
            "OTEL_SDK_DISABLED",
            "OTEL_EXPORTER_OTLP_ENDPOINT",
            "OTEL_EXPORTER_OTLP_PROTOCOL",
            "OTEL_METRICS_EXPORTER",
            "OTEL_LOGS_EXPORTER",
            "OTEL_TRACES_EXPORTER",
            "OTEL_METRIC_EXPORT_INTERVAL",
            "CLAUDE_CODE_ENABLE_TELEMETRY",
            "CLAUDE_CODE_ENHANCED_TELEMETRY_BETA",
            "OTEL_LOGS_EXPORT_INTERVAL",
            "OTEL_METRICS_INCLUDE_REPOSITORY",
        ] {
            command.env_remove(name);
        }
        let output = command
            .args(args)
            .env("HOME", &self.0)
            .env("DOCKER_HOST", "unix:///nonexistent/brood.sock")
            .stdin(std::process::Stdio::null())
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
    // Verifies: OPS-telemetry-of-serve-and-workspaces
    let interval = "claude.telemetryLogInterval";
    let (ok, listed, _) = home.brood(&["settings", interval, "2000"]);
    assert!(ok);
    assert_eq!(row(&listed, interval), ["2000", "file"]);
    let (ok, _, stderr) = home.brood(&["settings", interval, "soon"]);
    assert!(!ok && stderr.contains("at least 1000"), "{stderr}");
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

#[test]
fn login_profiles_are_added_listed_and_never_removed_unasked() {
    let home = Home::new("logins");
    let (ok, _, stderr) = home.brood(&["logins", "add", "work"]);
    assert!(ok, "{stderr}");
    let folder = home.0.join(".config/brood/logins/work");
    std::fs::write(folder.join("gh/hosts.yml"), "oauth_token: secret").unwrap();
    let (ok, listed, stderr) = home.brood(&["logins"]);
    assert!(ok, "{stderr}");
    assert_eq!(row(&listed, "work"), ["-", "signed", "in"]);
    assert!(!listed.contains("secret"), "{listed}");
    let (ok, _, stderr) = home.brood(&["logins", "add", "host"]);
    assert!(!ok && stderr.contains("'host'"), "{stderr}");
    // Standard input is no terminal here, so nothing can be asked.
    let (ok, _, stderr) = home.brood(&["logins", "rm", "work"]);
    assert!(!ok && stderr.contains("--force"), "{stderr}");
    assert!(folder.exists());
    let (ok, listed, _) = home.brood(&["settings", "logins.default", "work"]);
    assert!(ok);
    assert_eq!(row(&listed, "logins.default"), ["work", "file"]);
    // The profile is looked up before the engine is.
    let source = home.0.join("src/alpha");
    std::fs::create_dir_all(&source).unwrap();
    std::fs::write(
        source.join(".devcontainer.json"),
        r#"{ "image": "debian" }"#,
    )
    .unwrap();
    let source = source.to_str().unwrap();
    let (ok, _, stderr) = home.brood(&["up", source, "--logins", "gone"]);
    assert!(!ok && stderr.contains("'gone'"), "{stderr}");
}

// Verifies: SEC-logins-given-by-trusted-sources API-settings-hold-without-restart
#[test]
fn a_source_is_trusted_and_taken_off_the_list() {
    let home = Home::new("trust");
    let listed = || row(&home.brood(&["settings"]).1, "logins.trusted").join(" ");
    assert_eq!(listed(), "{} built-in");
    let (ok, said, stderr) = home.brood(&["logins", "trust", "github.com/hivevm/*", "host"]);
    assert!(ok && said.contains("github.com/hivevm/*"), "{said}{stderr}");
    assert_eq!(listed(), r#"{"github.com/hivevm/*":"host"} file"#);
    for (args, says) in [
        (["github.com/*", "host"], "no trusted source"),
        (["github.com/hivevm/x", "absent"], "no login profile"),
    ] {
        let (ok, _, stderr) = home.brood(&["logins", "trust", args[0], args[1]]);
        assert!(!ok && stderr.contains(says), "{stderr}");
    }
    let (ok, _, stderr) = home.brood(&["logins", "untrust", "github.com/other"]);
    assert!(!ok && stderr.contains("not on the list"), "{stderr}");
    assert!(home.brood(&["logins", "untrust", "github.com/hivevm/*"]).0);
    assert_eq!(listed(), "{} built-in");
}
