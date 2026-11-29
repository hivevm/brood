//! The placement of the Brood Server into a container and the start of its Exec Tunnel
//! (SEC-brood-places-its-server, OPS-server-binaries-beside-brood).

use std::path::{Path, PathBuf};

use crate::{Backend, CoreError, Tunnel};

/// The variable that tells the Brood Server which variables to remove from its environment;
/// `brood_server::UNSET_VARIABLE` reads it.
const UNSET_VARIABLE: &str = "BROOD_UNSET";

/// The version of this `brood`, which names the directory its Brood Server lies in.
pub const BROOD_VERSION: &str = env!("CARGO_PKG_VERSION");

/// Places the Brood Server of this version into `container` and starts it, as the container's
/// remote user and with its remote environment where its metadata names them. Returns the Exec
/// Tunnel to it.
pub async fn open_tunnel<B: Backend>(
    backend: &B,
    container: &str,
    server_dir: &Path,
) -> Result<Tunnel, CoreError> {
    let info = backend.inspect(container).await?;
    let target = target_for(&info.architecture)?;
    let binary = server_binary(server_dir, target);
    let bytes = std::fs::read(&binary).map_err(|e| match e.kind() {
        std::io::ErrorKind::NotFound => CoreError::NoServerBinary(binary.clone()),
        _ => CoreError::Io(e),
    })?;
    backend
        .upload(&info.id, archive(BROOD_VERSION, &bytes)?)
        .await?;
    let mut env = Vec::new();
    let mut unset = Vec::new();
    for (name, value) in info.remote_env {
        match value {
            Some(value) => env.push(format!("{name}={value}")),
            None => unset.push(name),
        }
    }
    // Not every engine reads a bare name in an exec's environment as an unset, so the server
    // removes these itself.
    if !unset.is_empty() {
        env.push(format!("{UNSET_VARIABLE}={}", unset.join(",")));
    }
    backend
        .exec(
            &info.id,
            vec![placed_path(BROOD_VERSION)],
            info.remote_user,
            env,
        )
        .await
}

/// The Rust target of the Brood Server for an architecture as the engine names it.
pub fn target_for(architecture: &str) -> Result<&'static str, CoreError> {
    match architecture {
        "amd64" | "x86_64" => Ok("x86_64-unknown-linux-musl"),
        "arm64" | "aarch64" => Ok("aarch64-unknown-linux-musl"),
        other => Err(CoreError::UnknownArchitecture(other.to_string())),
    }
}

/// The server directory: `BROOD_SERVER_DIR` where it is set, otherwise `brood-server` beside the
/// running binary (OPS-server-binaries-beside-brood §1, §2).
pub fn server_dir() -> Result<PathBuf, CoreError> {
    if let Some(dir) = std::env::var_os("BROOD_SERVER_DIR") {
        return Ok(PathBuf::from(dir));
    }
    let exe = std::env::current_exe().map_err(CoreError::Io)?;
    Ok(exe.parent().unwrap_or(Path::new(".")).join("brood-server"))
}

/// The binary for `target` in a server directory.
pub(crate) fn server_binary(server_dir: &Path, target: &str) -> PathBuf {
    server_dir.join(target).join("brood-server")
}

/// Where the Brood Server of `version` lies in a container (SEC-brood-places-its-server §2).
fn placed_path(version: &str) -> String {
    format!("/opt/brood/{version}/brood-server")
}

/// A tar archive that holds the binary at its placed path, relative to the root, executable.
fn archive(version: &str, binary: &[u8]) -> Result<Vec<u8>, CoreError> {
    let mut header = tar::Header::new_gnu();
    header.set_size(binary.len() as u64);
    header.set_mode(0o755);
    header.set_cksum();
    let mut builder = tar::Builder::new(Vec::new());
    let path = placed_path(version);
    builder
        .append_data(&mut header, path.trim_start_matches('/'), binary)
        .map_err(CoreError::Io)?;
    builder.into_inner().map_err(CoreError::Io)
}

