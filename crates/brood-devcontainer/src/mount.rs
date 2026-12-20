//! Mounts, in the string form of `docker run --mount` and the object form of the specification.

use crate::DefinitionError;

/// What a mount brings into the container.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MountKind {
    Bind,
    Volume,
    Tmpfs,
}

/// One mount of the container.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Mount {
    pub kind: MountKind,
    /// The host path of a bind mount, or the name of a volume; none for an anonymous volume or a
    /// tmpfs.
    pub source: Option<String>,
    pub target: String,
    pub read_only: bool,
    /// The folder inside a volume that the mount brings in, in place of the whole volume.
    /// Brood sets it for a clone in a volume; a Definition cannot.
    pub subpath: Option<String>,
    /// The options of a tmpfs (API-run-args-named-or-refused §2, §5).
    pub tmpfs: Tmpfs,
}

/// The options of a tmpfs mount; the engine's own where `None`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Tmpfs {
    /// Its mode, as `chmod` takes it.
    pub mode: Option<u32>,
    /// Its size in bytes.
    pub size: Option<u64>,
}

impl Tmpfs {
    /// The mode `text` names in octal, such as `1777`.
    pub(crate) fn mode_of(text: &str) -> Result<u32, String> {
        u32::from_str_radix(text, 8)
            .ok()
            .filter(|m| *m <= 0o7777)
            .ok_or_else(|| format!("'{text}' is no mode in octal, such as 1777"))
    }

    /// The size `text` names in bytes, or with a suffix `k`, `m`, or `g`.
    pub(crate) fn size_of(text: &str) -> Result<u64, String> {
        let lower = text.to_ascii_lowercase();
        let (digits, unit) = match lower.char_indices().last() {
            Some((at, 'k')) => (&lower[..at], 1 << 10),
            Some((at, 'm')) => (&lower[..at], 1 << 20),
            Some((at, 'g')) => (&lower[..at], 1 << 30),
            _ => (lower.as_str(), 1),
        };
        digits
            .parse::<u64>()
            .ok()
            .and_then(|n| n.checked_mul(unit))
            .ok_or_else(|| format!("'{text}' is no size, such as 64m"))
    }
}

impl Mount {
    /// The host path the mount reaches, where it reaches one: the source of a bind, as written, or
    /// the source of a volume that is an absolute path, which the engine mounts as it mounts a
    /// bind.
    pub fn host_path(&self) -> Option<&std::path::Path> {
        let source = std::path::Path::new(self.source.as_deref()?);
        match self.kind {
            MountKind::Bind => Some(source),
            // A volume's name holds no `/`; an absolute source names a host path.
            MountKind::Volume if source.is_absolute() => Some(source),
            MountKind::Volume | MountKind::Tmpfs => None,
        }
    }

    /// The entries of a mount's string form as written, a `${...}` whole: those that name its
    /// source, and the rest.
    pub(crate) fn split_source(text: &str) -> (Vec<&str>, Vec<&str>) {
        let mut entries = Vec::new();
        let (mut start, mut in_variable) = (0, false);
        for (at, c) in text.char_indices() {
            match c {
                '{' if text[..at].ends_with('$') => in_variable = true,
                '}' => in_variable = false,
                ',' if !in_variable => {
                    entries.push(&text[start..at]);
                    start = at + 1;
                }
                _ => {}
            }
        }
        entries.push(&text[start..]);
        entries.into_iter().partition(|entry| {
            let key = entry.split('=').next().unwrap_or_default().trim();
            matches!(key, "source" | "src")
        })
    }

