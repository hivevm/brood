//! The handbook names every command of `brood` in its table of commands, and every property of
//! `devcontainer.json` Brood reads in its table of properties, and every command that takes a
//! Workspace's name in its *Find and choose Workspaces*, so that it does not fall behind the tool
//! it describes. No criterion asks for a handbook, so this cites none.

use std::process::Command;

const HANDBOOK: &str = include_str!("../../../docs/HANDBOOK.md");

/// The rows of the handbook's tables: its lines that start with `| `.
fn rows() -> Vec<&'static str> {
    HANDBOOK.lines().filter(|l| l.starts_with("| ")).collect()
}

/// The commands `help` lists under `Commands:`, each the first word of its line, without `help`.
fn commands(args: &[&str]) -> Vec<String> {
    let output = Command::new(env!("CARGO_BIN_EXE_brood"))
        .args(args)
        .arg("--help")
        .output()
        .expect("run brood --help");
    let help = String::from_utf8(output.stdout).unwrap();
    help.split("Commands:\n")
        .nth(1)
        .expect("a list of commands")
        .lines()
        .take_while(|line| !line.trim().is_empty())
        .filter_map(|line| line.split_whitespace().next().map(String::from))
        .filter(|command| command != "help")
        .collect()
}

/// The names in the array of the constant `name` in `brood-devcontainer`'s source.
fn listed(name: &str) -> Vec<String> {
    let source = include_str!("../../brood-devcontainer/src/lib.rs");
    let array = source
        .split(&format!("pub const {name}: &[&str] = &["))
        .nth(1)
        .and_then(|rest| rest.split("];").next())
        .unwrap_or_else(|| panic!("{name} in brood-devcontainer"));
    array
        .split('"')
        .skip(1)
        .step_by(2)
        .map(String::from)
        .collect()
}

#[test]
fn the_handbook_names_every_command() {
    let mut named: Vec<String> = commands(&[])
        .into_iter()
        .map(|c| format!("brood {c}"))
        .collect();
    assert!(named.len() >= 15, "{named:?}");
    named.extend(
        commands(&["daemon"])
            .into_iter()
            .map(|c| format!("brood daemon {c}")),
    );
    let missing: Vec<&String> = named
        .iter()
        .filter(|c| !rows().iter().any(|r| r.starts_with(&format!("| `{c}"))))
        .collect();
    assert!(missing.is_empty(), "docs/HANDBOOK.md names no {missing:?}");
}

#[test]
fn the_handbook_names_every_property_brood_reads() {
    let mut properties = Vec::new();
    for list in ["SUBSET", "NOT_ACTED_ON", "IGNORED"] {
        let names = listed(list);
        assert!(!names.is_empty(), "{list} is empty");
        properties.extend(names);
    }
    let missing: Vec<&String> = properties
        .iter()
        .filter(|p| {
            !rows().iter().any(|r| {
                let first = r.split(" | ").next().unwrap_or_default();
                first.contains(&format!("`{p}`"))
            })
        })
        .collect();
    assert!(missing.is_empty(), "docs/HANDBOOK.md names no {missing:?}");
}

/// The text of the handbook's section `heading`, up to the next heading.
fn section(heading: &str) -> &'static str {
    HANDBOOK
        .split(&format!("\n{heading}\n"))
        .nth(1)
        .and_then(|rest| rest.split("\n#").next())
        .unwrap_or_else(|| panic!("docs/HANDBOOK.md has no {heading}"))
}

#[test]
fn find_and_choose_workspaces_names_every_command_that_takes_a_workspaces_name() {
    let taking: Vec<String> = commands(&[])
        .into_iter()
        .filter(|c| {
            let output = Command::new(env!("CARGO_BIN_EXE_brood"))
                .args([c.as_str(), "--help"])
                .output()
                .expect("run brood <command> --help");
            String::from_utf8(output.stdout)
                .unwrap()
                .contains("Workspace's name, else")
        })
        .map(|c| format!("brood {c}"))
        .collect();
    for c in [
        "brood ping",
        "brood restart-server",
        "brood shell",
        "brood exec",
        "brood claude",
        "brood sessions",
        "brood attach",
        "brood kill",
        "brood forward",
        "brood stats",
        "brood task",
        "brood launch",
    ] {
        assert!(
            taking.iter().any(|t| t == c),
            "{c} takes no Workspace's name: {taking:?}"
        );
    }
    let text = section("### Find and choose Workspaces");
    assert!(text.contains("Workspace's name"), "{text}");
    let missing: Vec<&String> = taking
        .iter()
        .filter(|c| !text.contains(&format!("`{c}`")))
        .collect();
    assert!(
        missing.is_empty(),
        "docs/HANDBOOK.md's Find and choose Workspaces names no {missing:?}"
    );
}