#[cfg(test)]
mod tests {
    //! Verifies: SEC-brood-places-its-server OPS-server-binaries-beside-brood ARC-backends-start-containers
    //! Verifies: API-devcontainer-json-subset-with-features
    use super::*;
    use crate::ContainerInfo;
    use crate::fake::FakeBackend;

    fn backend(architecture: &str, remote_user: Option<&str>) -> FakeBackend {
        FakeBackend {
            info: ContainerInfo {
                id: "c0ffee".into(),
                architecture: architecture.into(),
                remote_user: remote_user.map(String::from),
                remote_env: Vec::new(),
                working_dir: String::new(),
                forward_ports: Vec::new(),
            },
            ..Default::default()
        }
    }

    /// A server directory with a fake binary for x86_64.
    fn server_dir_with_binary(name: &str) -> PathBuf {
        let dir =
            std::env::temp_dir().join(format!("brood-core-test-{name}-{}", std::process::id()));
        let binary = server_binary(&dir, "x86_64-unknown-linux-musl");
        std::fs::create_dir_all(binary.parent().unwrap()).unwrap();
        std::fs::write(&binary, b"\x7fELF fake").unwrap();
        dir
    }

    #[tokio::test]
    async fn places_the_binary_of_this_version_and_starts_it_as_the_remote_user() {
        let backend = backend("amd64", Some("vscode"));
        let dir = server_dir_with_binary("place");
        open_tunnel(&backend, "my-container", &dir)
            .await
            .expect("tunnel");

        let uploads = backend.uploads.lock().unwrap();
        let mut entries = tar::Archive::new(&uploads[0][..]);
        let entry = entries.entries().unwrap().next().unwrap().unwrap();
        let expected = format!("opt/brood/{BROOD_VERSION}/brood-server");
        assert_eq!(entry.path().unwrap().to_str().unwrap(), expected);
        assert_eq!(entry.header().mode().unwrap(), 0o755);

        let execs = backend.execs.lock().unwrap();
        assert_eq!(execs[0].0, vec![format!("/{expected}")]);
        assert_eq!(execs[0].1.as_deref(), Some("vscode"));
    }

    #[tokio::test]
    async fn the_server_starts_with_the_remote_environment_of_the_label() {
        let mut backend = backend("amd64", None);
        backend.info.remote_env = vec![
            ("A".into(), Some("1".into())),
            ("B".into(), None),
            ("C".into(), None),
        ];
        let dir = server_dir_with_binary("env");
        open_tunnel(&backend, "c", &dir).await.expect("tunnel");
        assert_eq!(
            backend.execs.lock().unwrap()[0].2,
            ["A=1", "BROOD_UNSET=B,C"]
        );
    }

    #[tokio::test]
    async fn a_missing_binary_names_the_path_tried() {
        let backend = backend("arm64", None);
        let dir = server_dir_with_binary("missing");
        let error = match open_tunnel(&backend, "c", &dir).await {
            Ok(_) => panic!("placed a binary that does not exist"),
            Err(e) => e,
        };
        let tried = server_binary(&dir, "aarch64-unknown-linux-musl");
        assert!(
            error.to_string().contains(&tried.display().to_string()),
            "{error}"
        );
    }

    #[test]
    fn an_unknown_architecture_is_named() {
        let error = target_for("riscv64").unwrap_err();
        assert!(error.to_string().contains("riscv64"));
    }

    #[test]
    fn server_dir_lies_beside_brood_or_where_the_variable_says() {
        // One test owns the variable, so no other test races it.
        unsafe { std::env::remove_var("BROOD_SERVER_DIR") };
        let beside = std::env::current_exe()
            .unwrap()
            .parent()
            .unwrap()
            .join("brood-server");
        assert_eq!(server_dir().unwrap(), beside);
        unsafe { std::env::set_var("BROOD_SERVER_DIR", "/srv/brood") };
        assert_eq!(server_dir().unwrap(), PathBuf::from("/srv/brood"));
        unsafe { std::env::remove_var("BROOD_SERVER_DIR") };
        assert_eq!(
            server_binary(Path::new("/srv/brood"), "x86_64-unknown-linux-musl"),
            PathBuf::from("/srv/brood/x86_64-unknown-linux-musl/brood-server")
        );
    }
}
