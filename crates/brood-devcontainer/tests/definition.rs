//! A Definition read from a folder, as `brood up` reads it.
//! Verifies: API-devcontainer-json-subset-with-features G-3 G-13

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use brood_devcontainer::{
    Definition, DefinitionError, Mount, MountKind, OnAutoForward, PortAttributes, PortProtocol,
    read,
};

/// A fresh source folder `<tmp>/<case>/alpha`, canonical, with `files` written into it.
fn folder(case: &str, files: &[(&str, &str)]) -> PathBuf {
    let root = std::env::temp_dir().join(format!("brood-dc-{case}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    let folder = root.join("alpha");
    for (path, text) in files {
        let path = folder.join(path);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, text).unwrap();
    }
    std::fs::create_dir_all(&folder).unwrap();
    std::fs::canonicalize(folder).unwrap()
}

fn env(name: &str) -> Option<String> {
    (name == "HOME").then(|| "/home/me".to_string())
}

fn read_ok(folder: &Path) -> Definition {
    read(folder, &env).unwrap_or_else(|e| panic!("{e}"))
}

#[test]
fn an_image_with_comments_and_trailing_commas_mounts_the_folder_at_workspaces() {
    let folder = folder(
        "minimal",
        &[(
            ".devcontainer/devcontainer.json",
            r#"{
                // The image of the template.
                "image": "mcr.microsoft.com/devcontainers/base:debian", /* no build */
                "customizations": { "vscode": { "extensions": ["rust-lang.rust-analyzer"] } },
            }"#,
        )],
    );
    let definition = read_ok(&folder);
    assert_eq!(
        definition.image,
        "mcr.microsoft.com/devcontainers/base:debian"
    );
    assert_eq!(definition.workspace_folder, "/workspaces/alpha");
    assert_eq!(
        definition.workspace_mount,
        Mount {
            kind: MountKind::Bind,
            source: Some(folder.display().to_string()),
            target: "/workspaces/alpha".into(),
            read_only: false,
            subpath: None,
        }
    );
    assert_eq!(
        definition.file,
        folder.join(".devcontainer/devcontainer.json")
    );
    assert_eq!(definition.remote_user, None);
    assert!(definition.mounts.is_empty());
}

#[test]
fn each_property_of_the_subset_is_resolved_as_the_definition_says() {
    let folder = folder(
        "full",
        &[(
            ".devcontainer.json",
            r#"{
                "name": "Alpha",
                "image": "debian:bookworm-slim",
                "workspaceFolder": "/work/alpha",
                "workspaceMount": "type=bind,source=/src/elsewhere,target=/work",
                "remoteUser": "dev",
                "containerUser": "root",
                "containerEnv": { "A": "1" },
                "remoteEnv": { "B": "2", "C": null },
                "mounts": [
                    "type=volume,source=cache,target=/cache",
                    { "type": "tmpfs", "target": "/tmp/scratch" }
                ]
            }"#,
        )],
    );
    let definition = read_ok(&folder);
    assert_eq!(definition.name.as_deref(), Some("Alpha"));
    assert_eq!(definition.workspace_folder, "/work/alpha");
    assert_eq!(
        definition.workspace_mount.source.as_deref(),
        Some("/src/elsewhere")
    );
    assert_eq!(definition.workspace_mount.target, "/work");
    assert_eq!(definition.remote_user.as_deref(), Some("dev"));
    assert_eq!(definition.container_user.as_deref(), Some("root"));
    assert_eq!(
        definition.container_env,
        BTreeMap::from([("A".into(), "1".into())])
    );
    assert_eq!(
        definition.remote_env,
        BTreeMap::from([("B".into(), Some("2".into())), ("C".into(), None)])
    );
    assert_eq!(definition.mounts.len(), 2);
    assert_eq!(definition.mounts[0].kind, MountKind::Volume);
    assert_eq!(definition.mounts[0].source.as_deref(), Some("cache"));
    assert_eq!(definition.mounts[1].kind, MountKind::Tmpfs);
    assert_eq!(definition.mounts[1].target, "/tmp/scratch");
}

