//! Features: fetched from their registry by a short-lived helper container of ORAS into the
//! volume `brood-features`, and installed into a derived image by committing a container of the
//! base image in which their `install.sh` ran (ARC-features-fetched-and-committed).

use std::collections::{BTreeMap, HashMap, VecDeque};

use brood_devcontainer::{Definition, Feature, FeatureMetadata, Mount, MountKind, Version};

use sha2::{Digest, Sha256};

use crate::aside::Aside;
use crate::host_copy::Program;
use crate::ids::{self, HostIds};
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

/// Where the installing container mounts the volume, read-only, and where it copies a Feature
/// to.
const FEATURES_AT: &str = "/brood-features";
const COPY_AT: &str = "/tmp/brood-feature";

/// How often, and how long apart, a start whose commit met a tag that another start's commit
/// still writes looks for that image before its commit's error stands (§5).
const COMMITTED_LOOKS: u32 = 120;
const COMMITTED_PAUSE: std::time::Duration = match cfg!(test) {
    true => std::time::Duration::from_millis(1),
    false => std::time::Duration::from_millis(500),
};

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

/// What a Workspace of a Definition with Features starts from.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Derived {
    /// The image: the Definition's `image` where it names no Feature, otherwise the derived one.
    pub image: String,
    /// The mounts the Features ask for.
    pub mounts: Vec<Mount>,
    /// The Features of the Definition left out, since Brood brings their program itself, one line
    /// each (OPS-programs-installed-from-host-copies §14).
    pub replaced: Vec<String>,
    /// What the Features ask for that Brood accepts and does not apply, one line each.
    pub not_applied: Vec<String>,
    /// The host user's IDs the remote user took in the image; `None` where it took none: for
    /// root, or where it kept its UID (ARC-host-ids-gated-per-engine §2, §5).
    pub ids: Option<HostIds>,
}

/// The image a Workspace of `definition` starts from, with its Features and their dependencies
/// installed in their order, built where the engine lacks it. Where `ids` are given, the remote
/// user takes them first (ARC-host-ids-gated-per-engine). A Feature that installs one of the
/// programs of `brought` is left out, unless another needs it
/// (OPS-programs-installed-from-host-copies §12, §13). The
/// base image must have been pulled. With `aside`, an image built before stands aside there, and
/// the Features are installed anew.
pub(crate) async fn derive<B: Backend>(
    backend: &B,
    definition: &Definition,
    ids: Option<HostIds>,
    brought: &[Program],
    aside: Option<&Aside>,
    progress: Progress<'_>,
) -> Result<Derived, CoreError> {
    let (mut left_out, features): (Vec<Feature>, Vec<Feature>) = definition
        .features
        .iter()
        .cloned()
        .partition(|f| installs(f, brought).is_some());
    let as_it_is = || Derived {
        image: definition.image.clone(),
        mounts: Vec::new(),
        replaced: replaced(&left_out, brought),
        not_applied: Vec::new(),
        ids: None,
    };
    if features.is_empty() && ids.is_none() {
        return Ok(as_it_is());
    }
    let base = backend.image(&definition.image).await?.ok_or_else(|| {
        CoreError::Engine(format!("the engine holds no image {}", definition.image))
    })?;
    let (container_user, remote_user) = users(definition, &base);
    // Root keeps its IDs (§1).
    let ids = ids.filter(|_| !ids::is_root(&remote_user));
    if features.is_empty() && ids.is_none() {
        return Ok(as_it_is());
    }
    let refused = |e: brood_devcontainer::DefinitionError| CoreError::Workspace(e.to_string());

    // Each Feature and each dependency once, with its digest and metadata (§2 to §4). The same
    // digest with the same options is one Feature, however its reference is written; `named`
    // maps each written reference to the Feature it resolved to.
    let mut found: Vec<(Resolved, FeatureMetadata)> = Vec::new();
    let mut named: Vec<(Feature, usize)> = Vec::new();
    let mut queue: VecDeque<Feature> = features.into();
    while let Some(mut feature) = queue.pop_front() {
        if named.iter().any(|(f, _)| f.same(&feature)) {
            continue;
        }
        if feature.locked.is_none()
            && let Some(lock) = &definition.lock
        {
            feature.locked =
                brood_devcontainer::locked_digest(&lock.file, &lock.text, &feature.reference)
                    .map_err(refused)?;
        }
        progress(Phase::FetchingFeature(feature.reference.written.clone()));
        let digest = digest_of(backend, &feature).await?;
        if let Some(at) = found
            .iter()
            .position(|(r, _)| r.digest == digest && r.feature.options == feature.options)
        {
            named.push((feature, at));
            continue;
        }
        let r = Resolved {
            feature: feature.clone(),
            digest,
        };
        let meta = fetch(backend, &r).await?;
        for needed in &meta.depends_on {
            // The Definition's own options of a needed Feature hold too, as without Brood's copy.
            let kept = left_out
                .iter()
                .position(|f| f.reference.key() == needed.reference.key());
            queue.extend(kept.map(|at| left_out.remove(at)));
            queue.push_back(needed.clone());
        }
        named.push((feature, found.len()));
        found.push((r, meta));
    }
    // A dependency names the Feature it resolved to, so that the order finds it.
    for at in 0..found.len() {
        let depends_on = found[at]
            .1
            .depends_on
            .iter()
            .map(|dep| {
                named
                    .iter()
                    .find(|(f, _)| f.same(dep))
                    .map_or_else(|| dep.clone(), |(_, i)| found[*i].0.feature.clone())
            })
            .collect();
        found[at].1.depends_on = depends_on;
    }
    let pairs: Vec<(Feature, FeatureMetadata)> = found
        .iter()
        .map(|(r, m)| (r.feature.clone(), m.clone()))
        .collect();
    let order =
        brood_devcontainer::install_order(&pairs, &definition.override_order).map_err(refused)?;
    let mut steps = Vec::new();
    for i in order {
        let (r, meta) = &found[i];
        let variables = brood_devcontainer::option_variables(
            &r.feature.reference.written,
            meta,
            &r.feature.options,
        )
        .map_err(refused)?;
        steps.push(Step {
            resolved: r.clone(),
            meta: meta.clone(),
            variables,
        });
    }
    let env = merged_env(&base.env, &steps)?;
    let mut mounts = Vec::new();
    let mut not_applied = Vec::new();
    for step in &steps {
        mounts.extend(step.meta.mounts.iter().cloned());
        for what in &step.meta.not_applied {
            not_applied.push(format!(
                "the Feature {} asks for {what}, which brood does not apply",
                step.resolved.feature.reference
            ));
        }
    }
    // The IDs join the hash only where they are given, so that an image built without them
    // keeps its tag.
    let taken = ids.map_or_else(String::new, |i| format!("\n{}:{}", i.uid, i.gid));
    let tag = image_tag(
        &format!("{}\n{container_user}\n{remote_user}{taken}", base.id),
        &steps
            .iter()
            .map(|s| (s.resolved.digest.as_str(), &s.variables))
            .collect::<Vec<_>>(),
    );
    let image = format!("{REPOSITORY}:{tag}");
    // The image built before for the same base and the same Features (§5).
    let mut built = backend.image(&image).await?;
    if let Some(aside) = aside
        && built.take().is_some()
    {
        aside.set(backend, &image).await?;
    }
    match built {
        // What of the IDs the image keeps, named again (ARC-host-ids-gated-per-engine §5).
        Some(built) => not_applied.extend(
            built
                .labels
                .get(ids::KEPT_LABEL)
                .and_then(|l| serde_json::from_str::<Vec<String>>(l).ok())
                .unwrap_or_default(),
        ),
        None => {
            let pinned: Vec<String> = steps.iter().map(|s| s.resolved.pinned()).collect();
            if !pinned.is_empty() {
                progress(Phase::InstallingFeature(pinned.join(", ")));
            }
            not_applied.extend(install(backend, definition, &base, &steps, env, ids, &tag).await?);
        }
    }
    // A user that kept its UID took none of the IDs a bind needs.
    let ids = ids.filter(|_| !not_applied.iter().any(|line| ids::kept_the_uid(line)));
    Ok(Derived {
        image,
        mounts,
        replaced: replaced(&left_out, brought),
        not_applied,
        ids,
    })
}

