//! `hostRequirements`: the CPUs and memory a Definition asks of the host, which `brood up` checks
//! against the engine's; its storage and GPU are named as not acted on
//! (API-host-requirements-checked-not-enforced).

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
            "gpu" => {
                if gpu(value).map_err(invalid)? {
                    not_checked.push("hostRequirements.gpu".into());
                }
            }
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

/// Whether `gpu` asks for a GPU: `true`, `"optional"`, or an object of `cores` and `memory` do;
/// `false` does not. Any other value is refused.
fn gpu(value: &Value) -> Result<bool, String> {
    match value {
        Value::Bool(asks) => Ok(*asks),
        Value::String(text) if text == "optional" => Ok(true),
        Value::Object(object) => {
            for (key, value) in object {
                match key.as_str() {
                    "cores" if value.as_u64().is_some_and(|n| n > 0) => {}
                    "memory" if value.as_str().is_some_and(|text| size(text).is_ok()) => {}
                    "cores" | "memory" => {
                        return Err(format!("gpu.{key} {value} is no valid value"));
                    }
                    other => {
                        return Err(format!(
                            "gpu has the key '{other}'; it reads cores and memory"
                        ));
                    }
                }
            }
            Ok(true)
        }
        other => Err(format!(
            "gpu {other} is neither true, false, \"optional\", nor an object"
        )),
    }
}

/// A size as the specification writes one: a number of bytes, or one with `tb`, `gb`, `mb`, or
/// `kb`, each a power of 1024, as the reference implementation reads them.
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
        .unwrap_or((lower.as_str(), 1));
    let number: f64 = digits
        .parse()
        .ok()
        .filter(|n: &f64| n.is_finite() && *n > 0.0)
        .ok_or_else(|| format!("'{text}' is no size such as 8gb"))?;
    Ok((number * unit as f64) as u64)
}

#[cfg(test)]
mod tests {
    //! Verifies: API-host-requirements-checked-not-enforced G-23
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
        assert_eq!(size("8589934592").unwrap(), 8 << 30);
    }

    #[test]
    fn a_gpu_of_false_asks_for_nothing_and_one_of_another_form_is_refused() {
        let (_, not_checked) = read(Some(&serde_json::json!({ "gpu": false }))).unwrap();
        assert!(not_checked.is_empty(), "{not_checked:?}");
        for gpu in [
            serde_json::json!("optional"),
            serde_json::json!({ "cores": 2, "memory": "4gb" }),
        ] {
            let (_, not_checked) = read(Some(&serde_json::json!({ "gpu": gpu }))).unwrap();
            assert_eq!(not_checked, ["hostRequirements.gpu"]);
        }
        for gpu in [
            serde_json::json!(42),
            serde_json::json!("yes"),
            serde_json::json!({ "cores": 0 }),
            serde_json::json!({ "vram": "4gb" }),
        ] {
            let error = read(Some(&serde_json::json!({ "gpu": gpu }))).unwrap_err();
            assert!(error.to_string().contains("gpu"), "{error}");
        }
    }

    #[test]
    fn a_bad_value_or_key_is_refused_by_name() {
        for (value, named) in [
            (serde_json::json!({ "cpus": 0 }), "cpus 0"),
            (serde_json::json!({ "cpus": "2" }), "cpus \"2\""),
            (serde_json::json!({ "memory": "8 pb" }), "'8 pb'"),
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
