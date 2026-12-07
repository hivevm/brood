//! The image of a Definition built from its Dockerfile, under a tag hashed from what it is built
//! from (ARC-images-built-from-dockerfile).

use std::io::Read;
use std::os::unix::fs::PermissionsExt;
use std::path::Path;

use brood_devcontainer::{Build, Definition};
use sha2::{Digest, Sha256};

use crate::workspace::{Phase, Progress};
use crate::{Backend, CoreError, git};

/// The repository of the images Brood builds (§4).
pub const REPOSITORY: &str = "brood-build";

/// One entry of a build's context: its path, `/`-separated and relative to the context, its mode,
/// and what it is.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Entry {
    pub path: String,
    pub mode: u32,
    pub kind: Kind,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Kind {
    Folder,
    File(Vec<u8>),
    /// A symbolic link, by its target.
    Link(String),
}

fn io(path: &Path, e: std::io::Error) -> CoreError {
    CoreError::Workspace(format!("{}: {e}", path.display()))
}

/// The entries of the folder `dir`, in the order of their paths. A symbolic link stays a link;
/// what is neither a folder, a file, nor a link is left out.
pub fn read_folder(dir: &Path) -> Result<Vec<Entry>, CoreError> {
    let mut entries = Vec::new();
    let mut pending = vec![(dir.to_path_buf(), String::new())];
    while let Some((folder, prefix)) = pending.pop() {
        for item in std::fs::read_dir(&folder).map_err(|e| io(&folder, e))? {
            let item = item.map_err(|e| io(&folder, e))?;
            let path = item.path();
            let name = item.file_name().to_string_lossy().into_owned();
            let relative = format!("{prefix}{name}");
            let meta = std::fs::symlink_metadata(&path).map_err(|e| io(&path, e))?;
            let mode = meta.permissions().mode() & 0o7777;
            let kind = if meta.is_dir() {
                pending.push((path.clone(), format!("{relative}/")));
                Kind::Folder
            } else if meta.is_file() {
                Kind::File(std::fs::read(&path).map_err(|e| io(&path, e))?)
            } else if meta.file_type().is_symlink() {
                let target = std::fs::read_link(&path).map_err(|e| io(&path, e))?;
                Kind::Link(target.to_string_lossy().into_owned())
            } else {
                continue;
            };
            entries.push(Entry {
                path: relative,
                mode,
                kind,
            });
        }
    }
    entries.sort_by(|a, b| a.path.cmp(&b.path));
    Ok(entries)
}

/// The entries of `archive`, the engine's archive of a folder, whose entries start with the
/// folder's own name, in the order of their paths.
pub fn read_archive(archive: &[u8]) -> Result<Vec<Entry>, CoreError> {
    let mut entries = Vec::new();
    let mut tar = tar::Archive::new(archive);
    for item in tar.entries().map_err(CoreError::Io)? {
        let mut item = item.map_err(CoreError::Io)?;
        let path = item
            .path()
            .map_err(CoreError::Io)?
            .to_string_lossy()
            .into_owned();
        // The folder's own name comes first; the context starts below it.
        let Some((_, relative)) = path.trim_end_matches('/').split_once('/') else {
            continue;
        };
        let header = item.header();
        let mode = header.mode().map_err(CoreError::Io)? & 0o7777;
        let kind = match header.entry_type() {
            tar::EntryType::Directory => Kind::Folder,
            tar::EntryType::Regular => {
                let mut bytes = Vec::new();
                item.read_to_end(&mut bytes).map_err(CoreError::Io)?;
                Kind::File(bytes)
            }
            tar::EntryType::Symlink => Kind::Link(
                item.link_name()
                    .map_err(CoreError::Io)?
                    .map(|l| l.to_string_lossy().into_owned())
                    .unwrap_or_default(),
            ),
            _ => continue,
        };
        entries.push(Entry {
            path: relative.to_string(),
            mode,
            kind,
        });
    }
    entries.sort_by(|a, b| a.path.cmp(&b.path));
    Ok(entries)
}

/// The tar archive of `entries`, the same bytes for the same entries: owned by root, dated 0.
pub fn archive(entries: &[Entry]) -> Result<Vec<u8>, CoreError> {
    let mut tar = tar::Builder::new(Vec::new());
    for entry in entries {
        let mut header = tar::Header::new_gnu();
        header.set_mode(entry.mode);
        header.set_uid(0);
        header.set_gid(0);
        header.set_mtime(0);
        match &entry.kind {
            Kind::Folder => {
                header.set_entry_type(tar::EntryType::Directory);
                header.set_size(0);
                tar.append_data(&mut header, format!("{}/", entry.path), std::io::empty())
            }
            Kind::File(bytes) => {
                header.set_entry_type(tar::EntryType::Regular);
                header.set_size(bytes.len() as u64);
                tar.append_data(&mut header, &entry.path, bytes.as_slice())
            }
            Kind::Link(target) => {
                header.set_entry_type(tar::EntryType::Symlink);
                header.set_size(0);
                tar.append_link(&mut header, &entry.path, target)
            }
        }
        .map_err(CoreError::Io)?;
    }
    tar.into_inner().map_err(CoreError::Io)
}

