//! What a Definition asks of Brood beyond the ports it forwards: `appPort`
//! (API-host-browser-opened-for-ports §3), and `customizations.brood`, with the host's ports a
//! Workspace reaches (SEC-host-ports-reachable-from-workspace §3) and the host's display
//! (SEC-host-display-for-workspace §1).

use serde_json::{Map, Value};

use crate::DefinitionError;

/// A port of `appPort`: the port in the container, served at `host` on the host.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct AppPort {
    pub host: u16,
    pub container: u16,
}

/// What `customizations.brood` asks.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct BroodCustomizations {
    /// The ports of the host's loopback the Workspace reaches.
    pub host_ports: Vec<u16>,
    /// Whether the Workspace shows its windows on the host's display.
    pub display: bool,
}

fn invalid(property: &str, message: String) -> DefinitionError {
    DefinitionError::Invalid {
        property: property.into(),
        message,
    }
}

fn port(text: &str) -> Option<u16> {
    text.trim().parse::<u16>().ok().filter(|p| *p != 0)
}

/// Reads `appPort`: a port, a string of a port or of `<host>:<container>`, or a list of these.
pub(crate) fn app_ports(value: Option<&Value>) -> Result<Vec<AppPort>, DefinitionError> {
    let Some(value) = value else {
        return Ok(Vec::new());
    };
    let entries: Vec<&Value> = match value {
        Value::Array(list) => list.iter().collect(),
        other => vec![other],
    };
    let mut ports: Vec<AppPort> = Vec::new();
    for entry in entries {
        let read = match entry {
            Value::Number(n) => n
                .as_u64()
                .and_then(|p| u16::try_from(p).ok())
                .filter(|p| *p != 0)
                .map(|p| AppPort {
                    host: p,
                    container: p,
                }),
            Value::String(text) => match text.split_once(':') {
                Some((host, container)) => port(host).zip(port(container)).map(|(h, c)| AppPort {
                    host: h,
                    container: c,
                }),
                None => port(text).map(|p| AppPort {
                    host: p,
                    container: p,
                }),
            },
            _ => None,
        };
        let read = read.ok_or_else(|| {
            invalid(
                "appPort",
                format!(
                    "{entry} is neither a port from 1 to 65535 nor a string '<host>:<container>'"
                ),
            )
        })?;
        if ports.iter().any(|p| p.container == read.container) {
            return Err(invalid(
                "appPort",
                format!("names port {} of the container twice", read.container),
            ));
        }
        if ports.iter().any(|p| p.host == read.host) {
            return Err(invalid(
                "appPort",
                format!("names host port {} twice", read.host),
            ));
        }
        ports.push(read);
    }
    Ok(ports)
}

/// Reads `customizations.brood` of the Definition's object; the other tools' customizations stay
/// ignored.
pub(crate) fn customizations(
    object: &Map<String, Value>,
) -> Result<BroodCustomizations, DefinitionError> {
    let property = "customizations.brood";
    let Some(brood) = object.get("customizations").and_then(|c| c.get("brood")) else {
        return Ok(BroodCustomizations::default());
    };
    let brood = brood
        .as_object()
        .ok_or_else(|| invalid(property, "is no object".into()))?;
    let mut read = BroodCustomizations::default();
    for (key, value) in brood {
        match key.as_str() {
            "hostPorts" => {
                let list = value
                    .as_array()
                    .ok_or_else(|| invalid(property, "hostPorts is no list of ports".into()))?;
                for entry in list {
                    let port = entry
                        .as_u64()
                        .and_then(|p| u16::try_from(p).ok())
                        .filter(|p| *p != 0)
                        .ok_or_else(|| {
                            invalid(
                                property,
                                format!(
                                    "hostPorts holds {entry}, which is no port from 1 to 65535"
                                ),
                            )
                        })?;
                    if !read.host_ports.contains(&port) {
                        read.host_ports.push(port);
                    }
                }
            }
            "display" => {
                read.display = value
                    .as_bool()
                    .ok_or_else(|| invalid(property, format!("display {value} is no boolean")))?;
            }
            other => {
                return Err(invalid(
                    property,
                    format!(
                        "the key '{other}' is not interpreted by brood; it reads hostPorts and display"
                    ),
                ));
            }
        }
    }
    Ok(read)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    // Verifies: API-host-browser-opened-for-ports G-27
    #[test]
    fn app_port_is_read_in_each_form_and_another_is_refused() {
        let pair = |host, container| AppPort { host, container };
        assert_eq!(app_ports(Some(&json!(3000))).unwrap(), [pair(3000, 3000)]);
        assert_eq!(
            app_ports(Some(&json!("8080:80"))).unwrap(),
            [pair(8080, 80)]
        );
        assert_eq!(
            app_ports(Some(&json!([3000, "4000", "9000:90"]))).unwrap(),
            [pair(3000, 3000), pair(4000, 4000), pair(9000, 90)]
        );
        for bad in [
            json!(0),
            json!("x:1"),
            json!(true),
            json!([3000, "5:3000"]),
            json!(["8080:80", "8080:81"]),
        ] {
            let error = app_ports(Some(&bad)).unwrap_err().to_string();
            assert!(error.starts_with("appPort:"), "{error}");
        }
    }

    // Verifies: SEC-host-ports-reachable-from-workspace G-25 SEC-host-display-for-workspace G-26 API-subset-grown-by-accepted-adrs
    #[test]
    fn customizations_brood_reads_host_ports_and_display_and_refuses_another_key() {
        let object = |value: Value| value.as_object().unwrap().clone();
        let read = customizations(&object(json!({
            "customizations": { "vscode": { "x": 1 }, "brood": { "hostPorts": [9222, 9222, 5432], "display": true } }
        })))
        .unwrap();
        assert_eq!(read.host_ports, [9222, 5432]);
        assert!(read.display);
        assert_eq!(
            customizations(&object(json!({ "customizations": { "vscode": {} } }))).unwrap(),
            BroodCustomizations::default()
        );
        for bad in [
            json!({ "hostPorts": [0] }),
            json!({ "hostPorts": "9222" }),
            json!({ "display": "yes" }),
            json!({ "ports": [] }),
        ] {
            let error = customizations(&object(json!({ "customizations": { "brood": bad } })))
                .unwrap_err()
                .to_string();
            assert!(error.starts_with("customizations.brood:"), "{error}");
        }
    }
}