#[test]
fn the_variables_are_substituted() {
    let folder = folder(
        "vars",
        &[(
            ".devcontainer/devcontainer.json",
            r#"{
                "image": "debian",
                "workspaceFolder": "/ws/${localWorkspaceFolderBasename}",
                "containerEnv": {
                    "SRC": "${localWorkspaceFolder}",
                    "WS": "${containerWorkspaceFolder}",
                    "CFG": "${localEnv:XDG_CONFIG_HOME:/home/me/.config}"
                },
                "mounts": [
                    "source=${localEnv:HOME}/.claude,target=/home/vscode/.claude,type=bind"
                ]
            }"#,
        )],
    );
    let definition = read_ok(&folder);
    assert_eq!(definition.workspace_folder, "/ws/alpha");
    assert_eq!(
        definition.container_env["SRC"],
        folder.display().to_string()
    );
    assert_eq!(definition.container_env["WS"], "/ws/alpha");
    assert_eq!(definition.container_env["CFG"], "/home/me/.config");
    assert_eq!(
        definition.mounts[0].source.as_deref(),
        Some("/home/me/.claude")
    );
}

#[test]
fn properties_outside_the_subset_are_refused_each_by_name() {
    let folder = folder(
        "unsupported",
        &[(
            ".devcontainer/devcontainer.json",
            r#"{ "image": "debian", "updateContentCommand": "x", "appPort": [] }"#,
        )],
    );
    let error = read(&folder, &env).unwrap_err();
    assert!(
        matches!(&error, DefinitionError::Unsupported(_, p) if p == &["appPort", "updateContentCommand"]),
        "{error:?}"
    );
    let message = error.to_string();
    assert!(
        message.contains("appPort, updateContentCommand"),
        "{message}"
    );
}

#[test]
fn a_folder_without_a_definition_names_both_paths() {
    let folder = folder("none", &[]);
    let message = read(&folder, &env).unwrap_err().to_string();
    assert!(
        message.contains(
            &folder
                .join(".devcontainer/devcontainer.json")
                .display()
                .to_string()
        ),
        "{message}"
    );
    assert!(
        message.contains(&folder.join(".devcontainer.json").display().to_string()),
        "{message}"
    );
}

