//! The lifecycle commands of a Definition in their three forms.
//! Verifies: SEC-lifecycle-and-host-commands G-22 G-3 G-11

use std::path::Path;

use brood_devcontainer::{Command, resolve};

fn env(name: &str) -> Option<String> {
    (name == "HOME").then(|| "/home/me".to_string())
}

fn lifecycle_of(text: &str) -> Result<brood_devcontainer::Lifecycle, String> {
    let folder = Path::new("/src/alpha");
    resolve(
        folder,
        &folder.join(".devcontainer/devcontainer.json"),
        &format!(r#"{{ "image": "debian", {text} }}"#),
        &env,
    )
    .map(|d| d.lifecycle)
    .map_err(|e| e.to_string())
}

#[test]
fn the_three_forms_are_read_with_their_variables() {
    let lifecycle = lifecycle_of(
        r#""initializeCommand": "mkdir -p ${localEnv:HOME}/.claude",
           "onCreateCommand": ["echo", "${containerWorkspaceFolder}"],
           "postCreateCommand": { "a": "echo a", "b": ["echo", "b"] },
           "postStartCommand": "git config core.hooksPath .githooks""#,
    )
    .unwrap();
    assert_eq!(
        lifecycle.initialize,
        Some(Command::Shell("mkdir -p /home/me/.claude".into()))
    );
    assert_eq!(
        lifecycle.on_create,
        Some(Command::Exec(vec![
            "echo".into(),
            "/workspaces/alpha".into()
        ]))
    );
    assert_eq!(
        lifecycle.post_create,
        Some(Command::Parallel(vec![
            ("a".into(), Command::Shell("echo a".into())),
            ("b".into(), Command::Exec(vec!["echo".into(), "b".into()])),
        ]))
    );
    let create: Vec<&str> = lifecycle.create().iter().map(|(p, _)| *p).collect();
    assert_eq!(create, ["onCreateCommand", "postCreateCommand"]);
    assert_eq!(lifecycle.start()[0].0, "postStartCommand");
    assert_eq!(
        Command::Shell("x".into()).argv().unwrap(),
        ["/bin/sh", "-c", "x"]
    );
}

#[test]
fn a_bad_form_names_the_property_and_the_entry() {
    let error = lifecycle_of(r#""postCreateCommand": { "a": { "nested": "x" } }"#).unwrap_err();
    assert!(error.contains("postCreateCommand: a"), "{error}");
    let error = lifecycle_of(r#""onCreateCommand": []"#).unwrap_err();
    assert!(error.contains("onCreateCommand"), "{error}");
}

#[test]
fn the_commands_brood_does_not_run_stay_refused_by_name() {
    for property in ["updateContentCommand", "postAttachCommand", "waitFor"] {
        let error = lifecycle_of(&format!(r#""{property}": "x""#)).unwrap_err();
        assert!(error.contains(property), "{error}");
    }
}

// Verifies: SEC-lifecycle-and-host-commands
#[test]
fn a_command_shows_on_one_line_and_reads_like_no_other() {
    let shell = |text: &str| Command::Shell(text.into());
    assert_eq!(
        shell("rm -r /\r\u{1b}[2Kecho\u{202e} hi\n").to_string(),
        r#""rm -r /\r\u{1b}[2Kecho\u{202e} hi\n""#
    );
    let exec = Command::Exec(vec!["echo".into(), "a b".into()]);
    assert_eq!(exec.to_string(), r#"["echo", "a b"]"#);
    assert_ne!(shell(r#"["echo", "a b"]"#).to_string(), exec.to_string());
    let one = Command::Parallel(vec![(r#"a": "x", "b"#.into(), shell("y"))]);
    let two = Command::Parallel(vec![("a".into(), shell("x")), ("b".into(), shell("y"))]);
    assert_eq!(two.to_string(), r#"{"a": "x", "b": "y"}"#);
    assert_ne!(one.to_string(), two.to_string());
}