/// The program of `brought` that `feature` installs, whatever its tag or digest.
fn installs(feature: &Feature, brought: &[Program]) -> Option<Program> {
    let key = feature.reference.key();
    brought.iter().copied().find(|p| p.feature() == key)
}

/// A line for each Feature of `left_out`, with the options that go with it.
fn replaced(left_out: &[Feature], brought: &[Program]) -> Vec<String> {
    let line = |f: &Feature| {
        let options: Vec<String> = f.options.iter().map(|(n, v)| format!("{n}={v}")).collect();
        let options = match options.as_slice() {
            [] => String::new(),
            some => format!(" with its options {}", some.join(", ")),
        };
        let program = installs(f, brought).map_or("the program", Program::name);
        format!(
            "the Feature {}{options}, since brood brings {program} itself",
            f.reference.written
        )
    };
    left_out.iter().map(line).collect()
}

/// The users `install.sh` is told of: the container's, the image's where the Definition names
/// none, and the remote one, the container's where it names none. Both are part of the tag, so
/// that an image built for one user serves no other.
fn users(definition: &Definition, base: &ImageInfo) -> (String, String) {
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
    (container_user, remote_user)
}

/// A Feature to install, with its metadata and the variables of its options.
#[derive(Clone, Debug)]
struct Step {
    resolved: Resolved,
    meta: FeatureMetadata,
    variables: BTreeMap<String, String>,
}

/// The tag of the derived image: the SHA-256 over the base image's id, with the users, and the
/// digest and option variables of each Feature, in the order installed (§5).
pub fn image_tag(base_id: &str, features: &[(&str, &BTreeMap<String, String>)]) -> String {
    let mut hash = Sha256::new();
    hash.update(base_id.as_bytes());
    for (digest, variables) in features {
        hash.update(b"\n");
        hash.update(digest.as_bytes());
        hash.update(b"\n");
        hash.update(
            serde_json::to_string(variables)
                .unwrap_or_default()
                .as_bytes(),
        );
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
# Another helper fetched it meanwhile: it stays as it is.
if [ -f "$d/devcontainer-feature.json" ]; then exit 0; fi
# A part folder of this helper's own, so that two fetches of one digest do not meet. Its name is
# not the process id, which is 1 in every helper's own namespace.
p="$(mktemp -d "$d.part.XXXXXX")"
trap 'rm -rf "$p"' EXIT
mkdir "$p/pulled"
oras pull -o "$p/pulled" -- "$1"
for f in "$p"/pulled/*; do
  case "$(head -c 2 "$f" | od -An -tx1 | tr -d ' \n')" in
    1f8b) tar -xzf "$f" -C "$p" ;;
    *) tar -xf "$f" -C "$p" ;;
  esac
done
rm -rf "$p/pulled"
if [ ! -f "$p/devcontainer-feature.json" ]; then
  echo "the artifact holds no devcontainer-feature.json" >&2
  exit 1
fi
# The first to finish wins; a later one leaves the finished folder alone. Another helper can
# finish between the test and the move: then the rename fails, or the move puts this part folder
# into the finished one, which takes it out again.
if [ ! -e "$d" ]; then mv "$p" "$d" 2>/dev/null || true; fi
rm -rf "$d/${p##*/}"
[ -f "$d/devcontainer-feature.json" ]
"#;

/// Fetches the Feature into the volume unless its subfolder holds it, and reads its
/// `devcontainer-feature.json`, refusing what Brood does not interpret (§3, §4).
async fn fetch<B: Backend>(backend: &B, r: &Resolved) -> Result<FeatureMetadata, CoreError> {
    backend.create_volume(VOLUME, &HashMap::new()).await?;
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
    backend.create_volume(VOLUME, &HashMap::new()).await?;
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
            tmpfs: Default::default(),
        }],
        userns: None,
        run_args: Default::default(),
        devices: Vec::new(),
        group_add: Vec::new(),
        security_opt: Vec::new(),
    }
}

