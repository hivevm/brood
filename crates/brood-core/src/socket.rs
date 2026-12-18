//! The container engine's socket, which no Workspace may reach (Q-1): for every
//! source, a mount of the socket is left out of the container, and a mount of a folder that holds
//! it is refused (SEC-engine-socket-left-out §6).

use std::path::{Path, PathBuf};

use brood_devcontainer::Definition;

use crate::claude::resolved;
use crate::{CoreError, Mount};

/// The engine's sockets on this host that exist: the one `DOCKER_HOST` names, and the places
/// Docker and Podman put theirs, rootful and rootless.
fn sockets(env: &dyn Fn(&str) -> Option<String>) -> Vec<PathBuf> {
    let set = |name: &str| env(name).filter(|v| !v.is_empty());
    let mut places: Vec<PathBuf> = [
        "/var/run/docker.sock",
        "/run/docker.sock",
        "/var/run/podman/podman.sock",
        "/run/podman/podman.sock",
    ]
    .iter()
    .map(PathBuf::from)
    .collect();
    if let Some(path) = set("DOCKER_HOST").and_then(|h| h.strip_prefix("unix://").map(String::from))
    {
        places.push(PathBuf::from(path));
    }
    if let Some(runtime) = set("XDG_RUNTIME_DIR") {
        places.push(Path::new(&runtime).join("docker.sock"));
        places.push(Path::new(&runtime).join("podman/podman.sock"));
    }
    if let Some(ids) = crate::ids::HostIds::of_this_user() {
        let runtime = PathBuf::from(format!("/run/user/{}", ids.uid));
        places.push(runtime.join("docker.sock"));
        places.push(runtime.join("podman/podman.sock"));
    }
    if let Some(home) = set("HOME") {
        places.push(Path::new(&home).join(".docker/run/docker.sock"));
    }
    let mut found: Vec<PathBuf> = places
        .iter()
        .filter_map(|p| std::fs::canonicalize(p).ok())
        .collect();
    found.sort();
    found.dedup();
    found
}

/// Takes each mount whose source is one of the engine's sockets, found through `env`, out of
/// `definition`, and names it among what Brood does not act on. Refuses, before any call to the
/// engine, a mount of a folder that holds one, and a workspace mount that reaches one.
pub fn leave_out_engine_socket(
    definition: &mut Definition,
    env: &dyn Fn(&str) -> Option<String>,
) -> Result<(), CoreError> {
    let sockets = sockets(env);
    leave_out_among(definition, &sockets)
}

fn leave_out_among(definition: &mut Definition, sockets: &[PathBuf]) -> Result<(), CoreError> {
    let refused = |mount: &Mount, socket: &Path| {
        CoreError::Workspace(format!(
            "{}: the mount {} → {} reaches the container engine's socket ({}), which no \
             Workspace may reach",
            definition.file.display(),
            mount.source.as_deref().unwrap_or_default(),
            mount.target,
            socket.display()
        ))
    };
    if let Some((_, socket)) = reached(&definition.workspace_mount, sockets) {
        return Err(refused(&definition.workspace_mount, socket));
    }
    let mut kept = Vec::new();
    let mut left_out = Vec::new();
    for mount in &definition.mounts {
        match reached(mount, sockets) {
            None => kept.push(mount.clone()),
            Some((source, socket)) if source == socket => left_out.push(format!(
                "the mount {} → {} of the container engine's socket, which no Workspace may reach,",
                mount.source.as_deref().unwrap_or_default(),
                mount.target
            )),
            Some((_, socket)) => return Err(refused(mount, socket)),
        }
    }
    definition.mounts = kept;
    definition.not_acted_on.extend(left_out);
    Ok(())
}

