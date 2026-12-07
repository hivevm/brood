//! The run arguments of a named list, each read into what the engine's API takes
//! (API-run-args-from-named-list).

use serde_json::Value;

use crate::DefinitionError;
use crate::mount::{Mount, MountKind, Tmpfs};

/// What the run arguments ask of the container, `--tmpfs` aside, which is a mount.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct RunArgs {
    /// The lines of the hosts file, `<name>:<address>`, the address `host-gateway` included.
    pub add_hosts: Vec<String>,
    /// Whether the container shares the host's network.
    pub host_network: bool,
    /// The limit of processes; `-1` for none.
    pub pids_limit: Option<i64>,
    pub hostname: Option<String>,
}

/// The flags Brood interprets (§2).
const FLAGS: &[&str] = &[
    "--add-host",
    "--network",
    "--pids-limit",
    "--hostname",
    "--tmpfs",
];

fn invalid(message: String) -> DefinitionError {
    DefinitionError::Invalid {
        property: "runArgs".into(),
        message,
    }
}

/// Reads `runArgs`, its elements substituted by `substitute`, into what it asks of the container
/// and the tmpfs mounts it names (§1 to §3).
pub(crate) fn read(
    value: Option<&Value>,
    substitute: &dyn Fn(&str) -> Result<String, DefinitionError>,
) -> Result<(RunArgs, Vec<Mount>), DefinitionError> {
    let mut args = RunArgs::default();
    let mut mounts = Vec::new();
    let Some(value) = value else {
        return Ok((args, mounts));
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
            "--hostname" => {
                if value.is_empty() || value.contains(char::is_whitespace) {
                    return Err(refuse("is no hostname"));
                }
                args.hostname = Some(value.clone());
            }
            _ => mounts.push(tmpfs(&value).map_err(|why| refuse(&why))?),
        }
    }
    Ok((args, mounts))
}

/// The tmpfs mount `<path>[:<options>]` names, its options `mode` and `size` (§2).
fn tmpfs(value: &str) -> Result<Mount, String> {
    let (target, options) = value.split_once(':').unwrap_or((value, ""));
    if !target.starts_with('/') {
        return Err("names no absolute path".into());
    }
    let mut tmpfs = Tmpfs::default();
    for option in options.split(',').filter(|o| !o.is_empty()) {
        match option.split_once('=') {
            Some(("mode", v)) => tmpfs.mode = Some(Tmpfs::mode_of(v)?),
            Some(("size", v)) => tmpfs.size = Some(Tmpfs::size_of(v)?),
            _ => {
                return Err(format!(
                    "the tmpfs option '{option}' is not interpreted; brood reads mode and size"
                ));
            }
        }
    }
    Ok(Mount {
        kind: MountKind::Tmpfs,
        source: None,
        target: target.to_string(),
        read_only: false,
        subpath: None,
        tmpfs,
    })
}