/// Quotes `text` for a POSIX shell.
fn quoted(text: &str) -> String {
    format!("'{}'", text.replace('\'', r"'\''"))
}

/// The script that runs each Feature's `install.sh` as root, in order, from a copy of its own,
/// with its options and the users the specification passes, and removes the copy (§6). One that
/// fails ends it, naming the Feature and its status.
fn install_script(container_user: &str, remote_user: &str, steps: &[Step]) -> String {
    let mut script = format!(
        "set -e\n\
         home() {{ while IFS=: read -r n _ u _ _ h _; do \
         if [ \"$n\" = \"$1\" ] || [ \"$u\" = \"$1\" ]; then echo \"$h\"; return; fi; \
         done < /etc/passwd; }}\n\
         export _CONTAINER_USER={} _REMOTE_USER={}\n\
         _CONTAINER_USER_HOME=\"$(home \"$_CONTAINER_USER\")\"\n\
         _REMOTE_USER_HOME=\"$(home \"$_REMOTE_USER\")\"\n\
         export _CONTAINER_USER_HOME _REMOTE_USER_HOME\n",
        quoted(container_user),
        quoted(remote_user)
    );
    for step in steps {
        let pinned = step.resolved.pinned();
        script.push_str(&format!(
            "rm -rf {COPY_AT}\ncp -R {FEATURES_AT}/{} {COPY_AT}\ncd {COPY_AT}\n\
             echo {}\nset +e\n(\n",
            step.resolved.hex(),
            quoted(&format!("brood: installing the Feature {pinned}"))
        ));
        for (name, value) in &step.variables {
            script.push_str(&format!("export {name}={}\n", quoted(value)));
        }
        script.push_str(&format!(
            "chmod +x ./install.sh && ./install.sh\n)\nstatus=$?\nset -e\n\
             if [ \"$status\" -ne 0 ]; then echo {} \"$status\" >&2; exit \"$status\"; fi\n\
             cd /\nrm -rf {COPY_AT}\n",
            quoted(&format!(
                "brood: the install.sh of the Feature {pinned} ended with"
            ))
        ));
    }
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

/// The environment of the derived image: the base image's, with each Feature's
/// `containerEnv` added in the order installed, its variables substituted from the environment
/// so far, a variable of the same name replaced (§7).
fn merged_env(base: &[String], steps: &[Step]) -> Result<Vec<String>, CoreError> {
    let mut env: Vec<String> = base.to_vec();
    for step in steps {
        for (name, value) in &step.meta.container_env {
            if name.is_empty() || name.contains(['=', '\0']) {
                return Err(CoreError::Workspace(format!(
                    "the Feature {}: containerEnv: '{name}' is no variable name brood can set",
                    step.resolved.feature.reference
                )));
            }
            let value = substituted(value, &env).map_err(|why| {
                CoreError::Workspace(format!(
                    "the Feature {}: containerEnv: {name}: {why}",
                    step.resolved.feature.reference
                ))
            })?;
            env.retain(|pair| pair.split_once('=').map_or(pair.as_str(), |(n, _)| n) != name);
            env.push(format!("{name}={value}"));
        }
    }
    Ok(env)
}

/// Gives the remote user the host user's IDs where `ids` are given, installs the Features into
/// one container of the base image, commits it to the tag, and removes it; an `install.sh` that
/// fails writes no tag (§6 to §8). Returns what of the IDs the image keeps, one line each
/// (ARC-host-ids-gated-per-engine §5).
async fn install<B: Backend>(
    backend: &B,
    definition: &Definition,
    base: &ImageInfo,
    steps: &[Step],
    env: Vec<String>,
    ids: Option<HostIds>,
    tag: &str,
) -> Result<Vec<String>, CoreError> {
    let pinned: Vec<String> = steps.iter().map(|s| s.resolved.pinned()).collect();
    let label = serde_json::Value::from(pinned).to_string();
    let mut labels = base.labels.clone();
    labels.insert(FEATURES_LABEL.to_string(), label.clone());
    let container = backend
        .create(ContainerSpec {
            image: definition.image.clone(),
            labels: HashMap::from([(FEATURES_LABEL.to_string(), label)]),
            // The whole environment, so that each `install.sh` runs with what the image will
            // carry.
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
                target: FEATURES_AT.into(),
                read_only: true,
                subpath: None,
                tmpfs: Default::default(),
            }],
            userns: None,
            run_args: Default::default(),
            devices: Vec::new(),
            group_add: Vec::new(),
            security_opt: Vec::new(),
        })
        .await?;
    let built = async {
        backend.start(&container).await?;
        let (container_user, remote_user) = users(definition, base);
        // The IDs change before the first `install.sh` (ARC-host-ids-gated-per-engine §7).
        let mut script = match ids {
            Some(i) => format!(
                "/bin/sh -c {} - {} {} {} '' || exit $?\n",
                quoted(ids::SCRIPT),
                quoted(&remote_user),
                i.uid,
                i.gid
            ),
            None => String::new(),
        };
        script.push_str(&install_script(&container_user, &remote_user, steps));
        let command = vec!["/bin/sh".into(), "-c".into(), script];
        let (code, output) = backend.run(&container, command, Some("0".into())).await?;
        if code != 0 {
            return Err(CoreError::Workspace(format!(
                "installing the Features failed with {code}:\n{}",
                output.trim_end()
            )));
        }
        let kept: Vec<String> = output
            .lines()
            .filter_map(|l| l.strip_prefix(ids::KEPT))
            .map(String::from)
            .collect();
        let mut labels = labels;
        if !kept.is_empty() {
            labels.insert(
                ids::KEPT_LABEL.to_string(),
                serde_json::Value::from(kept.clone()).to_string(),
            );
        }
        let config = ImageInfo {
            id: String::new(),
            architecture: String::new(),
            user: base.user.clone(),
            env,
            entrypoint: base.entrypoint.clone(),
            cmd: base.cmd.clone(),
            working_dir: base.working_dir.clone(),
            labels,
        };
        if let Err(e) = backend.commit(&container, REPOSITORY, tag, config).await {
            // Another start of the same base, users, IDs, and Features may have committed the
            // tag first; its image is the one this would be, as the tag hashes all of them (§5).
            // The engine may refuse the tag while that commit still writes it, so the image is
            // looked for a while.
            let image = format!("{REPOSITORY}:{tag}");
            let mut looks = 0;
            while !matches!(backend.image(&image).await, Ok(Some(_))) {
                looks += 1;
                if looks == COMMITTED_LOOKS {
                    return Err(e);
                }
                tokio::time::sleep(COMMITTED_PAUSE).await;
            }
        }
        Ok(kept)
    }
    .await;
    let _ = backend.remove(&container).await;
    built
}