    /// A mount in the string form `type=bind,source=/a,target=/b[,readonly]`. `property` names
    /// where it stands, for the message of a mount that Brood cannot read. Beside the mount stands
    /// the relabel option it carries, which Brood names and does not apply
    /// (SEC-selinux-off-and-no-relabel §9, §10).
    pub(crate) fn parse(
        text: &str,
        property: &str,
    ) -> Result<(Self, Option<String>), DefinitionError> {
        let invalid = |why: String| DefinitionError::Invalid {
            property: property.to_string(),
            message: format!("'{text}': {why}"),
        };
        let (mut kind, mut source, mut target, mut read_only) = (None, None, None, false);
        let mut tmpfs = Tmpfs::default();
        let mut relabel = None;
        for part in text.split(',').map(str::trim).filter(|p| !p.is_empty()) {
            let (key, value) = match part.split_once('=') {
                Some((k, v)) => (k.trim(), Some(v.trim())),
                None => (part, None),
            };
            match (key, value) {
                ("type", Some(v)) => {
                    kind = Some(Self::kind(v).ok_or_else(|| {
                        invalid(format!("the mount type '{v}' is not interpreted"))
                    })?)
                }
                ("source" | "src", Some(v)) => source = Some(v.to_string()),
                ("target" | "destination" | "dst", Some(v)) => target = Some(v.to_string()),
                ("readonly" | "ro", None | Some("true" | "1")) => read_only = true,
                ("readonly" | "ro", Some("false" | "0")) => read_only = false,
                // A hint for Docker Desktop on macOS that changes nothing in the container.
                ("consistency", Some(_)) => {}
                ("z" | "Z", None) | ("relabel", Some("shared" | "private")) => {
                    if let Some(first) = relabel.replace(part) {
                        return Err(invalid(format!(
                            "the mount options '{first}' and '{part}' both ask for a relabel"
                        )));
                    }
                }
                ("tmpfs-mode", Some(v)) => tmpfs.mode = Some(Tmpfs::mode_of(v).map_err(&invalid)?),
                ("tmpfs-size", Some(v)) => tmpfs.size = Some(Tmpfs::size_of(v).map_err(&invalid)?),
                _ => {
                    return Err(invalid(format!(
                        "the mount option '{part}' is not interpreted"
                    )));
                }
            }
        }
        let mut mount = Self::build(kind, source, target, read_only).map_err(&invalid)?;
        if tmpfs != Tmpfs::default() && mount.kind != MountKind::Tmpfs {
            return Err(invalid(
                "tmpfs-mode and tmpfs-size belong to a mount of type tmpfs".into(),
            ));
        }
        mount.tmpfs = tmpfs;
        if let Some(option) = relabel
            && mount.kind == MountKind::Tmpfs
        {
            return Err(invalid(format!(
                "the mount option '{option}' belongs to a bind or a volume, not to a tmpfs"
            )));
        }
        let relabel = relabel.map(|o| format!("the mount option '{o}' at {}", mount.target));
        Ok((mount, relabel))
    }

    /// A mount in the object form `{ "type": "bind", "source": "/a", "target": "/b" }`.
    pub(crate) fn from_object(
        object: &serde_json::Map<String, serde_json::Value>,
        property: &str,
        substitute: &dyn Fn(&str) -> Result<String, DefinitionError>,
    ) -> Result<Self, DefinitionError> {
        let invalid = |why: String| DefinitionError::Invalid {
            property: property.to_string(),
            message: why,
        };
        let (mut kind, mut source, mut target) = (None, None, None);
        for (key, value) in object {
            let text = value
                .as_str()
                .ok_or_else(|| invalid(format!("the mount's '{key}' is no string")))?;
            let text = substitute(text)?;
            match key.as_str() {
                "type" => {
                    kind = Some(Self::kind(&text).ok_or_else(|| {
                        invalid(format!("the mount type '{text}' is not interpreted"))
                    })?)
                }
                "source" => source = Some(text),
                "target" => target = Some(text),
                other => {
                    return Err(invalid(format!(
                        "the mount key '{other}' is not interpreted"
                    )));
                }
            }
        }
        Self::build(kind, source, target, false).map_err(invalid)
    }

