//! Features: fetched from their registry by a short-lived helper container of ORAS into the
//! volume `brood-features`, and installed into a derived image by committing a container of the
//! base image in which their `install.sh` ran (ARC-features-fetched-and-committed).

use std::collections::{BTreeMap, HashMap};

use brood_devcontainer::{Definition, Feature, FeatureMetadata, Mount, MountKind, Version};
use sha2::{Digest, Sha256};

use crate::workspace::{KEEP_RUNNING, Phase, Progress};
use crate::{Backend, ContainerSpec, CoreError, ImageInfo};

/// The image of the helper, named with its digest; a change of the digest is a reviewed change
/// (§1). ORAS v1.4.0, built on Alpine with a shell, tar, and the CA certificates.
pub const HELPER_IMAGE: &str = "ghcr.io/oras-project/oras@sha256:5fabb4e523de1781443c227fca62782a51aeacd044413c07f54dc64935d7f013";

/// The volume that holds the unpacked Features, one subfolder per digest (§3).
pub const VOLUME: &str = "brood-features";

/// The repository of the derived images; the tag is the hash of what they were built from (§5).
pub const REPOSITORY: &str = "brood-features";

/// The label of a derived image with the digest reference of each Feature in it (§7).
pub const FEATURES_LABEL: &str = "brood.features";

/// Where a helper mounts the volume.
const MOUNTED_AT: &str = "/features";

/// Where the installing container mounts its Feature, read-only, and where it copies it to.
const FEATURE_AT: &str = "/brood-feature";
const COPY_AT: &str = "/tmp/brood-feature";

/// A Feature with the digest it installs from.
#[derive(Clone, Debug, PartialEq, Eq)]
struct Resolved {
    feature: Feature,
    digest: String,
}

impl Resolved {
    /// `<repository>@<digest>`.
    fn pinned(&self) -> String {
        format!("{}@{}", self.feature.reference.repository, self.digest)
    }

    /// The digest's hexadecimal digits, the Feature's subfolder of the volume.
    fn hex(&self) -> &str {
        self.digest.trim_start_matches("sha256:")
    }
}

/// The image a Workspace of `definition` starts from: its `image` where it names no Feature,
/// otherwise the derived image with its Features installed, built where the engine lacks it. The
/// base image must have been pulled.
pub async fn derive<B: Backend>(
    backend: &B,
    definition: &Definition,
    progress: Progress<'_>,
) -> Result<String, CoreError> {
    if definition.features.is_empty() {
        return Ok(definition.image.clone());
    }
    let base = backend.image(&definition.image).await?.ok_or_else(|| {
        CoreError::Engine(format!("the engine holds no image {}", definition.image))
    })?;
    let mut resolved = Vec::new();
    for feature in &definition.features {
        progress(Phase::FetchingFeature(feature.reference.written.clone()));
        let digest = digest_of(backend, feature).await?;
        resolved.push(Resolved {
            feature: feature.clone(),
            digest,
        });
    }
    let tag = image_tag(
        &base.id,
        &resolved
            .iter()
            .map(|r| r.digest.as_str())
            .collect::<Vec<_>>(),
    );
    let image = format!("{REPOSITORY}:{tag}");
    // The image built before for the same base and the same Features (§5).
    if backend.image(&image).await?.is_some() {
        return Ok(image);
    }
    let mut metadata = Vec::new();
    for r in &resolved {
        metadata.push(fetch(backend, r).await?);
    }
    for (r, meta) in resolved.iter().zip(&metadata) {
        progress(Phase::InstallingFeature(r.pinned()));
        install(backend, definition, &base, r, meta, &tag).await?;
    }
    Ok(image)
}

/// The tag of the derived image: the SHA-256 over the base image's id and the digest of each
/// Feature, in the order installed (§5). Each Feature's options, the empty object until options
/// join the subset, are part of it.
pub fn image_tag(base_id: &str, digests: &[&str]) -> String {
    let mut hash = Sha256::new();
    hash.update(base_id.as_bytes());
    for digest in digests {
        hash.update(b"\n");
        hash.update(digest.as_bytes());
        hash.update(b"\n{}");
    }
    hash.finalize().iter().map(|b| format!("{b:02x}")).collect()
}

