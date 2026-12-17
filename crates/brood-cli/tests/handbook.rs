//! The handbook names every command of `brood` in its table of commands, and every property of
//! `devcontainer.json` Brood reads in its table of properties, and every command that takes a
//! Workspace's name in its *Find and choose Workspaces*, and each of its `brood …` examples takes
//! a command, flags, and a count of positional arguments its command has, so that it does not fall
//! behind the tool it describes. No criterion asks for a handbook, so this cites none.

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
    named.extend(
        commands(&["logins"])
            .into_iter()
            .map(|c| format!("brood logins {c}")),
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

/// What `brood <path> -h` says the command takes.
struct Takes {
    /// Its subcommands, without `help`.
    subcommands: Vec<String>,
    /// Each flag, long and short, and whether it takes a value.
    flags: Vec<(String, bool)>,
    /// The fewest and the most positional arguments before a `--`.
    positionals: (usize, usize),
    /// Whether it takes arguments after a `--`.
    trailing: bool,
}

fn takes(path: &[String]) -> Takes {
    let output = Command::new(env!("CARGO_BIN_EXE_brood"))
        .args(path)
        .arg("-h")
        .output()
        .expect("run brood -h");
    let help = String::from_utf8(output.stdout).unwrap();
    let subcommands = if help.contains("Commands:\n") {
        commands(&path.iter().map(String::as_str).collect::<Vec<_>>())
    } else {
        Vec::new()
    };
    let flags = help
        .split("Options:\n")
        .nth(1)
        .expect("a list of options")
        .lines()
        .take_while(|line| !line.trim().is_empty())
        .flat_map(|line| {
            let spec = line.trim().split("  ").next().unwrap_or_default();
            let value = spec.contains('<');
            spec.split([',', ' '])
                .filter(|word| word.starts_with('-'))
                .map(move |word| (word.to_string(), value))
                .collect::<Vec<_>>()
        })
        .collect();
    let named: String = path.iter().map(|p| format!(" {p}")).collect();
    let usage = help
        .lines()
        .find_map(|line| line.strip_prefix("Usage: brood"))
        .and_then(|usage| usage.strip_prefix(&named))
        .expect("a usage line that names the command");
    let trailing = usage.contains(" -- ") || usage.contains(" [-- ");
    let before = usage.split(" -- ").next().unwrap().split(" [-- ").next();
    let mut positionals = (0, 0);
    for word in before.unwrap().split_whitespace() {
        let subcommand = word.ends_with("COMMAND>") || word.ends_with("COMMAND]");
        if word == "[OPTIONS]" || (subcommand && !subcommands.is_empty()) {
            continue;
        }
        if word.starts_with('<') {
            positionals.0 += 1;
        }
        positionals.1 = if word.ends_with("...") {
            usize::MAX
        } else {
            positionals.1 + 1
        };
    }
    Takes {
        subcommands,
        flags,
        positionals,
        trailing,
    }
}

/// Each `brood …` example of the handbook, with the line it starts on: a `$ brood` or `$(brood`
/// in a block of code, and a span of code that starts with `brood ` outside one.
fn examples() -> Vec<(usize, String)> {
    let mut found = Vec::new();
    let mut prose = String::new();
    let mut fenced = false;
    for (n, line) in HANDBOOK.lines().enumerate() {
        let trimmed = line.trim_start();
        if trimmed.starts_with("```") {
            fenced = !fenced;
        } else if fenced {
            let command = trimmed.strip_prefix("$ ").unwrap_or_default();
            let starts = command.match_indices("brood ").map(|(i, _)| i);
            for i in starts.filter(|&i| i == 0 || command[..i].ends_with("$(")) {
                found.push((n + 1, command[i..].to_string()));
            }
        } else {
            prose.push_str(line);
        }
        prose.push('\n');
    }
    let mut line = 1;
    for (i, part) in prose.split('`').enumerate() {
        let span = part.replace('\n', " ");
        if i % 2 == 1 && span.starts_with("brood ") {
            found.push((line, span));
        }
        line += part.matches('\n').count();
    }
    found
}

/// The words of an example after `brood`, as a shell splits them, up to a pipe, a `&`, a `;`, a
/// `)`, a redirection, or a comment. A placeholder such as `<folder or url>` or `[<name>]` is
/// one word. Each word comes with whether it was quoted.
fn words(example: &str) -> Vec<(String, bool)> {
    let mut words = Vec::new();
    let mut rest = example
        .strip_prefix("brood")
        .unwrap_or_default()
        .trim_start();
    while let Some(first) = rest.chars().next() {
        let end = match first {
            '|' | '&' | ';' | ')' | '>' | '#' => break,
            '"' | '\'' => rest[1..].find(first).map_or(rest.len(), |i| i + 2),
            '<' => rest.find('>').map_or(rest.len(), |i| i + 1),
            '[' => rest.find(']').map_or(rest.len(), |i| i + 1),
            _ => rest.find(char::is_whitespace).unwrap_or(rest.len()),
        };
        words.push((rest[..end].to_string(), matches!(first, '"' | '\'')));
        rest = rest[end..].trim_start();
    }
    words
}

/// What is wrong with an example's arguments, by what its command takes; `None` where nothing is.
/// A placeholder where a command is named, as in `brood <command> --help`, stands for any.
fn wrong(example: &str) -> Option<String> {
    let words = words(example);
    let mut path: Vec<String> = Vec::new();
    let mut command = takes(&path);
    let mut positionals = 0;
    let mut i = 0;
    while i < words.len() {
        let (word, quoted) = &words[i];
        let name = format!(
            "brood{}",
            path.iter().map(|p| format!(" {p}")).collect::<String>()
        );
        if word == "--" {
            if !command.trailing {
                return Some(format!("{name} takes nothing after --"));
            }
            break;
        } else if word.starts_with('-') && word.len() > 1 && !quoted {
            let flag = word.split('=').next().unwrap();
            let Some((_, value)) = command.flags.iter().find(|(f, _)| f == flag) else {
                return Some(format!("{name} has no flag {flag}"));
            };
            if *value && !word.contains('=') {
                i += 1;
            }
        } else if positionals == 0 && !command.subcommands.is_empty() {
            if word.starts_with('<') {
                return None;
            }
            if command.subcommands.contains(word) {
                path.push(word.clone());
                command = takes(&path);
            } else if path.is_empty() {
                return Some(format!("brood has no command {word}"));
            } else {
                positionals += 1;
            }
        } else {
            positionals += 1;
        }
        i += 1;
    }
    // An example without a positional argument names a command and its flags, as `brood up
    // --display` does; one with any is a call, and gives each the command requires.
    let (fewest, most) = command.positionals;
    let name = format!("brood {}", path.join(" "));
    if positionals > most {
        return Some(format!(
            "{name} takes at most {most} arguments, not {positionals}"
        ));
    }
    if positionals > 0 && positionals < fewest {
        return Some(format!(
            "{name} takes at least {fewest} arguments, not {positionals}"
        ));
    }
    None
}

#[test]
fn a_bad_example_is_named_for_what_is_wrong() {
    assert_eq!(
        wrong("brood rm alpha --no-such-flag").as_deref(),
        Some("brood rm has no flag --no-such-flag")
    );
    assert_eq!(
        wrong("brood rm alpha beta").as_deref(),
        Some("brood rm takes at most 1 arguments, not 2")
    );
    assert_eq!(
        wrong("brood no-such-command alpha").as_deref(),
        Some("brood has no command no-such-command")
    );
    assert_eq!(wrong("brood rm alpha --force"), None);
}

#[test]
fn every_example_takes_what_its_command_takes() {
    let examples = examples();
    assert!(examples.len() >= 50, "{examples:?}");
    let wrong: Vec<String> = examples
        .iter()
        .filter_map(|(line, example)| {
            wrong(example).map(|why| format!("docs/HANDBOOK.md:{line}: `{example}`: {why}"))
        })
        .collect();
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}