    fn kind(text: &str) -> Option<MountKind> {
        match text {
            "bind" => Some(MountKind::Bind),
            "volume" => Some(MountKind::Volume),
            "tmpfs" => Some(MountKind::Tmpfs),
            _ => None,
        }
    }

    fn build(
        kind: Option<MountKind>,
        source: Option<String>,
        target: Option<String>,
        read_only: bool,
    ) -> Result<Self, String> {
        // Docker's own default for a mount without a type.
        let kind = kind.unwrap_or(MountKind::Volume);
        let target = target.ok_or("a mount needs a target")?;
        if kind == MountKind::Bind && source.is_none() {
            return Err("a bind mount needs a source".into());
        }
        Ok(Self {
            kind,
            source,
            target,
            read_only,
            subpath: None,
            tmpfs: Default::default(),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_string_form_reads_type_source_target_and_readonly() {
        let (mount, _) = Mount::parse(
            "type=bind, source=/home/me/.claude,target=/home/vscode/.claude,readonly,consistency=cached",
            "mounts",
        )
        .unwrap();
        assert_eq!(
            mount,
            Mount {
                kind: MountKind::Bind,
                source: Some("/home/me/.claude".into()),
                target: "/home/vscode/.claude".into(),
                read_only: true,
                subpath: None,
                tmpfs: Default::default(),
            }
        );
        let (volume, _) = Mount::parse("source=cache,dst=/cache", "mounts").unwrap();
        assert_eq!(volume.kind, MountKind::Volume);
    }

    #[test]
    fn a_mount_brood_cannot_read_is_refused_naming_the_part() {
        for (text, part) in [
            ("type=bind,target=/x", "a bind mount needs a source"),
            ("type=npipe,target=/x", "'npipe'"),
            ("type=volume,source=v", "needs a target"),
            (
                "type=bind,source=/a,target=/b,bind-propagation=shared",
                "'bind-propagation=shared'",
            ),
        ] {
            let error = Mount::parse(text, "mounts").unwrap_err().to_string();
            assert!(
                error.contains(part) && error.contains("mounts"),
                "{text}: {error}"
            );
        }
    }

    // Verifies: SEC-selinux-off-and-no-relabel G-11
    #[test]
    fn a_relabel_option_is_read_and_returned_beside_the_mount() {
        for kind in ["bind", "volume"] {
            let plain = format!("type={kind},source=/a,target=/b");
            let (mount, none) = Mount::parse(&plain, "mounts").unwrap();
            assert_eq!(none, None);
            for option in ["z", "Z", "relabel=shared", "relabel=private"] {
                let (read, relabel) = Mount::parse(&format!("{plain},{option}"), "mounts").unwrap();
                assert_eq!(read, mount, "{option}");
                let named = relabel.unwrap_or_else(|| panic!("{option}: not named"));
                assert!(
                    named.contains(&format!("'{option}'")) && named.contains("/b"),
                    "{named}"
                );
            }
        }
    }

    // Verifies: SEC-selinux-off-and-no-relabel G-11
    #[test]
    fn a_relabel_brood_cannot_read_is_refused_by_name() {
        for (text, parts) in [
            (
                "type=bind,source=/a,target=/b,relabel=no",
                &["'relabel=no'"][..],
            ),
            ("type=bind,source=/a,target=/b,relabel", &["'relabel'"]),
            ("type=tmpfs,target=/b,z", &["'z'", "not to a tmpfs"]),
            ("z,type=tmpfs,target=/b", &["'z'", "not to a tmpfs"]),
            ("type=bind,source=/a,target=/b,z,Z", &["'z' and 'Z'"]),
            ("type=bind,source=/a,target=/b,z,z", &["'z' and 'z'"]),
            (
                "type=bind,source=/a,target=/b,z,relabel=shared",
                &["'z'", "'relabel=shared'"],
            ),
        ] {
            let error = Mount::parse(text, "mounts").unwrap_err().to_string();
            for part in parts {
                assert!(error.contains(part), "{text}: {error}");
            }
        }
    }
}
