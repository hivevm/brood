//! The run arguments of a named list, each read into what the engine's API takes
//! (API-run-args-and-host-requirements), its limits of memory and CPUs included
//! (API-run-args-and-host-requirements §6). `--security-opt` is read and not applied
//! (API-security-opt-read-not-applied).

use serde_json::Value;

use std::collections::BTreeMap;

use crate::DefinitionError;
use crate::mount::Tmpfs;

/// What the run arguments ask of the container.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct RunArgs {
    /// The lines of the hosts file, `<name>:<address>`, the address `host-gateway` included.
    pub add_hosts: Vec<String>,
    /// Whether the container shares the host's network.
    pub host_network: bool,
    /// The limit of processes; `-1` for none.
    pub pids_limit: Option<i64>,
    pub hostname: Option<String>,
    /// Each tmpfs by its path, with its options as `docker run --tmpfs` takes them: `mode`, `size`,
    /// and the flags of `TMPFS_PAIRS`. Where a pair is not named, the engine's own default holds.
    pub tmpfs: BTreeMap<String, String>,
    /// The limit of memory, in bytes.
    pub memory: Option<i64>,
    /// The limit of memory and swap together, in bytes; `-1` for no limit of swap.
    pub memory_swap: Option<i64>,
    /// The limit of CPUs, in billionths of a CPU, as the engine takes it.
    pub nano_cpus: Option<i64>,
}

/// Read and not applied, whatever its value (API-security-opt-read-not-applied §1, §2).
const SECURITY_OPT: &str = "--security-opt";

/// The flags Brood reads (§2).
const FLAGS: &[&str] = &[
    "--add-host",
    "--network",
    "--pids-limit",
    "--hostname",
    "--tmpfs",
    "--memory",
    "--memory-swap",
    "--cpus",
    SECURITY_OPT,
];

/// The flags of a tmpfs Brood passes to the engine, each beside its opposite
/// (API-tmpfs-flags-passed-on §1, §3).
const TMPFS_PAIRS: [[&str; 2]; 4] = [
    ["rw", "ro"],
    ["exec", "noexec"],
    ["suid", "nosuid"],
    ["dev", "nodev"],
];

fn invalid(message: String) -> DefinitionError {
    DefinitionError::Invalid {
        property: "runArgs".into(),
        message,
    }
}

