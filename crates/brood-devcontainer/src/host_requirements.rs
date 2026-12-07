//! `hostRequirements`: the CPUs and memory a Definition asks of the host, which `brood up` checks
//! against the engine's; its storage and GPU are named as not acted on
//! (API-resource-limits-and-host-requirements).

use serde_json::Value;

use crate::DefinitionError;

/// What `hostRequirements` asks for that Brood checks.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct HostRequirements {
    /// The least number of CPUs.
    pub cpus: Option<u64>,
    /// The least memory, in bytes.
    pub memory: Option<u64>,
}

fn invalid(message: String) -> DefinitionError {
    DefinitionError::Invalid {
        property: "hostRequirements".into(),
        message,
    }
}

/// Reads `hostRequirements`; returns it with the keys Brood reads but does not check, `storage` and
/// `gpu`, as `hostRequirements.<key>`.
pub(crate) fn read(
    value: Option<&Value>,
) -> Result<(HostRequirements, Vec<String>), DefinitionError> {
    let mut requirements = HostRequirements::default();
    let mut not_checked = Vec::new();
    let Some(value) = value else {
        return Ok((requirements, not_checked));
    };
    let object = value
        .as_object()
        .ok_or_else(|| invalid("is no object".into()))?;
    for (key, value) in object {
        match key.as_str() {
            "cpus" => {
                requirements.cpus =
                    Some(value.as_u64().filter(|n| *n > 0).ok_or_else(|| {
                        invalid(format!("cpus {value} is no positive whole number"))
                    })?);
            }
            "memory" => {
                let text = value
                    .as_str()
                    .ok_or_else(|| invalid(format!("memory {value} is no string such as 8gb")))?;
                requirements.memory = Some(size(text).map_err(invalid)?);
            }
            "storage" => {
                let text = value
                    .as_str()
                    .ok_or_else(|| invalid(format!("storage {value} is no string such as 32gb")))?;
                size(text).map_err(invalid)?;
                not_checked.push("hostRequirements.storage".into());
            }
            "gpu" => not_checked.push("hostRequirements.gpu".into()),
            other => {
                return Err(invalid(format!(
                    "the key '{other}' is not interpreted by brood; it reads cpus, memory, \
                     storage, and gpu"
                )));
            }
        }
    }
    Ok((requirements, not_checked))
}

/// A size as the specification writes one: a number with `tb`, `gb`, `mb`, or `kb`, each a power
/// of 1024, as the reference implementation reads them.
fn size(text: &str) -> Result<u64, String> {
    let lower = text.trim().to_ascii_lowercase();
    let units: [(&str, u64); 4] = [
        ("tb", 1 << 40),
        ("gb", 1 << 30),
        ("mb", 1 << 20),
        ("kb", 1 << 10),
    ];
    let (digits, unit) = units
        .iter()
        .find_map(|(suffix, unit)| lower.strip_suffix(suffix).map(|d| (d.trim(), *unit)))
        .ok_or_else(|| format!("'{text}' is no size such as 8gb; it ends in tb, gb, mb, or kb"))?;
    let number: f64 = digits
        .parse()
        .ok()
        .filter(|n: &f64| n.is_finite() && *n > 0.0)
        .ok_or_else(|| format!("'{text}' is no size such as 8gb"))?;
    Ok((number * unit as f64) as u64)
}

#[cfg(test)]
mod tests {
    //! Verifies: API-resource-limits-and-host-requirements
    use super::*;

    #[test]
    fn cpus_and_memory_are_read_and_storage_and_gpu_named() {
        let value =
            serde_json::json!({ "cpus": 2, "memory": "8gb", "storage": "32gb", "gpu": true });
        let (requirements, not_checked) = read(Some(&value)).unwrap();
        assert_eq!(requirements.cpus, Some(2));
        assert_eq!(requirements.memory, Some(8 << 30));
        assert_eq!(
            not_checked,
            ["hostRequirements.gpu", "hostRequirements.storage"]
        );
        assert_eq!(size("1.5GB").unwrap(), 3 << 29);
        assert_eq!(size("512mb").unwrap(), 512 << 20);
    }

    #[test]
    fn a_bad_value_or_key_is_refused_by_name() {
        for (value, named) in [
            (serde_json::json!({ "cpus": 0 }), "cpus 0"),
            (serde_json::json!({ "cpus": "2" }), "cpus \"2\""),
            (serde_json::json!({ "memory": "8" }), "'8'"),
            (serde_json::json!({ "memory": "lots gb" }), "'lots gb'"),
            (serde_json::json!({ "network": 1 }), "'network'"),
            (serde_json::json!([]), "no object"),
        ] {
            let error = read(Some(&value)).unwrap_err().to_string();
            assert!(error.starts_with("hostRequirements:"), "{error}");
            assert!(error.contains(named), "{named}: {error}");
        }
    }
}