/// The tag of the image built from the Dockerfile at `dockerfile` in `entries`: the SHA-256 over
/// the Dockerfile's path and the entries' paths, modes, and contents, in order (§4).
pub fn tag(dockerfile: &str, entries: &[Entry]) -> String {
    let mut hash = Sha256::new();
    hash.update(b"dockerfile\0");
    hash.update(dockerfile.as_bytes());
    for entry in entries {
        hash.update(b"\0entry\0");
        hash.update(entry.path.as_bytes());
        hash.update(format!("\0{:o}\0", entry.mode).as_bytes());
        match &entry.kind {
            Kind::Folder => hash.update(b"folder"),
            Kind::File(bytes) => {
                hash.update(format!("file {}\0", bytes.len()).as_bytes());
                hash.update(bytes);
            }
            Kind::Link(target) => {
                hash.update(b"link\0");
                hash.update(target.as_bytes());
            }
        }
    }
    let hex: String = hash.finalize().iter().map(|b| format!("{b:02x}")).collect();
    format!("{REPOSITORY}:{hex}")
}

/// The context's entries of `build`: from the host, or from the clone in the volume, whose paths
/// start with the volume's name.
async fn entries<B: Backend>(
    backend: &B,
    build: &Build,
    volume_clone: bool,
) -> Result<Vec<Entry>, CoreError> {
    if !volume_clone {
        return read_folder(&build.context);
    }
    let context = build.context.to_string_lossy();
    let in_volume = context
        .strip_prefix(&format!("{}/", git::VOLUME))
        .filter(|p| !p.starts_with(".."))
        .ok_or_else(|| {
            CoreError::Workspace(format!(
                "the build's context {context} lies outside the clone in the volume"
            ))
        })?;
    let archive = git::download_from_volume(backend, in_volume)
        .await?
        .ok_or_else(|| CoreError::Workspace(format!("the build's context {context} is missing")))?;
    read_archive(&archive)
}

/// The tag of the image the Definition's Dockerfile builds, built where the engine lacks it,
/// its output reported to `progress` (§3 to §5).
pub async fn image<B: Backend>(
    backend: &B,
    definition: &Definition,
    volume_clone: bool,
    progress: Progress<'_>,
) -> Result<String, CoreError> {
    let build = definition
        .build
        .as_ref()
        .ok_or_else(|| CoreError::Workspace("the Definition names no build".into()))?;
    let dockerfile = build
        .dockerfile
        .strip_prefix(&build.context)
        .map(|p| p.to_string_lossy().into_owned())
        .map_err(|_| {
            CoreError::Workspace(format!(
                "the Dockerfile {} lies outside the build's context {}",
                build.dockerfile.display(),
                build.context.display()
            ))
        })?;
    let entries = entries(backend, build, volume_clone).await?;
    if !entries
        .iter()
        .any(|e| e.path == dockerfile && matches!(e.kind, Kind::File(_)))
    {
        return Err(CoreError::Workspace(format!(
            "no Dockerfile at {}",
            build.dockerfile.display()
        )));
    }
    let tag = tag(&dockerfile, &entries);
    if backend.image(&tag).await?.is_some() {
        return Ok(tag);
    }
    progress(Phase::Building(build.dockerfile.display().to_string()));
    let output = |text: String| progress(Phase::Output(text));
    backend
        .build(archive(&entries)?, &dockerfile, &tag, &output)
        .await?;
    Ok(tag)
}

#[cfg(test)]
mod tests {
    //! Verifies: ARC-images-built-from-dockerfile G-23
    use super::*;
    use crate::fake::FakeBackend;
    use crate::workspace::{Outcome, plan, up_with};
    use std::path::PathBuf;

