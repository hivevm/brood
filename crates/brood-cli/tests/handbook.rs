//! The handbook names every command of `brood` in its table of commands, and every property of
//! `devcontainer.json` Brood reads in its table of properties, so that it does not fall behind the
//! tool it describes. No criterion asks for a handbook, so this cites none.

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