#[cfg(test)]
mod tests {
    //! Verifies: ARC-features-fetched-and-committed API-definition-subset-grown-by-adrs
    use super::*;
    use crate::fake::FakeBackend;
    use brood_devcontainer::FeatureRef;

    const GH: &str = "ghcr.io/devcontainers/features/github-cli:1";
    const DIGEST: &str = "sha256:13b301a039ce9e0bb07d45ea0c106c946cfff01c3b9844bbec6b0c7bacba8de3";
    const OTHER: &str = "sha256:bd7ab48a832228f633239277552c30b353867fef2e5b037e064b4e64f0b843f2";

    fn hex(digest: &str) -> &str {
        digest.trim_start_matches("sha256:")
    }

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

    /// A Definition of `debian` with the Features `features`, a JSON object.
    fn definition_of(features: &str) -> Definition {
        let source = std::env::temp_dir().join("brood-features-unit");
        brood_devcontainer::resolve(
            &source,
            &source.join(".devcontainer/devcontainer.json"),
            &format!(r#"{{ "image": "debian", "remoteUser": "dev", "features": {features} }}"#),
            &|_| None,
        )
        .unwrap()
    }

    fn definition(locked: Option<&str>) -> Definition {
        let mut d = definition_of(&format!(r#"{{ "{GH}": {{}} }}"#));
        d.features[0].locked = locked.map(String::from);
        d
    }

    /// Puts the metadata `text` of the Feature with `digest` into the fake's volume.
    fn hold(backend: &FakeBackend, digest: &str, text: &str) {
        backend.files.lock().unwrap().insert(
            format!("/features/{}/devcontainer-feature.json", hex(digest)),
            metadata_archive(text),
        );
    }

    /// A fake that holds the base image, resolves every tag to `DIGEST`, and whose volume holds
    /// the GitHub CLI Feature once `fetched` is true.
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
            hold(
                &backend,
                DIGEST,
                r#"{ "id": "github-cli", "options": { "version": { "default": "latest" } },
                     "containerEnv": { "GH_PAGER": "cat" } }"#,
            );
        }
        backend
    }

    fn no_options() -> BTreeMap<String, String> {
        BTreeMap::new()
    }

    /// The script the installing container ran.
    fn script(backend: &FakeBackend) -> String {
        let runs = backend.runs.lock().unwrap();
        let (command, user, _) = runs.last().unwrap();
        assert_eq!(user.as_deref(), Some("0"));
        command.last().unwrap().clone()
    }

