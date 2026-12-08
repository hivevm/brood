//! `portsAttributes` and `otherPortsAttributes`: how Brood forwards a port the Definition names
//! or a process in the container opens (API-daemon-holds-ports-both-ways §1, §5, §6, §7).

use serde_json::{Map, Value};

use crate::{DefinitionError, invalid};

/// What a holder does with a port it found listening (§5).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum OnAutoForward {
    /// Forwards it with a notice to the holder's user.
    #[default]
    Notify,
    /// As `Notify`; Brood opens no browser.
    OpenBrowser,
    /// As `Notify`; Brood opens no preview.
    OpenPreview,
    /// Forwards it without a notice.
    Silent,
    /// Does not forward it.
    Ignore,
}

impl OnAutoForward {
    const NAMES: [(&'static str, Self); 5] = [
        ("notify", Self::Notify),
        ("openBrowser", Self::OpenBrowser),
        ("openPreview", Self::OpenPreview),
        ("silent", Self::Silent),
        ("ignore", Self::Ignore),
    ];

    /// The value as the Definition writes it.
    pub fn name(self) -> &'static str {
        Self::NAMES
            .iter()
            .find(|(_, value)| *value == self)
            .map(|(name, _)| *name)
            .unwrap_or("notify")
    }

    /// Whether a port found is forwarded with a notice.
    pub fn notifies(self) -> bool {
        matches!(self, Self::Notify | Self::OpenBrowser | Self::OpenPreview)
    }
}

/// The protocol of a port: `http` and `https` are shown with it; `udp`, a value Brood adds to the
/// specification's, forwards its datagrams (§7).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PortProtocol {
    Http,
    Https,
    Udp,
}

impl PortProtocol {
    /// The value as the Definition writes it.
    pub fn name(self) -> &'static str {
        match self {
            Self::Http => "http",
            Self::Https => "https",
            Self::Udp => "udp",
        }
    }
}

/// The attributes of one port, or of every port no entry names.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct PortAttributes {
    pub label: Option<String>,
    pub on_auto_forward: OnAutoForward,
    /// Serve the port on the host at the same port or not at all (§6).
    pub require_local_port: bool,
    pub protocol: Option<PortProtocol>,
    /// Accepted and not acted on (§1).
    pub elevate_if_needed: bool,
}

/// The keys of an entry Brood reads; any other is refused by name (§1).
const KEYS: &[&str] = &[
    "label",
    "onAutoForward",
    "requireLocalPort",
    "protocol",
    "elevateIfNeeded",
];

impl PortAttributes {
    /// Reads an entry of `property`, refusing any key Brood does not read.
    fn parse(property: &str, value: &Value) -> Result<Self, DefinitionError> {
        let object = value
            .as_object()
            .ok_or_else(|| invalid(property, "an entry is no object"))?;
        let unknown: Vec<&str> = object
            .keys()
            .map(String::as_str)
            .filter(|key| !KEYS.contains(key))
            .collect();
        if !unknown.is_empty() {
            return Err(invalid(
                property,
                &format!("Brood does not interpret {}", unknown.join(", ")),
            ));
        }
        let text = |key: &str| -> Result<Option<&str>, DefinitionError> {
            match object.get(key) {
                None => Ok(None),
                Some(Value::String(text)) => Ok(Some(text)),
                Some(_) => Err(invalid(property, &format!("{key} is no string"))),
            }
        };
        let flag = |key: &str| -> Result<bool, DefinitionError> {
            match object.get(key) {
                None => Ok(false),
                Some(Value::Bool(flag)) => Ok(*flag),
                Some(_) => Err(invalid(
                    property,
                    &format!("{key} is neither true nor false"),
                )),
            }
        };
        let on_auto_forward = match text("onAutoForward")? {
            None => OnAutoForward::default(),
            Some(name) => OnAutoForward::NAMES
                .iter()
                .find(|(known, _)| *known == name)
                .map(|(_, value)| *value)
                .ok_or_else(|| {
                    invalid(
                        property,
                        &format!(
                            "onAutoForward '{name}' is none of notify, openBrowser, openPreview, \
                             silent, ignore"
                        ),
                    )
                })?,
        };
        let protocol = match text("protocol")? {
            None => None,
            Some("http") => Some(PortProtocol::Http),
            Some("https") => Some(PortProtocol::Https),
            Some("udp") => Some(PortProtocol::Udp),
            Some(other) => {
                return Err(invalid(
                    property,
                    &format!("protocol '{other}' is none of http, https, udp"),
                ));
            }
        };
        Ok(Self {
            label: text("label")?.map(str::to_string),
            on_auto_forward,
            require_local_port: flag("requireLocalPort")?,
            protocol,
            elevate_if_needed: flag("elevateIfNeeded")?,
        })
    }