    /// A source folder `<tmp>/<case>/alpha` with `files` under `.devcontainer/`.
    fn source(case: &str, files: &[(&str, &str)]) -> PathBuf {
        let root = std::env::temp_dir().join(format!("brood-build-{case}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let dir = root.join("alpha/.devcontainer");
        std::fs::create_dir_all(&dir).unwrap();
        for (name, text) in files {
            std::fs::write(dir.join(name), text).unwrap();
        }
        std::fs::canonicalize(root.join("alpha")).unwrap()
    }

    const BUILD: &str = r#"{ "build": { "dockerfile": "Dockerfile" } }"#;

    /// A HOME of the tests' own, where the host's logins lie.
    fn no_env(name: &str) -> Option<String> {
        (name == "HOME").then(|| {
            std::env::temp_dir()
                .join(format!("brood-build-home-{}", std::process::id()))
                .display()
                .to_string()
        })
    }

    #[tokio::test]
    async fn up_builds_the_dockerfile_and_starts_the_workspace_from_its_tag() {
        let folder = source(
            "up",
            &[
                ("devcontainer.json", BUILD),
                ("Dockerfile", "FROM debian\n"),
            ],
        );
        let backend = FakeBackend::default();
        let phases = std::sync::Mutex::new(Vec::new());
        let progress = |p: Phase| phases.lock().unwrap().push(p.key());
        let up = up_with(&backend, plan(&folder, &no_env).unwrap(), &progress)
            .await
            .unwrap();
        assert_eq!(up.outcome, Outcome::Created);
        let builds = backend.builds.lock().unwrap();
        let (archive, dockerfile, tag) = &builds[0];
        assert_eq!(dockerfile, "Dockerfile");
        assert!(tag.starts_with("brood-build:"), "{tag}");
        // The context is the Definition's folder, sent whole.
        let sent: Vec<String> = read_archive_flat(archive);
        assert_eq!(sent, ["Dockerfile", "devcontainer.json"]);
        assert_eq!(&backend.created.lock().unwrap()[0].image, tag);
        assert!(
            !backend
                .calls
                .lock()
                .unwrap()
                .iter()
                .any(|c| c.starts_with("pull"))
        );
        assert_eq!(
            *phases.lock().unwrap(),
            ["building", "output", "creating", "starting"]
        );
    }

    /// The paths of an archive `archive` made, which has no folder of its own on top.
    fn read_archive_flat(bytes: &[u8]) -> Vec<String> {
        let mut tar = tar::Archive::new(bytes);
        tar.entries()
            .unwrap()
            .map(|e| e.unwrap().path().unwrap().display().to_string())
            .collect()
    }

    #[tokio::test]
    async fn the_same_inputs_build_once_and_a_change_builds_a_new_tag() {
        let folder = source(
            "again",
            &[
                ("devcontainer.json", BUILD),
                ("Dockerfile", "FROM debian\n"),
            ],
        );
        let backend = FakeBackend::default();
        let definition = plan(&folder, &no_env).unwrap().definition;
        let first = image(&backend, &definition, false, &|_| {}).await.unwrap();
        let again = image(&backend, &definition, false, &|_| {}).await.unwrap();
        assert_eq!(first, again);
        assert_eq!(backend.builds.lock().unwrap().len(), 1);

        std::fs::write(folder.join(".devcontainer/Dockerfile"), "FROM alpine\n").unwrap();
        let changed = image(&backend, &definition, false, &|_| {}).await.unwrap();
        assert_ne!(changed, first);
        std::fs::write(folder.join(".devcontainer/extra.sh"), "true\n").unwrap();
        let added = image(&backend, &definition, false, &|_| {}).await.unwrap();
        assert_ne!(added, changed);
        assert_eq!(backend.builds.lock().unwrap().len(), 3);
    }

    #[tokio::test]
    async fn a_failed_build_ends_with_the_builders_message_and_writes_no_tag() {
        let folder = source(
            "fails",
            &[
                ("devcontainer.json", BUILD),
                ("Dockerfile", "FROM nowhere\n"),
            ],
        );
        let backend = FakeBackend {
            build_fails: Some("pull access denied for nowhere".into()),
            ..Default::default()
        };
        let error = up_with(&backend, plan(&folder, &no_env).unwrap(), &|_| {})
            .await
            .unwrap_err()
            .to_string();
        assert!(error.contains("pull access denied for nowhere"), "{error}");
        assert!(backend.images.lock().unwrap().is_empty());
        assert!(backend.created.lock().unwrap().is_empty());
    }

    #[tokio::test]
    async fn a_missing_dockerfile_or_one_outside_the_context_is_named() {
        let missing = source("missing", &[("devcontainer.json", BUILD)]);
        let definition = plan(&missing, &no_env).unwrap().definition;
        let error = image(&FakeBackend::default(), &definition, false, &|_| {})
            .await
            .unwrap_err()
            .to_string();
        assert!(error.contains("no Dockerfile at"), "{error}");

        let outside = source(
            "outside",
            &[(
                "devcontainer.json",
                r#"{ "build": { "dockerfile": "../Dockerfile", "context": "." } }"#,
            )],
        );
        let definition = plan(&outside, &no_env).unwrap().definition;
        let error = image(&FakeBackend::default(), &definition, false, &|_| {})
            .await
            .unwrap_err()
            .to_string();
        assert!(
            error.contains("lies outside the build's context"),
            "{error}"
        );
    }

    #[tokio::test]
    async fn the_context_of_a_clone_in_the_volume_comes_through_the_engine() {
        let entries = vec![
            Entry {
                path: "Dockerfile".into(),
                mode: 0o644,
                kind: Kind::File(b"FROM debian\n".to_vec()),
            },
            Entry {
                path: "bin".into(),
                mode: 0o755,
                kind: Kind::Folder,
            },
            Entry {
                path: "bin/run".into(),
                mode: 0o755,
                kind: Kind::Link("../Dockerfile".into()),
            },
        ];
        // The engine's archive names the folder itself first.
        let mut held = tar::Builder::new(Vec::new());
        let mut header = tar::Header::new_gnu();
        header.set_entry_type(tar::EntryType::Directory);
        header.set_mode(0o755);
        header.set_size(0);
        held.append_data(&mut header, ".devcontainer/", std::io::empty())
            .unwrap();
        let inner = archive(&entries).unwrap();
        let mut inner = tar::Archive::new(inner.as_slice());
        for item in inner.entries().unwrap() {
            let mut item = item.unwrap();
            let mut header = item.header().clone();
            let path = format!(".devcontainer/{}", item.path().unwrap().display());
            if header.entry_type() == tar::EntryType::Symlink {
                let target = item.link_name().unwrap().unwrap().into_owned();
                held.append_link(&mut header, path, target).unwrap();
            } else {
                held.append_data(&mut header, path, &mut item).unwrap();
            }
        }
        let backend = FakeBackend::default();
        backend.files.lock().unwrap().insert(
            "/target/alpha/.devcontainer".into(),
            held.into_inner().unwrap(),
        );
        let definition = Definition {
            build: Some(Build {
                dockerfile: "dc-projects/alpha/.devcontainer/Dockerfile".into(),
                context: "dc-projects/alpha/.devcontainer".into(),
            }),
            ..plan(&source("volume", &[("devcontainer.json", BUILD)]), &no_env)
                .unwrap()
                .definition
        };
        let tag_built = image(&backend, &definition, true, &|_| {}).await.unwrap();
        assert_eq!(tag_built, tag("Dockerfile", &entries));
        let sent = backend.builds.lock().unwrap()[0].0.clone();
        assert_eq!(read_archive_flat(&sent), ["Dockerfile", "bin/", "bin/run"]);

        // A context above the clone is refused.
        let above = Definition {
            build: Some(Build {
                dockerfile: "dc-projects/Dockerfile".into(),
                context: "dc-projects".into(),
            }),
            ..definition.clone()
        };
        let error = image(&backend, &above, true, &|_| {}).await.unwrap_err();
        assert!(error.to_string().contains("outside the clone"), "{error}");
    }

    #[tokio::test]
    async fn a_feature_installs_on_top_of_the_built_image() {
        let folder = source(
            "feature",
            &[
                (
                    "devcontainer.json",
                    r#"{ "build": { "dockerfile": "Dockerfile" },
                         "features": { "ghcr.io/devcontainers/features/github-cli:1": {} } }"#,
                ),
                ("Dockerfile", "FROM debian\n"),
            ],
        );
        let digest = format!("sha256:{}", "ab".repeat(32));
        let backend = FakeBackend {
            log: format!("{digest}\n"),
            ..Default::default()
        };
        let mut metadata = tar::Builder::new(Vec::new());
        let text = br#"{ "id": "github-cli" }"#;
        let mut header = tar::Header::new_gnu();
        header.set_size(text.len() as u64);
        header.set_cksum();
        metadata
            .append_data(&mut header, "devcontainer-feature.json", &text[..])
            .unwrap();
        backend.files.lock().unwrap().insert(
            format!("/features/{}/devcontainer-feature.json", "ab".repeat(32)),
            metadata.into_inner().unwrap(),
        );
        up_with(&backend, plan(&folder, &no_env).unwrap(), &|_| {})
            .await
            .unwrap();
        let built = backend.builds.lock().unwrap()[0].2.clone();
        let created = backend.created.lock().unwrap();
        // The container that installs the Feature runs the built image, and the Workspace the
        // derived one.
        assert!(created.iter().any(|c| c.image == built), "{created:?}");
        let workspace = created.last().unwrap();
        assert!(
            workspace.image.starts_with("brood-features:"),
            "{}",
            workspace.image
        );
    }

    #[test]
    fn the_archive_of_the_same_entries_is_the_same_bytes() {
        let folder = source(
            "bytes",
            &[
                ("devcontainer.json", BUILD),
                ("Dockerfile", "FROM debian\n"),
            ],
        );
        let first = read_folder(&folder.join(".devcontainer")).unwrap();
        let second = read_folder(&folder.join(".devcontainer")).unwrap();
        assert_eq!(archive(&first).unwrap(), archive(&second).unwrap());
        assert_eq!(first[0].path, "Dockerfile");
    }
}
