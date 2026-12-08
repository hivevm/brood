//! The container engine's socket, which no Workspace may reach (Q-1): a bind of the Definition
//! whose source is the socket, or a folder that holds it, is refused for every source
//! (SEC-logins-shared-with-local-sources §6).

use std::path::{Path, PathBuf};

use brood_devcontainer::Definition;

use crate::CoreError;
use crate::claude::resolved;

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

/// Refuses, before any call to the engine, a bind of `definition`, or a volume mount with an
/// absolute source, that reaches one of the engine's sockets found through `env`.
pub fn refuse_engine_socket(
    definition: &Definition,
    env: &dyn Fn(&str) -> Option<String>,
) -> Result<(), CoreError> {
    let sockets = sockets(env);
    refuse_among(definition, &sockets)
}

fn refuse_among(definition: &Definition, sockets: &[PathBuf]) -> Result<(), CoreError> {
    let own = std::iter::once(&definition.workspace_mount).chain(&definition.mounts);
    for mount in own {
        // A mount from the host, by the one rule of `host_path`; a source that is no absolute
        // path reaches no socket the engine would mount (SEC-logins-shared-with-local-sources §6).
        let Some(source) = crate::host_path(mount) else {
            continue;
        };
        if !source.is_absolute() {
            continue;
        }
        let source = resolved(source);
        if let Some(socket) = sockets.iter().find(|s| s.starts_with(&source)) {
            return Err(CoreError::Workspace(format!(
                "{}: the mount {} → {} reaches the container engine's socket ({}), which no \
                 Workspace may reach",
                definition.file.display(),
                mount.source.as_deref().unwrap_or_default(),
                mount.target,
                socket.display()
            )));
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    //! Verifies: SEC-logins-shared-with-local-sources Q-1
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

    #[test]
    fn a_bind_of_the_socket_or_a_folder_that_holds_it_is_refused() {
        let root = std::env::temp_dir().join(format!("brood-socket-{}", std::process::id()));
        let run = root.join("run/podman");
        std::fs::create_dir_all(&run).unwrap();
        std::fs::write(run.join("podman.sock"), "").unwrap();
        let sockets = vec![std::fs::canonicalize(run.join("podman.sock")).unwrap()];
        let r = root.display();
        for source in [
            format!(r#""source={r}/run/podman/podman.sock,target=/var/run/docker.sock,type=bind""#),
            format!(r#""source={r}/run,target=/r,type=bind""#),
            format!(r#"{{ "type": "bind", "source": "{r}", "target": "/r" }}"#),
            format!(r#""source={r}/run/podman/../podman/podman.sock,target=/s,type=bind""#),
            format!(r#""source={r}/run,target=/v,type=volume""#),
        ] {
            let error = refuse_among(&definition(&source), &sockets)
                .unwrap_err()
                .to_string();
            assert!(
                error.contains("container engine's socket"),
                "{source}: {error}"
            );
        }
        for source in [
            format!(r#""source={r}/other,target=/o,type=bind""#),
            r#""source=cache,target=/c,type=volume""#.to_string(),
        ] {
            refuse_among(&definition(&source), &sockets)
                .unwrap_or_else(|e| panic!("{source}: {e}"));
        }
    }
}