    /// The entry as the Definition writes it, with the keys it sets.
    fn to_json(&self) -> Value {
        let mut object = Map::new();
        if let Some(label) = &self.label {
            object.insert("label".into(), label.clone().into());
        }
        if self.on_auto_forward != OnAutoForward::default() {
            object.insert("onAutoForward".into(), self.on_auto_forward.name().into());
        }
        if self.require_local_port {
            object.insert("requireLocalPort".into(), true.into());
        }
        if let Some(protocol) = self.protocol {
            object.insert("protocol".into(), protocol.name().into());
        }
        if self.elevate_if_needed {
            object.insert("elevateIfNeeded".into(), true.into());
        }
        Value::Object(object)
    }
}

/// `portsAttributes` by port or range, in the Definition's order, and `otherPortsAttributes`.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct PortsAttributes {
    /// Each entry with the ports it names, from and to, both included.
    pub entries: Vec<((u16, u16), PortAttributes)>,
    /// The attributes of every port no entry names.
    pub other: Option<PortAttributes>,
}

impl PortsAttributes {
    /// Reads `portsAttributes` and `otherPortsAttributes` of a Definition, or of a label.
    pub fn parse(object: &Map<String, Value>) -> Result<Self, DefinitionError> {
        let mut attributes = Self::default();
        if let Some(map) = object.get("portsAttributes") {
            let map = map
                .as_object()
                .ok_or_else(|| invalid("portsAttributes", "is no object"))?;
            for (key, value) in map {
                let range = port_range(key).ok_or_else(|| {
                    invalid(
                        "portsAttributes",
                        &format!(
                            "'{key}' is neither a port nor a range '<from>-<to>' of ports from 1 \
                             to 65535; brood forwards only ports of the container"
                        ),
                    )
                })?;
                attributes
                    .entries
                    .push((range, PortAttributes::parse("portsAttributes", value)?));
            }
        }
        if let Some(value) = object.get("otherPortsAttributes") {
            attributes.other = Some(PortAttributes::parse("otherPortsAttributes", value)?);
        }
        Ok(attributes)
    }

    /// Whether neither property is set.
    pub fn is_empty(&self) -> bool {
        self.entries.is_empty() && self.other.is_none()
    }

    /// The attributes of `port`: of the first entry that names it, else the other ports'.
    pub fn of(&self, port: u16) -> PortAttributes {
        self.entries
            .iter()
            .find(|((from, to), _)| (*from..=*to).contains(&port))
            .map(|(_, attributes)| attributes.clone())
            .or_else(|| self.other.clone())
            .unwrap_or_default()
    }

    /// Writes both properties into `object`, as a label records them (§2).
    pub fn insert_into(&self, object: &mut Map<String, Value>) {
        if !self.entries.is_empty() {
            let map: Map<String, Value> = self
                .entries
                .iter()
                .map(|((from, to), attributes)| {
                    let key = if from == to {
                        from.to_string()
                    } else {
                        format!("{from}-{to}")
                    };
                    (key, attributes.to_json())
                })
                .collect();
            object.insert("portsAttributes".into(), Value::Object(map));
        }
        if let Some(other) = &self.other {
            object.insert("otherPortsAttributes".into(), other.to_json());
        }
    }
}

/// A key of `portsAttributes`: a port, or a range `<from>-<to>` with `from` not above `to`.
fn port_range(key: &str) -> Option<(u16, u16)> {
    let port = |text: &str| text.trim().parse::<u16>().ok().filter(|p| *p != 0);
    match key.split_once('-') {
        None => port(key).map(|p| (p, p)),
        Some((from, to)) => {
            let (from, to) = (port(from)?, port(to)?);
            (from <= to).then_some((from, to))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keys_are_ports_or_ranges() {
        assert_eq!(port_range("3000"), Some((3000, 3000)));
        assert_eq!(port_range("40000-55000"), Some((40000, 55000)));
        assert_eq!(port_range("5-4"), None);
        assert_eq!(port_range("0"), None);
        assert_eq!(port_range("db:5432"), None);
        assert_eq!(port_range(".+\\/server.js"), None);
    }
}