/// The resolved source of `mount` and the socket it is or holds, where it reaches one.
fn reached<'s>(mount: &Mount, sockets: &'s [PathBuf]) -> Option<(PathBuf, &'s Path)> {
    // A mount from the host, by the one rule of `host_path`; a source that is no absolute path
    // reaches no socket the engine would mount (SEC-engine-socket-left-out §6).
    let source = resolved(crate::host_path(mount).filter(|s| s.is_absolute())?);
    let socket = sockets.iter().find(|s| s.starts_with(&source))?;
    Some((source, socket))
}

#[cfg(test)]
mod tests {
    //! Verifies: SEC-engine-socket-left-out Q-1
    use super::*;

    fn definition(mounts: &str) -> Definition {
        let text = format!(r#"{{ "image": "debian", "mounts": [ {mounts} ] }}"#);
        brood_devcontainer::resolve(
            Path::new("/src/alpha"),
            Path::new("/src/alpha/.devcontainer.json"),
            &text,
            &|_| None,
        )
        .unwrap()
    }

    /// A folder `run/podman` with a socket in it and a link to that socket, and the sockets found.
    fn host(case: &str) -> (PathBuf, Vec<PathBuf>) {
        let root = std::env::temp_dir().join(format!("brood-socket-{case}-{}", std::process::id()));
        let socket = root.join("run/podman/podman.sock");
        std::fs::create_dir_all(socket.parent().unwrap()).unwrap();
        std::fs::write(&socket, "").unwrap();
        let link = root.join("link.sock");
        let _ = std::fs::remove_file(&link);
        std::os::unix::fs::symlink(&socket, &link).unwrap();
        (root, vec![std::fs::canonicalize(&socket).unwrap()])
    }

    #[test]
    fn a_mount_of_the_socket_is_left_out_and_named() {
        let (root, sockets) = host("left-out");
        let r = root.display();
        for (source, mount) in [
            (
                format!("{r}/run/podman/podman.sock"),
                "source={},target=/s,type=bind",
            ),
            (
                format!("{r}/run/podman/../podman/podman.sock"),
                "source={},target=/s,type=bind",
            ),
            (format!("{r}/link.sock"), "source={},target=/s,type=bind"),
            (
                format!("{r}/run/podman/podman.sock"),
                "source={},target=/s,type=volume",
            ),
        ] {
            let mount = mount.replace("{}", &source);
            let mut definition = definition(&format!(
                r#""source={r}/other,target=/o,type=bind", "{mount}", "source=cache,target=/c,type=volume""#
            ));
            leave_out_among(&mut definition, &sockets).unwrap_or_else(|e| panic!("{mount}: {e}"));
            let targets: Vec<_> = definition.mounts.iter().map(|m| &m.target).collect();
            assert_eq!(targets, ["/o", "/c"], "{mount}");
            let [named] = definition.not_acted_on.as_slice() else {
                panic!("{mount}: {:?}", definition.not_acted_on);
            };
            assert!(named.contains(&format!("{source} → /s")), "{named}");
        }
    }

    #[test]
    fn a_mount_of_a_folder_that_holds_the_socket_is_refused() {
        let (root, sockets) = host("refused");
        let r = root.display();
        for source in [
            format!(r#""source={r}/run,target=/r,type=bind""#),
            format!(r#"{{ "type": "bind", "source": "{r}", "target": "/r" }}"#),
            format!(r#""source={r}/run,target=/v,type=volume""#),
        ] {
            let error = leave_out_among(&mut definition(&source), &sockets)
                .unwrap_err()
                .to_string();
            assert!(
                error.contains("container engine's socket"),
                "{source}: {error}"
            );
        }
        // The workspace mount is refused for the socket itself too: without it there is no
        // Workspace.
        for source in ["run", "run/podman/podman.sock"] {
            let mut definition = definition("");
            definition.workspace_mount.source = Some(format!("{r}/{source}"));
            let error = leave_out_among(&mut definition, &sockets)
                .unwrap_err()
                .to_string();
            assert!(
                error.contains("container engine's socket"),
                "{source}: {error}"
            );
        }
    }
}
