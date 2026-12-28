//! `brood settings` lists, sets, and takes back the user's settings, and the other commands hold to
//! them.
//!
//! Verifies: API-settings-file-with-program-keys SEC-logins-host-or-none-chosen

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
    // Verifies: OPS-one-collector-shown-per-signal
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

// Verifies: SEC-logins-host-or-none-chosen API-settings-file-with-program-keys
#[test]
fn the_logins_of_a_folder_are_set_apart_and_logins_default_is_unknown() {
    let home = Home::new("login-keys");
    let (ok, listed, _) = home.brood(&["settings"]);
    assert!(ok);
    assert_eq!(row(&listed, "logins.claude"), ["on", "built-in"]);
    assert_eq!(row(&listed, "logins.gh"), ["auto", "built-in"]);
    assert!(!listed.contains("logins.default"), "{listed}");
    let (ok, listed, _) = home.brood(&["settings", "logins.gh", "off"]);
    assert!(ok);
    assert_eq!(row(&listed, "logins.gh"), ["off", "file"]);
    assert_eq!(row(&listed, "logins.claude"), ["on", "built-in"]);
    let (ok, listed, _) = home.brood(&["settings", "logins.claude", "off"]);
    assert!(ok);
    assert_eq!(row(&listed, "logins.gh"), ["off", "file"]);
    let (ok, _, stderr) = home.brood(&["settings", "logins.gh", "host"]);
    assert!(!ok && stderr.contains("auto or on or off"), "{stderr}");
    // The key of an older Brood is set by neither, and the file stays as it is.
    let file = home.0.join(".config/brood/settings.json");
    let before = std::fs::read_to_string(&file).unwrap();
    for value in ["host", "none"] {
        let (ok, _, stderr) = home.brood(&["settings", "logins.default", value]);
        assert!(
            !ok && stderr.contains("no setting is named 'logins.default'"),
            "{stderr}"
        );
    }
    assert_eq!(std::fs::read_to_string(&file).unwrap(), before);
    // A file that holds it is read with the two keys built in, and names it.
    home.write(r#"{ "logins.default": "none" }"#);
    let (ok, listed, stderr) = home.brood(&["settings"]);
    assert!(ok);
    assert_eq!(row(&listed, "logins.claude"), ["on", "built-in"]);
    assert_eq!(row(&listed, "logins.gh"), ["auto", "built-in"]);
    assert!(
        stderr.contains("'logins.default', which this brood does not know"),
        "{stderr}"
    );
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

// Verifies: SEC-logins-host-or-none-chosen
#[test]
fn brood_keeps_no_profiles_and_names_host_and_none() {
    let home = Home::new("logins");
    for args in [
        &["logins", "add", "work"][..],
        &["logins", "ls"],
        &["logins", "rm", "work"],
    ] {
        let (ok, _, stderr) = home.brood(args);
        assert!(
            !ok && stderr.contains("unrecognized subcommand"),
            "{args:?}: {stderr}"
        );
    }
    let (_, help, _) = home.brood(&["logins", "--help"]);
    assert!(
        !help.contains("add") && !help.contains("profile "),
        "{help}"
    );
    // The choice is read before the engine is.
    let source = home.0.join("src/alpha");
    std::fs::create_dir_all(&source).unwrap();
    std::fs::write(
        source.join(".devcontainer.json"),
        r#"{ "image": "debian" }"#,
    )
    .unwrap();
    let source = source.to_str().unwrap();
    for args in [
        &["up", source, "--logins", "work"][..],
        &["up", source, "--logins", "host:claude,work:gh"],
        &["logins", "trust", "github.com/hivevm/x", "work"],
    ] {
        let (ok, _, stderr) = home.brood(args);
        assert!(
            !ok && stderr.contains("keeps no profiles") && stderr.contains("host or none"),
            "{args:?}: {stderr}"
        );
    }
}

// Verifies: SEC-logins-host-or-none-chosen API-settings-file-with-program-keys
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
        (["github.com/hivevm/x", "absent"], "keeps no profiles"),
    ] {
        let (ok, _, stderr) = home.brood(&["logins", "trust", args[0], args[1]]);
        assert!(!ok && stderr.contains(says), "{stderr}");
    }
    let (ok, _, stderr) = home.brood(&["logins", "untrust", "github.com/other"]);
    assert!(!ok && stderr.contains("not on the list"), "{stderr}");
    assert!(home.brood(&["logins", "untrust", "github.com/hivevm/*"]).0);
    assert_eq!(listed(), "{} built-in");
}