#[test]
fn a_definition_without_an_image_or_with_a_bad_value_names_the_property() {
    let no_image = folder("noimage", &[(".devcontainer.json", r#"{ "name": "x" }"#)]);
    let message = read(&no_image, &env).unwrap_err().to_string();
    assert!(message.starts_with("image:"), "{message}");
    let bad = folder(
        "bad",
        &[(
            ".devcontainer.json",
            r#"{ "image": "d", "containerEnv": [] }"#,
        )],
    );
    let message = read(&bad, &env).unwrap_err().to_string();
    assert!(message.starts_with("containerEnv:"), "{message}");
    let broken = folder("broken", &[(".devcontainer.json", "{ \"image\": ")]);
    assert!(matches!(
        read(&broken, &env),
        Err(DefinitionError::Parse(..))
    ));
}

#[test]
fn a_workspace_folder_alone_keeps_the_default_mount() {
    let folder = folder(
        "folderonly",
        &[(
            ".devcontainer.json",
            "\u{feff}{ \"image\": \"d\", \"workspaceFolder\": \"/workspaces/alpha/sub\" }",
        )],
    );
    let definition = read_ok(&folder);
    assert_eq!(definition.workspace_folder, "/workspaces/alpha/sub");
    assert_eq!(definition.workspace_mount.target, "/workspaces/alpha");
}

#[test]
fn a_workspace_folder_that_names_itself_is_refused_as_such() {
    let folder = folder(
        "selfref",
        &[(
            ".devcontainer.json",
            r#"{ "image": "d", "workspaceFolder": "${containerWorkspaceFolder}/x" }"#,
        )],
    );
    let message = read(&folder, &env).unwrap_err().to_string();
    assert!(message.starts_with("workspaceFolder:"), "{message}");
    assert!(!message.contains("not interpreted"), "{message}");
}

#[test]
fn ports_attributes_are_read_by_port_and_range_and_refuse_an_unknown_key_by_name() {
    //! Verifies: API-forwards-held-by-daemon G-20
    let defined = folder(
        "ports",
        &[(
            ".devcontainer.json",
            r#"{
                "image": "d",
                "forwardPorts": [3000],
                "portsAttributes": {
                    "3000": { "label": "App", "protocol": "https", "requireLocalPort": true },
                    "9000-9100": { "onAutoForward": "ignore", "elevateIfNeeded": true },
                    "5353": { "protocol": "udp", "onAutoForward": "silent" }
                },
                "otherPortsAttributes": { "onAutoForward": "openBrowser" }
            }"#,
        )],
    );
    let ports = read_ok(&defined).ports_attributes;
    assert_eq!(
        ports.of(3000),
        PortAttributes {
            label: Some("App".into()),
            on_auto_forward: OnAutoForward::Notify,
            require_local_port: true,
            protocol: Some(PortProtocol::Https),
            elevate_if_needed: false,
        }
    );
    assert_eq!(ports.of(9050).on_auto_forward, OnAutoForward::Ignore);
    assert_eq!(ports.of(5353).protocol, Some(PortProtocol::Udp));
    assert_eq!(ports.of(8080).on_auto_forward, OnAutoForward::OpenBrowser);

    // The label records them as the Definition gives them, and reads them back.
    let mut label = serde_json::Map::new();
    ports.insert_into(&mut label);
    assert_eq!(
        brood_devcontainer::PortsAttributes::parse(&label).unwrap(),
        ports
    );

    for (case, json, named) in [
        (
            "key",
            r#"{ "3000": { "label": "x", "color": "red" } }"#,
            "color",
        ),
        ("host", r#"{ "db:5432": {} }"#, "db:5432"),
        ("auto", r#"{ "3000": { "onAutoForward": "loud" } }"#, "loud"),
        ("protocol", r#"{ "3000": { "protocol": "ftp" } }"#, "ftp"),
    ] {
        let bad = folder(
            &format!("ports-{case}"),
            &[(
                ".devcontainer.json",
                &format!(r#"{{ "image": "d", "portsAttributes": {json} }}"#),
            )],
        );
        let message = read(&bad, &env).unwrap_err().to_string();
        assert!(message.starts_with("portsAttributes:"), "{message}");
        assert!(message.contains(named), "{message}");
    }
}

#[test]
fn a_build_names_its_dockerfile_and_context_beside_the_definition() {
    //! Verifies: ARC-images-built-from-dockerfile G-23
    let beside = folder(
        "build",
        &[(
            ".devcontainer/devcontainer.json",
            r#"{ "build": { "dockerfile": "Dockerfile" }, "remoteUser": "vscode" }"#,
        )],
    );
    let definition = read_ok(&beside);
    assert_eq!(definition.image, "");
    let build = definition.build.expect("a build");
    assert_eq!(build.dockerfile, beside.join(".devcontainer/Dockerfile"));
    assert_eq!(build.context, beside.join(".devcontainer"));

    // The context may lie above the Definition, and a variable stands in either.
    let up = folder(
        "build-up",
        &[(
            ".devcontainer/devcontainer.json",
            r#"{ "build": { "dockerfile": "${localEnv:HOME}/../Dockerfile", "context": ".." } }"#,
        )],
    );
    let build = read_ok(&up).build.unwrap();
    assert_eq!(build.dockerfile, PathBuf::from("/home/Dockerfile"));
    assert_eq!(build.context, up);
}

#[test]
fn a_build_is_refused_beside_an_image_with_an_unknown_key_or_by_its_older_names() {
    //! Verifies: ARC-images-built-from-dockerfile G-13
    let refused = |case: &str, text: &str| {
        let folder = folder(case, &[(".devcontainer.json", text)]);
        read(&folder, &env).unwrap_err().to_string()
    };
    let both = refused(
        "build-both",
        r#"{ "image": "debian", "build": { "dockerfile": "Dockerfile" } }"#,
    );
    assert!(
        both.starts_with("build:") && both.contains("not both"),
        "{both}"
    );
    let cache = refused(
        "build-cache",
        r#"{ "build": { "dockerfile": "Dockerfile", "cacheFrom": "x" } }"#,
    );
    assert!(
        cache.starts_with("build:") && cache.contains("'cacheFrom'"),
        "{cache}"
    );
    let none = refused("build-none", r#"{ "build": { "context": "." } }"#);
    assert!(none.contains("names no dockerfile"), "{none}");
    let older = refused(
        "build-older",
        r#"{ "dockerFile": "Dockerfile", "context": ".." }"#,
    );
    assert!(
        older.starts_with("dockerFile:") && older.contains("build.dockerfile"),
        "{older}"
    );
}