    // Verifies: OPS-programs-installed-from-host-copies
    #[tokio::test]
    async fn a_feature_of_a_program_brood_brings_is_left_out_and_named_with_its_options() {
        let backend = engine(true);
        let claude = "ghcr.io/anthropics/devcontainer-features/claude-code@";
        let d = definition_of(&format!(
            r#"{{ "{GH}": {{ "version": "2.0" }}, "{claude}{OTHER}": {{}} }}"#
        ));
        let brought = [Program::Gh, Program::Claude];
        let derived = derive(&backend, &d, None, &brought, None, &|_| {})
            .await
            .unwrap();
        assert_eq!(derived.image, "debian");
        let named = |what: &str| derived.replaced.iter().any(|line| line.contains(what));
        assert_eq!(derived.replaced.len(), 2, "{:?}", derived.replaced);
        assert!(named(
            "github-cli:1 with its options version=2.0, since brood brings gh itself"
        ));
        assert!(named("brings Claude Code itself"));
        // Nothing is fetched, and nothing installed.
        assert!(backend.created.lock().unwrap().is_empty());

        // One that Brood does not bring is installed, as the Definition says.
        hold(&backend, OTHER, r#"{ "id": "claude-code" }"#);
        let derived = derive(&backend, &d, None, &[Program::Gh], None, &|_| {}).await;
        let derived = derived.unwrap();
        assert_eq!(derived.replaced.len(), 1, "{:?}", derived.replaced);
        assert!(derived.image.starts_with("brood-features:"));
    }

    // Verifies: OPS-programs-installed-from-host-copies
    #[tokio::test]
    async fn a_feature_another_one_needs_stays_with_the_options_of_the_definition() {
        let backend = engine(true);
        let needs = format!(r#"{{ "id": "needs", "dependsOn": {{ "{GH}": {{}} }} }}"#);
        hold(&backend, OTHER, &needs);
        let d = definition_of(&format!(
            r#"{{ "{GH}": {{ "version": "2.0" }}, "ghcr.io/me/f/needs@{OTHER}": {{}} }}"#
        ));
        let derived = derive(&backend, &d, None, &[Program::Gh], None, &|_| {}).await;
        assert!(derived.unwrap().replaced.is_empty());
        let script = script(&backend);
        assert!(
            script.contains("2.0") && script.contains("latest"),
            "{script}"
        );
    }

    #[test]
    fn the_tag_hashes_the_base_the_digests_and_the_options() {
        let none = no_options();
        let some = BTreeMap::from([("VERSION".to_string(), "2".to_string())]);
        let tag = image_tag("sha256:base", &[(DIGEST, &none)]);
        assert_eq!(tag.len(), 64);
        assert_eq!(tag, image_tag("sha256:base", &[(DIGEST, &none)]));
        assert_ne!(tag, image_tag("sha256:other", &[(DIGEST, &none)]));
        assert_ne!(tag, image_tag("sha256:base", &[(OTHER, &none)]));
        assert_ne!(tag, image_tag("sha256:base", &[(DIGEST, &some)]));
    }

    const IDS: HostIds = HostIds {
        uid: 1001,
        gid: 1001,
    };

    #[tokio::test]
    async fn the_remote_user_takes_the_host_ids_before_the_first_install_sh() {
        // Verifies: ARC-host-ids-gated-per-engine
        let backend = engine(true);
        let derived = derive(&backend, &definition(None), Some(IDS), &[], None, &|_| {})
            .await
            .unwrap();
        let variables = BTreeMap::from([("VERSION".to_string(), "latest".to_string())]);
        let tag = image_tag("sha256:base\nroot\ndev\n1001:1001", &[(DIGEST, &variables)]);
        assert_eq!(derived.image, format!("brood-features:{tag}"));
        assert_eq!(derived.ids, Some(IDS));
        let script = script(&backend);
        let ids = script.find("'dev' 1001 1001 ''").expect(&script);
        let install = script.find("./install.sh").unwrap();
        assert!(ids < install, "{script}");
        // A script that fails ends the build.
        assert!(script.contains("'' || exit $?"), "{script}");
    }

    #[tokio::test]
    async fn a_definition_without_features_gets_an_image_only_for_the_ids() {
        // Verifies: ARC-host-ids-gated-per-engine
        let backend = engine(false);
        let plain = definition_of("{}");
        let derived = derive(&backend, &plain, None, &[], None, &|_| {})
            .await
            .unwrap();
        assert_eq!(derived.image, "debian");
        assert!(backend.runs.lock().unwrap().is_empty());

        let derived = derive(&backend, &plain, Some(IDS), &[], None, &|_| {})
            .await
            .unwrap();
        let tag = image_tag("sha256:base\nroot\ndev\n1001:1001", &[]);
        assert_eq!(derived.image, format!("brood-features:{tag}"));
        assert!(script(&backend).contains("'dev' 1001 1001 ''"));
        assert!(
            backend
                .calls
                .lock()
                .unwrap()
                .iter()
                .any(|c| c.ends_with(&format!("brood-features:{tag}")))
        );
    }

    #[tokio::test]
    async fn a_tag_another_start_committed_first_serves_and_a_failed_commit_otherwise_ends_it() {
        // Verifies: ARC-features-fetched-and-committed
        // The other start's image stands at once, or only once its commit ends a while later.
        for standing in [Some(0), Some(30), None] {
            let backend = FakeBackend {
                commit_fails: Some(("image already exists".into(), standing)),
                ..engine(true)
            };
            let derived = derive(&backend, &definition(None), Some(IDS), &[], None, &|_| {}).await;
            match standing {
                Some(_) => assert!(derived.unwrap().image.starts_with("brood-features:")),
                None => assert!(
                    matches!(&derived, Err(CoreError::Engine(m)) if m == "image already exists"),
                    "{:?}",
                    derived.map(|d| d.image)
                ),
            }
            // The container of the install is removed either way.
            let calls = backend.calls.lock().unwrap();
            assert!(calls.iter().any(|c| c.starts_with("remove")), "{calls:?}");
        }
    }

    #[tokio::test]
    async fn root_keeps_its_ids_and_what_the_image_keeps_is_named() {
        // Verifies: ARC-host-ids-gated-per-engine
        let backend = engine(false);
        let source = std::env::temp_dir().join("brood-features-unit");
        let as_root = brood_devcontainer::resolve(
            &source,
            &source.join(".devcontainer/devcontainer.json"),
            r#"{ "image": "debian" }"#,
            &|_| None,
        )
        .unwrap();
        let derived = derive(&backend, &as_root, Some(IDS), &[], None, &|_| {})
            .await
            .unwrap();
        assert_eq!(derived.image, "debian");

        // The installing container's output names what stays.
        backend.run_answers.lock().unwrap().push((
            "'dev' 1001 1001".into(),
            0,
            "brood-kept: the remote user dev keeps the UID 1000, since x holds 1001\n".into(),
        ));
        let derived = derive(
            &backend,
            &definition_of("{}"),
            Some(IDS),
            &[],
            None,
            &|_| {},
        )
        .await
        .unwrap();
        assert_eq!(
            derived.not_applied,
            ["the remote user dev keeps the UID 1000, since x holds 1001"]
        );
        // A kept UID is no ID taken, so no user namespace follows from it.
        assert_eq!(derived.ids, None);
        // The image built before names it again, without a run.
        let runs = backend.runs.lock().unwrap().len();
        let again = derive(
            &backend,
            &definition_of("{}"),
            Some(IDS),
            &[],
            None,
            &|_| {},
        )
        .await
        .unwrap();
        assert_eq!(again.not_applied, derived.not_applied);
        assert_eq!(backend.runs.lock().unwrap().len(), runs);
    }

    #[tokio::test]
    async fn a_feature_is_resolved_installed_as_root_and_committed_to_its_tag() {
        let backend = engine(true);
        let derived = derive(&backend, &definition(None), None, &[], None, &|_| {})
            .await
            .unwrap();
        let variables = BTreeMap::from([("VERSION".to_string(), "latest".to_string())]);
        let tag = image_tag("sha256:base\nroot\ndev", &[(DIGEST, &variables)]);
        assert_eq!(derived.image, format!("brood-features:{tag}"));

        let created = backend.created.lock().unwrap();
        // The helper resolved the tag, as root, with the volume mounted.
        assert_eq!(created[0].image, HELPER_IMAGE);
        assert_eq!(created[0].entrypoint, ["/bin/oras", "resolve", "--", GH]);
        assert_eq!(created[0].user.as_deref(), Some("0"));
        // The installing container is the base image's, with the volume mounted read-only.
        let installing = created.last().unwrap();
        assert_eq!(installing.image, "debian");
        assert_eq!(installing.user, None);
        assert_eq!(installing.env, ["PATH=/usr/bin", "GH_PAGER=cat"]);
        let mount = &installing.mounts[0];
        assert_eq!(mount.target, FEATURES_AT);
        assert!(mount.read_only);
        drop(created);

        let script = script(&backend);
        for part in [
            "export _CONTAINER_USER='root' _REMOTE_USER='dev'",
            &format!("cp -R /brood-features/{} /tmp/brood-feature", hex(DIGEST)),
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
        let committed = backend.images.lock().unwrap()[&derived.image].clone();
        assert_eq!(committed.cmd, ["bash"]);
        assert_eq!(committed.env, ["PATH=/usr/bin", "GH_PAGER=cat"]);
        assert_eq!(
            committed.labels[FEATURES_LABEL],
            format!(r#"["ghcr.io/devcontainers/features/github-cli@{DIGEST}"]"#)
        );
    }

    #[tokio::test]
    async fn another_remote_user_builds_another_image() {
        let backend = engine(true);
        let first = derive(&backend, &definition(None), None, &[], None, &|_| {})
            .await
            .unwrap();
        let mut other = definition(None);
        other.remote_user = Some("someone".into());
        let second = derive(&backend, &other, None, &[], None, &|_| {})
            .await
            .unwrap();
        assert_ne!(first.image, second.image);
        assert!(script(&backend).contains("_REMOTE_USER='someone'"));
    }

    #[tokio::test]
    async fn an_image_built_before_is_used_without_installing() {
        let backend = engine(true);
        derive(&backend, &definition(None), None, &[], None, &|_| {})
            .await
            .unwrap();
        let before = backend.created.lock().unwrap().len();
        let derived = derive(&backend, &definition(None), None, &[], None, &|_| {})
            .await
            .unwrap();
        assert!(derived.image.starts_with("brood-features:"));
        // No fetch helper ran the second time: the volume held the Feature.
        assert!(
            backend.created.lock().unwrap()[before..].iter().all(|c| c
                .entrypoint
                .first()
                .map(String::as_str)
                != Some("/bin/sh"))
        );
        let commits = backend
            .calls
            .lock()
            .unwrap()
            .iter()
            .filter(|c| c.starts_with("commit"))
            .count();
        assert_eq!(commits, 1);
        assert_eq!(backend.runs.lock().unwrap().len(), 1);
    }

    #[tokio::test]
    async fn a_locked_digest_is_installed_without_resolving_the_tag() {
        let mut backend = engine(true);
        backend.log = format!("{OTHER}\n");
        derive(
            &backend,
            &definition(Some(DIGEST)),
            None,
            &[],
            None,
            &|_| {},
        )
        .await
        .unwrap();
        assert!(
            backend
                .created
                .lock()
                .unwrap()
                .iter()
                .all(|c| c.entrypoint.get(1).map(String::as_str) != Some("resolve"))
        );
        assert!(script(&backend).contains(hex(DIGEST)));
    }

    /// Runs the fetch script on this host with `/features` at `root`, and an `oras` that writes a
    /// gzipped Feature, as two helpers at once do: each in a part folder of its own.
    #[test]
    fn two_fetches_of_one_digest_at_once_each_finish() {
        let root = std::env::temp_dir().join(format!("brood-fetch-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let bin = root.join("bin");
        let features = root.join("features");
        std::fs::create_dir_all(&bin).unwrap();
        std::fs::create_dir_all(&features).unwrap();
        let oras = bin.join("oras");
        std::fs::write(
            &oras,
            "#!/bin/sh\nset -e\nout=\"$3\"\nsrc=$(mktemp -d)\n\
             echo '{\"id\":\"x\"}' > \"$src/devcontainer-feature.json\"\nsleep 0.2\n\
             tar -czf \"$out/feature.tgz\" -C \"$src\" .\n",
        )
        .unwrap();
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(&oras, std::fs::Permissions::from_mode(0o755)).unwrap();
        let script = FETCH.replace("/features", &features.display().to_string());
        let path = format!(
            "{}:{}",
            bin.display(),
            std::env::var("PATH").unwrap_or_default()
        );
        let runs: Vec<_> = (0..2)
            .map(|_| {
                std::process::Command::new("sh")
                    .args(["-c", &script, "sh", "registry/x@sha256:00", "abc"])
                    .env("PATH", &path)
                    .spawn()
                    .unwrap()
            })
            .collect();
        for mut run in runs {
            assert!(run.wait().unwrap().success());
        }
        assert!(features.join("abc/devcontainer-feature.json").is_file());
        let left: Vec<_> = std::fs::read_dir(&features)
            .unwrap()
            .map(|e| e.unwrap().file_name())
            .filter(|n| n != "abc")
            .collect();
        assert!(left.is_empty(), "{left:?}");
    }

    /// Runs the fetch script on this host with `/features` at `root`, where another helper
    /// finishes the same digest between the script's test and its move. A `mv` on the `PATH`
    /// makes the finished folder first, then either fails as busybox's rename does, or moves into
    /// it as GNU's does. Either way the fetch succeeds and the finished folder holds no part.
    #[test]
    fn a_fetch_that_another_finishes_first_leaves_the_finished_folder_alone() {
        for (case, then) in [("fails", "exit 1"), ("moves-into", "exec /bin/mv \"$@\"")] {
            let root =
                std::env::temp_dir().join(format!("brood-race-{case}-{}", std::process::id()));
            let _ = std::fs::remove_dir_all(&root);
            let bin = root.join("bin");
            let features = root.join("features");
            std::fs::create_dir_all(&bin).unwrap();
            std::fs::create_dir_all(&features).unwrap();
            let oras = bin.join("oras");
            std::fs::write(
                &oras,
                "#!/bin/sh\nset -e\nout=\"$3\"\nsrc=$(mktemp -d)\n\
                 echo '{\"id\":\"x\"}' > \"$src/devcontainer-feature.json\"\n\
                 tar -czf \"$out/feature.tgz\" -C \"$src\" .\n",
            )
            .unwrap();
            let mv = bin.join("mv");
            std::fs::write(
                &mv,
                format!(
                    "#!/bin/sh\nmkdir -p \"$2\"\n\
                     echo '{{\"id\":\"first\"}}' > \"$2/devcontainer-feature.json\"\n{then}\n"
                ),
            )
            .unwrap();
            use std::os::unix::fs::PermissionsExt;
            for f in [&oras, &mv] {
                std::fs::set_permissions(f, std::fs::Permissions::from_mode(0o755)).unwrap();
            }
            let script = FETCH.replace("/features", &features.display().to_string());
            let path = format!(
                "{}:{}",
                bin.display(),
                std::env::var("PATH").unwrap_or_default()
            );
            let status = std::process::Command::new("sh")
                .args(["-c", &script, "sh", "registry/x@sha256:00", "abc"])
                .env("PATH", &path)
                .status()
                .unwrap();
            assert!(status.success(), "{case}");
            let finished = features.join("abc");
            assert_eq!(
                std::fs::read_to_string(finished.join("devcontainer-feature.json")).unwrap(),
                "{\"id\":\"first\"}\n",
                "{case}"
            );
            let inside: Vec<_> = std::fs::read_dir(&finished)
                .unwrap()
                .map(|e| e.unwrap().file_name())
                .filter(|n| n != "devcontainer-feature.json")
                .collect();
            assert!(inside.is_empty(), "{case}: {inside:?}");
            let left: Vec<_> = std::fs::read_dir(&features)
                .unwrap()
                .map(|e| e.unwrap().file_name())
                .filter(|n| n != "abc")
                .collect();
            assert!(left.is_empty(), "{case}: {left:?}");
            let _ = std::fs::remove_dir_all(&root);
        }
    }

    #[tokio::test]
    async fn a_feature_missing_from_the_volume_is_fetched_by_its_digest() {
        let backend = engine(false);
        // The fetch puts nothing into the fake's volume, so the read after it finds none.
        let error = derive(
            &backend,
            &definition(Some(DIGEST)),
            None,
            &[],
            None,
            &|_| {},
        )
        .await
        .unwrap_err()
        .to_string();
        assert!(error.contains("no devcontainer-feature.json"), "{error}");
        let created = backend.created.lock().unwrap();
        let fetch = created
            .iter()
            .find(|c| c.entrypoint.first().map(String::as_str) == Some("/bin/sh"))
            .unwrap();
        assert_eq!(
            fetch.entrypoint[4..],
            [
                format!("ghcr.io/devcontainers/features/github-cli@{DIGEST}"),
                hex(DIGEST).to_string()
            ]
        );
    }

    #[tokio::test]
    async fn a_feature_property_brood_does_not_interpret_refuses_before_any_install() {
        let backend = engine(false);
        hold(&backend, DIGEST, r#"{ "id": "x", "privileged": true }"#);
        let error = derive(
            &backend,
            &definition(Some(DIGEST)),
            None,
            &[],
            None,
            &|_| {},
        )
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
            "E: Unable to locate package gh\nbrood: the install.sh of the Feature x ended with 1"
                .into(),
        ));
        let error = derive(&backend, &definition(None), None, &[], None, &|_| {})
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
        let derived = derive(&backend, &d, None, &[], None, &|_| {})
            .await
            .unwrap();
        assert_eq!(derived.image, "debian");
        assert!(backend.created.lock().unwrap().is_empty());
    }

    #[tokio::test]
    async fn a_dependency_is_fetched_and_installed_first_with_its_options_and_its_lock() {
        let base = "ghcr.io/x/base:1";
        let mut d = definition_of(&format!(r#"{{ "{GH}": {{ "version": "2.40.0" }} }}"#));
        d.features[0].locked = Some(DIGEST.into());
        // The lockfile pins the dependency to OTHER; no tag is resolved at all.
        let text = format!(
            r#"{{ "features": {{ "{base}": {{ "resolved": "ghcr.io/x/base@{OTHER}" }} }} }}"#
        );
        d.lock = Some(brood_devcontainer::Lock {
            file: "/s/.devcontainer/devcontainer-lock.json".into(),
            text,
        });
        let backend = engine(false);
        hold(
            &backend,
            DIGEST,
            &format!(
                r#"{{ "id": "github-cli", "dependsOn": {{ "{base}": {{ "flag": true }} }},
                     "options": {{ "version": {{ "default": "latest" }} }},
                     "containerEnv": {{ "PATH": "/opt/gh:${{PATH}}" }},
                     "capAdd": ["SYS_PTRACE"] }}"#
            ),
        );
        hold(
            &backend,
            OTHER,
            r#"{ "id": "base", "containerEnv": { "PATH": "/opt/base:$PATH" },
                 "mounts": [ "type=volume,source=cache,target=/cache" ] }"#,
        );
        let phases = std::sync::Mutex::new(Vec::new());
        let progress = |p: Phase| {
            phases
                .lock()
                .unwrap()
                .push(format!("{} {}", p.key(), p.detail().unwrap_or("")))
        };
        let derived = derive(&backend, &d, None, &[], None, &progress)
            .await
            .unwrap();

        let script = script(&backend);
        let base_at = script
            .find(&format!("/brood-features/{}", hex(OTHER)))
            .unwrap();
        let gh_at = script
            .find(&format!("/brood-features/{}", hex(DIGEST)))
            .unwrap();
        assert!(base_at < gh_at, "{script}");
        assert!(script.contains("export FLAG='true'"), "{script}");
        assert!(script.contains("export VERSION='2.40.0'"), "{script}");
        assert!(
            backend
                .created
                .lock()
                .unwrap()
                .iter()
                .all(|c| c.entrypoint.get(1).map(String::as_str) != Some("resolve"))
        );
        let committed = backend.images.lock().unwrap()[&derived.image].clone();
        assert_eq!(
            committed.env,
            ["GH_PAGER=less", "PATH=/opt/gh:/opt/base:/usr/bin"]
        );
        assert_eq!(derived.mounts[0].target, "/cache");
        assert_eq!(derived.not_applied.len(), 1);
        assert!(derived.not_applied[0].contains("capAdd SYS_PTRACE"));
        let phases = phases.lock().unwrap();
        assert_eq!(phases.len(), 3, "{phases:?}");
        assert!(phases[2].starts_with("installing-feature ghcr.io/x/base@"));
    }

    #[tokio::test]
    async fn a_dependency_written_otherwise_but_of_the_same_digest_installs_once() {
        // Every tag resolves to DIGEST, so the untagged dependency is the GitHub CLI Feature the
        // definition names; the other Feature is pinned to OTHER.
        let mut d = definition_of(&format!(r#"{{ "{GH}": {{}}, "ghcr.io/x/b:1": {{}} }}"#));
        for f in &mut d.features {
            if f.reference.written != GH {
                f.locked = Some(OTHER.into());
            }
        }
        let backend = engine(true);
        hold(
            &backend,
            OTHER,
            r#"{ "id": "b", "dependsOn": { "ghcr.io/devcontainers/features/github-cli": {} } }"#,
        );
        derive(&backend, &d, None, &[], None, &|_| {})
            .await
            .unwrap();
        let script = script(&backend);
        assert_eq!(
            script.matches("brood: installing the Feature").count(),
            2,
            "{script}"
        );
        let gh_at = script.find(hex(DIGEST)).unwrap();
        let b_at = script.find(hex(OTHER)).unwrap();
        assert!(gh_at < b_at, "{script}");
    }

    #[test]
    fn a_containerenv_modifier_is_refused_by_feature_and_variable() {
        assert_eq!(
            substituted("$HOME/.cache:${MISSING}$", &["HOME=/root".to_string()]).unwrap(),
            "/root/.cache:$"
        );
        let why = substituted("${PATH:-/bin}", &[]).unwrap_err();
        assert!(why.contains("${PATH:-/bin}"), "{why}");
    }

    #[test]
    fn a_value_is_quoted_for_the_shell() {
        assert_eq!(quoted("it's"), r"'it'\''s'");
        let reference = FeatureRef::parse(GH).unwrap();
        assert_eq!(reference.pullable(), GH);
    }
}
