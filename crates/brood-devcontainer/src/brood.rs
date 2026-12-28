//! What a Definition asks of Brood beyond the ports it forwards: `appPort`
//! (API-daemon-exposes-app-ports §13), and `customizations.brood`, with the host's ports a
//! Workspace reaches (SEC-host-ports-allowed-per-start §3) and the host's display
//! (SEC-host-display-only-where-asked §1).

use std::net::IpAddr;

use serde_json::{Map, Value};

use crate::DefinitionError;

/// A port of `appPort`: the port in the container, served at `host` on the host, on `address`
/// where it names one, else on the host's loopback (API-daemon-exposes-app-ports §13).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct AppPort {
    pub host: u16,
    pub container: u16,
    pub address: Option<IpAddr>,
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

/// The address of a triple `<address>:<host>:<container>`, and the pair after it: an IPv4 address,
/// or an IPv6 address in brackets. `Err` names why another address is refused; `Ok(None)` where
/// the text is no triple.
fn triple(text: &str) -> Result<Option<(IpAddr, &str)>, String> {
    if let Some(rest) = text.strip_prefix('[') {
        let Some((inside, pair)) = rest.split_once("]:") else {
            return Err(format!(
                "'{text}' holds no '[<IPv6 address>]:<host>:<container>'"
            ));
        };
        return match inside.parse::<std::net::Ipv6Addr>() {
            Ok(address) => Ok(Some((IpAddr::V6(address), pair))),
            Err(_) => Err(format!("'{inside}' is no IPv6 address")),
        };
    }
    match text.matches(':').count() {
        0 | 1 => Ok(None),
        2 => {
            let (address, pair) = text.split_once(':').expect("two colons");
            match address.parse::<std::net::Ipv4Addr>() {
                Ok(address) => Ok(Some((IpAddr::V4(address), pair))),
                Err(_) => Err(format!(
                    "'{address}' is no IP address; a host name is refused, name its address"
                )),
            }
        }
        _ => Err(format!(
            "'{text}' has too many colons; an IPv6 address stands in brackets, as '[::]:8080:80'"
        )),
    }
}

/// Reads `appPort`: a port, a string of a port, of `<host>:<container>`, or of
/// `<address>:<host>:<container>`, or a list of these (API-daemon-exposes-app-ports §13).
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
                    address: None,
                }),
            Value::String(text) => {
                let (address, text) = match triple(text) {
                    Ok(Some((address, pair))) => (Some(address), pair),
                    Ok(None) => (None, text.as_str()),
                    Err(why) => return Err(invalid("appPort", why)),
                };
                match text.split_once(':') {
                    Some((host, container)) => {
                        port(host).zip(port(container)).map(|(h, c)| AppPort {
                            host: h,
                            container: c,
                            address,
                        })
                    }
                    None if address.is_none() => port(text).map(|p| AppPort {
                        host: p,
                        container: p,
                        address,
                    }),
                    None => None,
                }
            }
            _ => None,
        };
        let read = read.ok_or_else(|| {
            invalid(
                "appPort",
                format!(
                    "{entry} is neither a port from 1 to 65535 nor a string '<host>:<container>' \
                     or '<address>:<host>:<container>'"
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

    // Verifies: API-daemon-exposes-app-ports G-24
    #[test]
    fn app_port_is_read_in_each_form_and_another_is_refused() {
        let pair = |host, container| AppPort {
            host,
            container,
            address: None,
        };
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

    // Verifies: API-daemon-exposes-app-ports
    #[test]
    fn app_port_names_an_ip_address_and_refuses_a_host_name_and_a_bare_ipv6() {
        let at = |address: &str, host, container| AppPort {
            host,
            container,
            address: Some(address.parse().unwrap()),
        };
        assert_eq!(
            app_ports(Some(&json!("0.0.0.0:4320:4320"))).unwrap(),
            [at("0.0.0.0", 4320, 4320)]
        );
        assert_eq!(
            app_ports(Some(&json!(["[::]:8080:80", "192.168.1.5:9000:90", 3000]))).unwrap(),
            [
                at("::", 8080, 80),
                at("192.168.1.5", 9000, 90),
                AppPort {
                    host: 3000,
                    container: 3000,
                    address: None
                }
            ]
        );
        for (bad, says) in [
            (json!("myhost:80:80"), "host name"),
            (json!(":::80:80"), "brackets"),
            (json!("[::1:80:80"), "IPv6"),
            (json!("[nope]:80:80"), "no IPv6"),
            (json!("0.0.0.0:80"), "neither a port"),
            (json!("0.0.0.0:80:0"), "neither a port"),
            // One host port twice, whatever the addresses.
            (json!(["0.0.0.0:80:80", "127.0.0.1:80:81"]), "twice"),
        ] {
            let error = app_ports(Some(&bad)).unwrap_err().to_string();
            assert!(
                error.starts_with("appPort:") && error.contains(says),
                "{bad}: {error}"
            );
        }
    }

    // Verifies: SEC-host-ports-allowed-per-start G-27 SEC-host-display-only-where-asked G-28
    // Verifies: API-definition-subset-grown-by-adrs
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