// Verifies: SEC-git-config-in-a-volume API-settings-file-with-program-keys
#[test]
fn git_profiles_are_set_whole_and_one_in_use_is_kept() {
    let home = Home::new("git-profiles");
    let brood = home.0.join(".config/brood/git");
    let both = r#"{"work": {"name": "Me", "email": "me@work"}, "play": {"name": "Me", "email": "me@play", "signingKey": "0x3AA5C34371567BD2"}}"#;
    let (ok, listed, stderr) = home.brood(&["settings", "git.profiles", both]);
    assert!(ok, "{stderr}");
    assert_eq!(row(&listed, "git.profiles")[1..], ["file"]);
    // No file follows the change: a Workspace reads its git profile from its volume at its next
    // start (SEC-git-config-in-a-volume §12, §17).
    assert!(!brood.exists());
    let (ok, listed, _) = home.brood(&["settings", "git.default", "work"]);
    assert!(ok);
    assert_eq!(row(&listed, "git.default"), ["work", "file"]);
    // What breaks the rules is refused, and a private key is never shown.
    let private = r#"{"work": {"name": "Me", "email": "me@work", "signingKey": "-----BEGIN OPENSSH PRIVATE KEY-----\nb3BlbnNzaC1rZXk\n"}}"#;
    for (key, value, says) in [
        ("git.default", "home", "git.profiles"),
        ("git.default", "claude", "'claude'"),
        ("git.profiles", private, "private key"),
        (
            "git.profiles",
            r#"{"work": {"name": "Me"}}"#,
            "needs an email",
        ),
        ("logins.gh", "work", "logins.gh"),
    ] {
        let (ok, _, stderr) = home.brood(&["settings", key, value]);
        assert!(!ok && stderr.contains(says), "{key} {value}: {stderr}");
        assert!(!stderr.contains("b3BlbnNzaC1rZXk"), "{stderr}");
    }
    // The git profile git.default names stays; another stays while the engine cannot say who
    // names it.
    let one = r#"{"play": {"name": "Me", "email": "me@play"}}"#;
    let (ok, _, stderr) = home.brood(&["settings", "git.profiles", one]);
    assert!(
        !ok && stderr.contains("'work'") && stderr.contains("git.default"),
        "{stderr}"
    );
    let (ok, _, _) = home.brood(&["settings", "git.default", "none"]);
    assert!(ok);
    let (ok, _, stderr) = home.brood(&["settings", "git.profiles", one]);
    assert!(
        !ok && stderr.contains("'work'") && stderr.contains("engine"),
        "{stderr}"
    );
    let settings = home.0.join(".config/brood/settings.json");
    assert!(
        std::fs::read_to_string(settings)
            .unwrap()
            .contains("me@work")
    );
    // A choice of no git profile is refused by its name, before the engine.
    let folder = home.0.join("src/alpha");
    std::fs::create_dir_all(&folder).unwrap();
    std::fs::write(
        folder.join(".devcontainer.json"),
        r#"{ "image": "debian" }"#,
    )
    .unwrap();
    let (ok, _, stderr) = home.brood(&["up", folder.to_str().unwrap(), "--git", "home"]);
    assert!(
        !ok && stderr.contains("no git profile is named 'home'"),
        "{stderr}"
    );
}
