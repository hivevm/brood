//! A Definition of a clone in a volume, which no host folder holds.
//! Verifies: ARC-git-urls-cloned-by-helper G-4

use std::path::Path;

use brood_devcontainer::{DefinitionError, MountKind, Origin, resolve_from};

fn no_env(_: &str) -> Option<String> {
    None
}

fn origin() -> Origin<'static> {
    Origin::Volume {
        volume: "dc-projects",
        name: "hello",
    }
}

#[test]
fn a_volume_clone_mounts_only_its_subfolder_at_workspaces_name() {
    let text =
        r#"{ "image": "debian", "containerEnv": { "N": "${localWorkspaceFolderBasename}" } }"#;
    let d = resolve_from(
        origin(),
        Path::new("dc-projects/hello/.devcontainer.json"),
        text,
        &no_env,
    )
    .unwrap();
    assert_eq!(d.workspace_folder, "/workspaces/hello");
    assert_eq!(d.workspace_mount.kind, MountKind::Volume);
    assert_eq!(d.workspace_mount.source.as_deref(), Some("dc-projects"));
    assert_eq!(d.workspace_mount.subpath.as_deref(), Some("hello"));
    assert_eq!(d.workspace_mount.target, "/workspaces/hello");
    assert_eq!(d.container_env["N"], "hello");
}

#[test]
fn local_workspace_folder_is_refused_by_name_for_a_volume_clone() {
    let text = r#"{ "image": "debian", "mounts": [ "source=${localWorkspaceFolder}/x,target=/x,type=bind" ] }"#;
    let error = resolve_from(origin(), Path::new("f"), text, &no_env).unwrap_err();
    assert!(matches!(error, DefinitionError::NoLocalFolder), "{error}");
    assert!(
        error.to_string().contains("${localWorkspaceFolder}"),
        "{error}"
    );
}