/// Reads `runArgs`, its elements substituted by `substitute`, into what it asks of the container
/// (§1 to §3), and a line for each argument it does not apply
/// (API-security-opt-read-not-applied §3).
pub(crate) fn read(
    value: Option<&Value>,
    substitute: &dyn Fn(&str) -> Result<String, DefinitionError>,
) -> Result<(RunArgs, Vec<String>), DefinitionError> {
    let mut args = RunArgs::default();
    let mut not_applied = Vec::new();
    let Some(value) = value else {
        return Ok((args, not_applied));
    };
    let list = value
        .as_array()
        .ok_or_else(|| invalid("is no array".into()))?;
    let mut elements = Vec::new();
    for element in list {
        let text = element
            .as_str()
            .ok_or_else(|| invalid("an element is no string".into()))?;
        elements.push(substitute(text)?);
    }
    let mut rest = elements.iter();
    while let Some(element) = rest.next() {
        let (flag, value) = match element.split_once('=') {
            Some((flag, value)) => (flag, value.to_string()),
            None => (element.as_str(), String::new()),
        };
        if !FLAGS.contains(&flag) {
            return Err(invalid(format!(
                "the run argument '{element}' is not interpreted by brood; it reads {}",
                FLAGS.join(", ")
            )));
        }
        let value = if element.contains('=') {
            value
        } else {
            rest.next()
                .cloned()
                .ok_or_else(|| invalid(format!("{flag} names no value")))?
        };
        let refuse = |why: &str| invalid(format!("{flag} {value}: {why}"));
        match flag {
            "--add-host" => {
                let (name, address) = value
                    .split_once(':')
                    .filter(|(n, a)| !n.is_empty() && !a.is_empty())
                    .ok_or_else(|| refuse("names no <name>:<address>"))?;
                let bare = address.trim_start_matches('[').trim_end_matches(']');
                if address != "host-gateway" && bare.parse::<std::net::IpAddr>().is_err() {
                    return Err(refuse(
                        "the address is neither an IP address nor host-gateway",
                    ));
                }
                args.add_hosts.push(format!("{name}:{bare}"));
            }
            "--network" => {
                if value != "host" {
                    return Err(refuse("brood interprets only the host's network"));
                }
                args.host_network = true;
            }
            "--pids-limit" => {
                let limit = value
                    .parse::<i64>()
                    .ok()
                    .filter(|n| *n > 0 || *n == -1)
                    .ok_or_else(|| refuse("is neither a positive number nor -1"))?;
                args.pids_limit = Some(limit);
            }
            "--memory" => {
                args.memory = Some(memory(&value).map_err(|why| refuse(&why))?);
            }
            "--memory-swap" => {
                args.memory_swap = Some(if value == "-1" {
                    -1
                } else {
                    memory(&value).map_err(|why| refuse(&why))?
                });
            }
            "--cpus" => {
                let cpus = value
                    .parse::<f64>()
                    .ok()
                    .filter(|c| c.is_finite() && *c > 0.0 && *c <= 4096.0)
                    .ok_or_else(|| refuse("is no positive number of CPUs, such as 1.5"))?;
                args.nano_cpus = Some((cpus * 1e9).round() as i64);
            }
            "--hostname" => {
                if value.is_empty() || value.contains(char::is_whitespace) {
                    return Err(refuse("is no hostname"));
                }
                args.hostname = Some(value.clone());
            }
            SECURITY_OPT => {
                if value.is_empty() {
                    return Err(invalid(format!("{flag} names no value")));
                }
                not_applied.push(format!("the run argument {flag} {value}"));
            }
            _ => {
                let (path, options) = tmpfs(&value).map_err(|why| refuse(&why))?;
                if args.tmpfs.insert(path, options).is_some() {
                    return Err(refuse("names a path a tmpfs is mounted at already"));
                }
            }
        }
    }
    if let Some(swap) = args.memory_swap.filter(|swap| *swap != -1) {
        let Some(memory) = args.memory else {
            return Err(invalid(format!(
                "--memory-swap {swap} needs --memory, which it bounds from below"
            )));
        };
        if swap < memory {
            return Err(invalid(format!(
                "--memory-swap {swap} is less than --memory {memory}; it counts memory and swap \
                 together"
            )));
        }
    }
    Ok((args, not_applied))
}

/// A size of memory as `docker run --memory` takes it: a number of bytes, or with a suffix `b`,
/// `k`, `m`, or `g`, the last three optionally followed by `b`.
fn memory(text: &str) -> Result<i64, String> {
    let lower = text.to_ascii_lowercase();
    let trimmed = lower.strip_suffix('b').unwrap_or(&lower);
    Tmpfs::size_of(trimmed)
        .ok()
        .filter(|n| *n > 0)
        .and_then(|n| i64::try_from(n).ok())
        .ok_or_else(|| format!("'{text}' is no size of memory, such as 512m or 4g"))
}

/// The path and options `<path>[:<options>]` names: `mode` and `size` (§2), and at most one flag of
/// each pair of `TMPFS_PAIRS`, since the engines disagree on a second one
/// (API-tmpfs-flags-passed-on §3).
fn tmpfs(value: &str) -> Result<(String, String), String> {
    let (target, options) = value.split_once(':').unwrap_or((value, ""));
    if !target.starts_with('/') {
        return Err("names no absolute path".into());
    }
    let mut named: [Option<&str>; TMPFS_PAIRS.len()] = Default::default();
    for option in options.split(',').filter(|o| !o.is_empty()) {
        if let Some(pair) = TMPFS_PAIRS.iter().position(|p| p.contains(&option)) {
            match named[pair].replace(option) {
                None => continue,
                Some(first) if first == option => {
                    return Err(format!("names the tmpfs option '{option}' twice"));
                }
                Some(first) => {
                    return Err(format!(
                        "names the tmpfs options '{first}' and '{option}', of which it takes one"
                    ));
                }
            }
        }
        match option.split_once('=') {
            Some(("mode", v)) => {
                Tmpfs::mode_of(v)?;
            }
            Some(("size", v)) => {
                Tmpfs::size_of(v)?;
            }
            _ => {
                return Err(format!(
                    "the tmpfs option '{option}' is not interpreted; brood reads mode, size, {}",
                    TMPFS_PAIRS.concat().join(", ")
                ));
            }
        }
    }
    Ok((target.to_string(), options.to_string()))
}