/// The digest `feature` installs from: its own, its lockfile's, or the one its tag resolves to
/// now (§2).
async fn digest_of<B: Backend>(backend: &B, feature: &Feature) -> Result<String, CoreError> {
    if let Version::Digest(digest) = &feature.reference.version {
        return Ok(digest.clone());
    }
    if let Some(digest) = &feature.locked {
        return Ok(digest.clone());
    }
    let reference = feature.reference.pullable();
    let command = ["/bin/oras", "resolve", "--", &reference]
        .map(String::from)
        .to_vec();
    let (code, output) = helper(backend, command).await?;
    let digest = output
        .lines()
        .map(str::trim)
        .rfind(|l| !l.is_empty())
        .unwrap_or("");
    if code != 0 || !brood_devcontainer::is_digest(digest) {
        return Err(CoreError::Workspace(format!(
            "brood could not resolve the Feature {reference}: {}",
            output.trim()
        )));
    }
    Ok(digest.to_string())
}

/// The script that pulls a Feature by its digest into its subfolder of the volume and unpacks it
/// there; a fetch that fails leaves no subfolder behind (§3). `$1` is the pinned reference, `$2`
/// the subfolder.
const FETCH: &str = r#"set -e
d="/features/$2"
trap 'rm -rf "$d.part"' EXIT
rm -rf "$d.part"
mkdir -p "$d.part/pulled"
oras pull -o "$d.part/pulled" -- "$1"
for f in "$d.part"/pulled/*; do
  case "$(head -c 2 "$f" | od -An -tx1 | tr -d ' \n')" in
    1f8b) tar -xzf "$f" -C "$d.part" ;;
    *) tar -xf "$f" -C "$d.part" ;;
  esac
done
rm -rf "$d.part/pulled"
if [ ! -f "$d.part/devcontainer-feature.json" ]; then
  echo "the artifact holds no devcontainer-feature.json" >&2
  exit 1
fi
rm -rf "$d"
mv "$d.part" "$d"
"#;

/// Fetches the Feature into the volume unless its subfolder holds it, and reads its
/// `devcontainer-feature.json`, refusing what Brood does not interpret (§3, §4).
async fn fetch<B: Backend>(backend: &B, r: &Resolved) -> Result<FeatureMetadata, CoreError> {
    backend.create_volume(VOLUME).await?;
    let text = match read_metadata(backend, r.hex()).await? {
        Some(text) => text,
        None => {
            let command = vec![
                "/bin/sh".into(),
                "-c".into(),
                FETCH.into(),
                "-".into(),
                r.pinned(),
                r.hex().to_string(),
            ];
            let (code, output) = helper(backend, command).await?;
            if code != 0 {
                return Err(CoreError::Workspace(format!(
                    "brood could not fetch the Feature {}: {}",
                    r.pinned(),
                    output.trim()
                )));
            }
            read_metadata(backend, r.hex()).await?.ok_or_else(|| {
                CoreError::Workspace(format!(
                    "the Feature {} left no devcontainer-feature.json in the volume {VOLUME}",
                    r.pinned()
                ))
            })?
        }
    };
    brood_devcontainer::parse_metadata(&r.feature.reference.written, &text)
        .map_err(|e| CoreError::Workspace(e.to_string()))
}

/// The `devcontainer-feature.json` of the Feature in the subfolder `hex`, read through the
/// engine's archive API; `None` where the subfolder holds none.
async fn read_metadata<B: Backend>(backend: &B, hex: &str) -> Result<Option<String>, CoreError> {
    backend.pull(HELPER_IMAGE).await?;
    let container = backend.create(spec(vec!["true".into()])).await?;
    let held = backend
        .download(
            &container,
            &format!("{MOUNTED_AT}/{hex}/devcontainer-feature.json"),
        )
        .await;
    let _ = backend.remove(&container).await;
    held?
        .map(|archive| crate::git::first_file(&archive))
        .transpose()
}

/// Runs `command` in a helper container as root with the volume mounted, and removes it once it
/// ended. Returns its exit code and output.
async fn helper<B: Backend>(backend: &B, command: Vec<String>) -> Result<(i64, String), CoreError> {
    backend.pull(HELPER_IMAGE).await?;
    backend.create_volume(VOLUME).await?;
    let container = backend.create(spec(command)).await?;
    let ran = async {
        backend.start(&container).await?;
        let code = backend.wait(&container).await?;
        Ok::<_, CoreError>((code, backend.logs(&container).await?))
    }
    .await;
    let _ = backend.remove(&container).await;
    ran
}

fn spec(command: Vec<String>) -> ContainerSpec {
    ContainerSpec {
        image: HELPER_IMAGE.into(),
        labels: HashMap::from([(crate::git::HELPER_LABEL.to_string(), "feature".to_string())]),
        env: Vec::new(),
        user: Some("0".into()),
        working_dir: "/".into(),
        entrypoint: command,
        mounts: vec![Mount {
            kind: MountKind::Volume,
            source: Some(VOLUME.into()),
            target: MOUNTED_AT.into(),
            read_only: false,
            subpath: None,
        }],
    }
}

/// Quotes `text` for a POSIX shell.
fn quoted(text: &str) -> String {
    format!("'{}'", text.replace('\'', r"'\''"))
}

/// The script that runs a Feature's `install.sh` as root from a copy of its own, with its
/// options and the users the specification passes, and removes the copy (§6).
fn install_script(
    container_user: &str,
    remote_user: &str,
    options: &BTreeMap<String, String>,
) -> String {
    let mut script = format!(
        "set -e\n\
         home() {{ while IFS=: read -r n _ u _ _ h _; do \
         if [ \"$n\" = \"$1\" ] || [ \"$u\" = \"$1\" ]; then echo \"$h\"; return; fi; \
         done < /etc/passwd; }}\n\
         rm -rf {COPY_AT}\n\
         cp -R {FEATURE_AT} {COPY_AT}\n\
         cd {COPY_AT}\n\
         export _CONTAINER_USER={} _REMOTE_USER={}\n\
         _CONTAINER_USER_HOME=\"$(home \"$_CONTAINER_USER\")\"\n\
         _REMOTE_USER_HOME=\"$(home \"$_REMOTE_USER\")\"\n\
         export _CONTAINER_USER_HOME _REMOTE_USER_HOME\n",
        quoted(container_user),
        quoted(remote_user)
    );
    for (name, value) in options {
        script.push_str(&format!("export {name}={}\n", quoted(value)));
    }
    script.push_str(&format!(
        "chmod +x ./install.sh\n./install.sh\ncd /\nrm -rf {COPY_AT}\n"
    ));
    script
}

/// The value of a Feature's `containerEnv` variable with `${NAME}` and `$NAME` replaced from
/// `env`, `NAME=value` pairs, as a Dockerfile's `ENV` replaces them; a name `env` lacks is
/// empty. A form with a modifier, such as `${NAME:-x}`, is refused by name.
fn substituted(value: &str, env: &[String]) -> Result<String, String> {
    let lookup = |name: &str| {
        env.iter()
            .find_map(|pair| pair.strip_prefix(name)?.strip_prefix('='))
            .unwrap_or("")
            .to_string()
    };
    let is_name = |c: char| c.is_ascii_alphanumeric() || c == '_';
    let mut out = String::new();
    let mut rest = value;
    while let Some(at) = rest.find('$') {
        out.push_str(&rest[..at]);
        let after = &rest[at + 1..];
        if let Some(inner) = after.strip_prefix('{') {
            let end = inner
                .find('}')
                .ok_or_else(|| format!("'{value}' holds an unclosed ${{"))?;
            let name = &inner[..end];
            if name.is_empty() || !name.chars().all(is_name) {
                return Err(format!(
                    "'{value}' uses ${{{name}}}, which brood does not substitute"
                ));
            }
            out.push_str(&lookup(name));
            rest = &inner[end + 1..];
        } else {
            let len = after.find(|c: char| !is_name(c)).unwrap_or(after.len());
            if len == 0 {
                out.push('$');
            } else {
                out.push_str(&lookup(&after[..len]));
            }
            rest = &after[len..];
        }
    }
    out.push_str(rest);
    Ok(out)
}

/// The environment of the derived image: the base image's, with the Feature's `containerEnv`
/// added, its variables substituted from the base image's, a variable of the same name replaced
/// (§7).
fn merged_env(
    base: &[String],
    added: &BTreeMap<String, String>,
) -> Result<Vec<String>, (String, String)> {
    let mut values = Vec::new();
    for (name, value) in added {
        let value = substituted(value, base).map_err(|why| (name.clone(), why))?;
        values.push(format!("{name}={value}"));
    }
    let mut env: Vec<String> = base
        .iter()
        .filter(|pair| {
            let name = pair.split_once('=').map_or(pair.as_str(), |(n, _)| n);
            !added.contains_key(name)
        })
        .cloned()
        .collect();
    env.extend(values);
    Ok(env)
}

/// Installs one Feature into a container of the base image, commits it to the tag, and removes
/// it; an `install.sh` that fails writes no tag (§6 to §8).
async fn install<B: Backend>(
    backend: &B,
    definition: &Definition,
    base: &ImageInfo,
    r: &Resolved,
    meta: &FeatureMetadata,
    tag: &str,
) -> Result<(), CoreError> {
    for name in meta.container_env.keys() {
        if name.is_empty() || name.contains(['=', '\0']) {
            return Err(CoreError::Workspace(format!(
                "the Feature {}: containerEnv: '{name}' is no variable name brood can set",
                r.feature.reference
            )));
        }
    }
    let env = merged_env(&base.env, &meta.container_env).map_err(|(name, why)| {
        CoreError::Workspace(format!(
            "the Feature {}: containerEnv: {name}: {why}",
            r.feature.reference
        ))
    })?;
    let label = serde_json::Value::from(vec![r.pinned()]).to_string();
    let mut labels = base.labels.clone();
    labels.insert(FEATURES_LABEL.to_string(), label.clone());
    let container = backend
        .create(ContainerSpec {
            image: definition.image.clone(),
            labels: HashMap::from([(FEATURES_LABEL.to_string(), label)]),
            // The whole environment, so that `install.sh` runs with what the image will carry.
            env: env.clone(),
            // The image's own user, so that the commit keeps it; the install runs as root.
            user: None,
            working_dir: base.working_dir.clone(),
            entrypoint: vec![
                "/bin/sh".into(),
                "-c".into(),
                KEEP_RUNNING.into(),
                "-".into(),
            ],
            mounts: vec![Mount {
                kind: MountKind::Volume,
                source: Some(VOLUME.into()),
                target: FEATURE_AT.into(),
                read_only: true,
                subpath: Some(r.hex().to_string()),
            }],
        })
        .await?;
    let built = async {
        backend.start(&container).await?;
        let image_user = if base.user.is_empty() {
            "root".to_string()
        } else {
            base.user.clone()
        };
        let container_user = definition.container_user.clone().unwrap_or(image_user);
        let remote_user = definition
            .remote_user
            .clone()
            .unwrap_or_else(|| container_user.clone());
        let script = install_script(&container_user, &remote_user, &meta.options);
        let command = vec!["/bin/sh".into(), "-c".into(), script];
        let (code, output) = backend.run(&container, command, Some("0".into())).await?;
        if code != 0 {
            return Err(CoreError::Workspace(format!(
                "the install.sh of the Feature {} ended with {code}:\n{}",
                r.pinned(),
                output.trim_end()
            )));
        }
        let config = ImageInfo {
            id: String::new(),
            user: base.user.clone(),
            env,
            entrypoint: base.entrypoint.clone(),
            cmd: base.cmd.clone(),
            working_dir: base.working_dir.clone(),
            labels,
        };
        backend.commit(&container, REPOSITORY, tag, config).await
    }
    .await;
    let _ = backend.remove(&container).await;
    built
}

#[cfg(test)]
mod tests {
    //! Verifies: ARC-features-fetched-and-committed API-devcontainer-json-subset-with-features
    use super::*;
    use crate::fake::FakeBackend;
    use brood_devcontainer::FeatureRef;

    const GH: &str = "ghcr.io/devcontainers/features/github-cli:1";
    const DIGEST: &str = "sha256:13b301a039ce9e0bb07d45ea0c106c946cfff01c3b9844bbec6b0c7bacba8de3";
    const OTHER: &str = "sha256:bd7ab48a832228f633239277552c30b353867fef2e5b037e064b4e64f0b843f2";

    fn metadata_archive(text: &str) -> Vec<u8> {
        let mut builder = tar::Builder::new(Vec::new());
        let mut header = tar::Header::new_gnu();
        header.set_size(text.len() as u64);
        header.set_cksum();
        builder
            .append_data(&mut header, "devcontainer-feature.json", text.as_bytes())
            .unwrap();
        builder.into_inner().unwrap()
    }

    fn definition(locked: Option<&str>) -> Definition {
        let source = std::env::temp_dir().join("brood-features-unit");
        let mut d = brood_devcontainer::resolve(
            &source,
            &source.join(".devcontainer/devcontainer.json"),
            &format!(
                r#"{{ "image": "debian", "remoteUser": "dev", "features": {{ "{GH}": {{}} }} }}"#
            ),
            &|_| None,
        )
        .unwrap();
        d.features[0].locked = locked.map(String::from);
        d
    }

    /// A fake that holds the base image, resolves the tag to `DIGEST`, and whose volume holds
    /// the Feature once `fetched` is true.
    fn engine(fetched: bool) -> FakeBackend {
        let backend = FakeBackend {
            log: format!("{DIGEST}\n"),
            ..Default::default()
        };
        backend.images.lock().unwrap().insert(
            "debian".into(),
            ImageInfo {
                id: "sha256:base".into(),
                env: vec!["PATH=/usr/bin".into(), "GH_PAGER=less".into()],
                cmd: vec!["bash".into()],
                ..Default::default()
            },
        );
        if fetched {
            let hex = DIGEST.trim_start_matches("sha256:");
            backend.files.lock().unwrap().insert(
                format!("/features/{hex}/devcontainer-feature.json"),
                metadata_archive(
                    r#"{ "id": "github-cli", "options": { "version": { "default": "latest" } },
                         "containerEnv": { "GH_PAGER": "cat" } }"#,
                ),
            );
        }
        backend
    }

    #[test]
    fn the_tag_hashes_the_base_and_the_digests() {
        let tag = image_tag("sha256:base", &[DIGEST]);
        assert_eq!(tag.len(), 64);
        assert_eq!(tag, image_tag("sha256:base", &[DIGEST]));
        assert_ne!(tag, image_tag("sha256:other", &[DIGEST]));
        assert_ne!(tag, image_tag("sha256:base", &[OTHER]));
    }

    #[tokio::test]
    async fn a_feature_is_resolved_installed_as_root_and_committed_to_its_tag() {
        let backend = engine(true);
        let image = derive(&backend, &definition(None), &|_| {}).await.unwrap();
        let tag = image_tag("sha256:base", &[DIGEST]);
        assert_eq!(image, format!("brood-features:{tag}"));

        let created = backend.created.lock().unwrap();
        // The helper resolved the tag, as root, with the volume mounted.
        assert_eq!(created[0].image, HELPER_IMAGE);
        assert_eq!(created[0].entrypoint, ["/bin/oras", "resolve", "--", GH]);
        assert_eq!(created[0].user.as_deref(), Some("0"));
        // The installing container is the base image's, with the Feature mounted read-only.
        let installing = created.last().unwrap();
        assert_eq!(installing.image, "debian");
        assert_eq!(installing.user, None);
        assert_eq!(installing.env, ["PATH=/usr/bin", "GH_PAGER=cat"]);
        let mount = &installing.mounts[0];
        assert_eq!(mount.target, FEATURE_AT);
        assert!(mount.read_only);
        assert_eq!(
            mount.subpath.as_deref(),
            Some(DIGEST.trim_start_matches("sha256:"))
        );

        let runs = backend.runs.lock().unwrap();
        let (command, user, _) = runs.last().unwrap();
        assert_eq!(user.as_deref(), Some("0"));
        let script = command.last().unwrap();
        for part in [
            "export _CONTAINER_USER='root' _REMOTE_USER='dev'",
            "export VERSION='latest'",
            "./install.sh",
        ] {
            assert!(script.contains(part), "{part} missing from {script}");
        }

        let calls = backend.calls.lock().unwrap();
        let commit = calls.iter().find(|c| c.starts_with("commit")).unwrap();
        assert!(
            commit.ends_with(&format!(" brood-features:{tag}")),
            "{commit}"
        );
        let committed = backend.images.lock().unwrap()[&image].clone();
        assert_eq!(committed.cmd, ["bash"]);
        assert_eq!(committed.env, ["PATH=/usr/bin", "GH_PAGER=cat"]);
        assert_eq!(
            committed.labels[FEATURES_LABEL],
            format!(r#"["ghcr.io/devcontainers/features/github-cli@{DIGEST}"]"#)
        );
    }

    #[tokio::test]
    async fn an_image_built_before_is_used_without_fetching_or_installing() {
        let backend = engine(true);
        derive(&backend, &definition(None), &|_| {}).await.unwrap();
        let before = backend.created.lock().unwrap().len();
        let image = derive(&backend, &definition(None), &|_| {}).await.unwrap();
        assert!(image.starts_with("brood-features:"));
        let created = backend.created.lock().unwrap();
        // Only the resolve of the tag ran again.
        assert_eq!(created.len(), before + 1);
        assert_eq!(created.last().unwrap().entrypoint[1], "resolve");
        let commits = backend
            .calls
            .lock()
            .unwrap()
            .iter()
            .filter(|c| c.starts_with("commit"))
            .count();
        assert_eq!(commits, 1);
    }

    #[tokio::test]
    async fn a_locked_digest_is_installed_without_resolving_the_tag() {
        let mut backend = engine(true);
        backend.log = format!("{OTHER}\n");
        let image = derive(&backend, &definition(Some(DIGEST)), &|_| {})
            .await
            .unwrap();
        assert_eq!(
            image,
            format!("brood-features:{}", image_tag("sha256:base", &[DIGEST]))
        );
        assert!(
            backend
                .created
                .lock()
                .unwrap()
                .iter()
                .all(|c| c.entrypoint.get(1).map(String::as_str) != Some("resolve"))
        );
    }

    #[tokio::test]
    async fn a_feature_missing_from_the_volume_is_fetched_by_its_digest() {
        let backend = engine(false);
        // The fetch puts nothing into the fake's volume, so the read after it finds none.
        let error = derive(&backend, &definition(Some(DIGEST)), &|_| {})
            .await
            .unwrap_err()
            .to_string();
        assert!(error.contains("no devcontainer-feature.json"), "{error}");
        let created = backend.created.lock().unwrap();
        let fetch = created
            .iter()
            .find(|c| c.entrypoint.first().map(String::as_str) == Some("/bin/sh"))
            .unwrap();
        let hex = DIGEST.trim_start_matches("sha256:");
        assert_eq!(
            fetch.entrypoint[4..],
            [
                format!("ghcr.io/devcontainers/features/github-cli@{DIGEST}"),
                hex.to_string()
            ]
        );
    }

    #[tokio::test]
    async fn a_feature_property_brood_does_not_interpret_refuses_before_any_install() {
        let backend = engine(false);
        let hex = DIGEST.trim_start_matches("sha256:");
        backend.files.lock().unwrap().insert(
            format!("/features/{hex}/devcontainer-feature.json"),
            metadata_archive(r#"{ "id": "x", "privileged": true }"#),
        );
        let error = derive(&backend, &definition(Some(DIGEST)), &|_| {})
            .await
            .unwrap_err()
            .to_string();
        assert!(
            error.contains(GH) && error.contains("privileged"),
            "{error}"
        );
        assert!(
            backend
                .created
                .lock()
                .unwrap()
                .iter()
                .all(|c| c.image == HELPER_IMAGE)
        );
    }

    #[tokio::test]
    async fn an_install_that_fails_ends_with_its_output_and_writes_no_tag() {
        let backend = engine(true);
        backend.run_answers.lock().unwrap().push((
            "./install.sh".into(),
            1,
            "E: Unable to locate package gh".into(),
        ));
        let error = derive(&backend, &definition(None), &|_| {})
            .await
            .unwrap_err()
            .to_string();
        assert!(
            error.contains("ended with 1") && error.contains("Unable to locate"),
            "{error}"
        );
        assert!(
            !backend
                .calls
                .lock()
                .unwrap()
                .iter()
                .any(|c| c.starts_with("commit"))
        );
        // The installing container is removed.
        assert!(backend.containers.lock().unwrap().is_empty());
    }

    #[tokio::test]
    async fn a_definition_without_features_starts_from_its_image() {
        let backend = engine(true);
        let mut d = definition(None);
        d.features.clear();
        assert_eq!(derive(&backend, &d, &|_| {}).await.unwrap(), "debian");
        assert!(backend.created.lock().unwrap().is_empty());
    }

    #[test]
    fn container_env_is_substituted_from_the_base_image_as_env_does() {
        let base = ["PATH=/usr/bin:/bin".to_string(), "HOME=/root".to_string()];
        let added = BTreeMap::from([
            ("PATH".to_string(), "/opt/node/bin:${PATH}".to_string()),
            ("CACHE".to_string(), "$HOME/.cache:${MISSING}$".to_string()),
        ]);
        assert_eq!(
            merged_env(&base, &added).unwrap(),
            [
                "HOME=/root",
                "CACHE=/root/.cache:$",
                "PATH=/opt/node/bin:/usr/bin:/bin"
            ]
        );
        let modifier = BTreeMap::from([("X".to_string(), "${PATH:-/bin}".to_string())]);
        let (name, why) = merged_env(&base, &modifier).unwrap_err();
        assert_eq!(name, "X");
        assert!(why.contains("${PATH:-/bin}"), "{why}");
    }

    #[test]
    fn a_value_is_quoted_for_the_shell() {
        assert_eq!(quoted("it's"), r"'it'\''s'");
        let reference = FeatureRef::parse(GH).unwrap();
        assert_eq!(reference.pullable(), GH);
    }
}
