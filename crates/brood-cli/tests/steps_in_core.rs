//! The structural test of the steps that stand once in brood-core: no source of brood-cli or
//! brood-api names a part of them, so each UI calls the one module that chains them.
//! Verifies: ARC-start-removal-steps-in-core

use std::path::{Path, PathBuf};

/// The parts of the steps that only brood-core may call, as a UI's source would name them, with
/// the whitespace taken out (ARC-start-removal-steps-in-core §5).
const PARTS: &[&str] = &[
    // The removal of a Workspace, and of its data of Claude Code.
    "workspace::remove(",
    "remove_after_workspace(",
    "claude_data::remove_of(",
    "claude_data::remove_kept(",
    "Kind::ClaudeData.remove(",
    "Kind::Git.remove(",
    "remove_volume(",
    // The steps before a start.
    "workspace::start(",
    "rebuild::rebuild(",
    ".settled()",
];

/// Each `.rs` file under `dir`, its subfolders included.
fn sources(dir: &Path) -> Vec<PathBuf> {
    let mut found = Vec::new();
    for entry in std::fs::read_dir(dir).unwrap().flatten() {
        let path = entry.path();
        if path.is_dir() {
            found.extend(sources(&path));
        } else if path.extension().is_some_and(|e| e == "rs") {
            found.push(path);
        }
    }
    found
}

/// Each part of `PARTS` that `text` names, without its whitespace.
fn named(text: &str) -> Vec<&'static str> {
    let plain: String = text.chars().filter(|c| !c.is_whitespace()).collect();
    PARTS
        .iter()
        .copied()
        .filter(|part| plain.contains(part))
        .collect()
}

#[test]
fn a_part_is_found_however_the_call_is_broken_across_lines() {
    let text = "brood_core::own_volume::Kind::ClaudeData\n    .remove(&backend, name)";
    assert_eq!(named(text), ["Kind::ClaudeData.remove("]);
    assert!(named("workspace::removal(&backend)").is_empty());
}

#[test]
fn neither_ui_names_a_part_of_the_steps_that_stand_in_core() {
    let crates = Path::new(env!("CARGO_MANIFEST_DIR")).parent().unwrap();
    let mut found = Vec::new();
    for ui in ["brood-cli", "brood-api"] {
        for file in sources(&crates.join(ui).join("src")) {
            let text = std::fs::read_to_string(&file).unwrap();
            for part in named(&text) {
                found.push(format!("{} names {part}", file.display()));
            }
        }
    }
    assert!(found.is_empty(), "{found:#?}");
}

/// The path functions of brood-core that a start composes its folder and name of, which only
/// `start_steps::named` may call for the preview (ARC-workspace-paths-and-clone-targets §2, §5).
const PATHS: &[&str] = &[
    "host_parent(",
    "source_folder(",
    "name_of_folder(",
    "repo_name(",
];

/// Each of `PATHS` that `text` names, without its whitespace.
fn paths_named(text: &str) -> Vec<&'static str> {
    let plain: String = text.chars().filter(|c| !c.is_whitespace()).collect();
    PATHS
        .iter()
        .copied()
        .filter(|path| plain.contains(path))
        .collect()
}

#[test]
fn the_start_preview_names_a_folder_by_the_function_the_start_names_it_by() {
    let crates = Path::new(env!("CARGO_MANIFEST_DIR")).parent().unwrap();
    let preview = crates.join("brood-api/src/start_preview.rs");
    let text = std::fs::read_to_string(&preview).unwrap();
    assert!(
        text.contains("start_steps::named("),
        "{}",
        preview.display()
    );
    assert_eq!(
        paths_named(&text),
        Vec::<&str>::new(),
        "{}",
        preview.display()
    );
}
