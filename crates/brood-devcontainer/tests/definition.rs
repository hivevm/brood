//! A Definition read from a folder, as `brood up` reads it.
//! Verifies: API-subset-grown-by-accepted-adrs G-3 G-11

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
            tmpfs: Default::default(),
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
            r#"{ "image": "debian", "updateContentCommand": "x", "postAttachCommand": "y" }"#,
        )],
    );
    let error = read(&folder, &env).unwrap_err();
    assert!(
        matches!(&error, DefinitionError::Unsupported(_, p) if p == &["postAttachCommand", "updateContentCommand"]),
        "{error:?}"
    );
    let message = error.to_string();
    assert!(
        message.contains("postAttachCommand, updateContentCommand"),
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
    //! Verifies: API-daemon-holds-ports-both-ways G-18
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
    //! Verifies: ARC-images-built-from-dockerfile G-21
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
    //! Verifies: ARC-images-built-from-dockerfile G-11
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

#[test]
fn run_args_of_the_list_are_read_in_both_forms_with_variables() {
    //! Verifies: API-run-args-and-host-requirements G-21
    let folder = folder(
        "run-args",
        &[(
            ".devcontainer.json",
            r#"{ "image": "debian", "runArgs": [
                "--add-host=host.docker.internal:host-gateway",
                "--add-host", "db:[::1]",
                "--network=host",
                "--pids-limit", "8192",
                "--hostname=box-${localEnv:HOME}",
                "--tmpfs", "/tmp:mode=1777,size=64m"
            ] }"#,
        )],
    );
    let definition = read_ok(&folder);
    let args = &definition.run_args;
    assert_eq!(
        args.add_hosts,
        ["host.docker.internal:host-gateway", "db:::1"]
    );
    assert!(args.host_network);
    assert_eq!(args.pids_limit, Some(8192));
    assert_eq!(args.hostname.as_deref(), Some("box-/home/me"));
    // As `docker run --tmpfs` takes it, which adds noexec, nosuid, and nodev.
    assert_eq!(args.tmpfs["/tmp"], "mode=1777,size=64m");
    assert!(definition.mounts.is_empty());
}

#[test]
fn each_security_opt_is_read_in_both_forms_and_named_as_not_acted_on() {
    //! Verifies: API-security-opt-read-not-applied G-11
    let with = |case: &str, args: &str| {
        let text = format!(r#"{{ "image": "debian", "runArgs": {args} }}"#);
        let folder = folder(case, &[(".devcontainer.json", text.as_str())]);
        read(&folder, &env)
    };
    let definition = with(
        "so-forms",
        r#"["--security-opt", "label=disable", "--hostname=box",
            "--security-opt=seccomp=unconfined", "--security-opt", "no-new-privileges"]"#,
    )
    .unwrap();
    assert_eq!(
        definition.not_acted_on,
        [
            "the run argument --security-opt label=disable",
            "the run argument --security-opt seccomp=unconfined",
            "the run argument --security-opt no-new-privileges",
        ]
    );
    // The arguments around them are read as without them.
    assert_eq!(
        definition.run_args,
        with("so-without", r#"["--hostname=box"]"#)
            .unwrap()
            .run_args
    );
    for (case, args) in [
        ("so-last", r#"["--security-opt"]"#),
        ("so-empty", r#"["--security-opt="]"#),
        ("so-blank", r#"["--security-opt", ""]"#),
    ] {
        let message = with(case, args).unwrap_err().to_string();
        assert!(
            message.contains("--security-opt names no value"),
            "{case}: {message}"
        );
    }
    // Another flag beside it stays refused.
    let message = with(
        "so-other",
        r#"["--security-opt=label=disable", "--cap-add=SYS_PTRACE"]"#,
    )
    .unwrap_err()
    .to_string();
    assert!(message.contains("'--cap-add=SYS_PTRACE'"), "{message}");
}

#[test]
fn a_run_arg_outside_the_list_or_a_bad_value_is_refused_by_name() {
    //! Verifies: API-run-args-and-host-requirements G-11
    let refused = |case: &str, args: &str| {
        let text = format!(r#"{{ "image": "debian", "runArgs": {args} }}"#);
        let folder = folder(case, &[(".devcontainer.json", text.as_str())]);
        read(&folder, &env).unwrap_err().to_string()
    };
    for (case, args, named) in [
        ("ra-privileged", r#"["--privileged"]"#, "'--privileged'"),
        ("ra-bridge", r#"["--network=bridge"]"#, "--network bridge"),
        ("ra-uid", r#"["--tmpfs", "/tmp:uid=1000"]"#, "'uid=1000'"),
        ("ra-short", r#"["-h", "box"]"#, "'-h'"),
        (
            "ra-host",
            r#"["--add-host=db:nowhere"]"#,
            "--add-host db:nowhere",
        ),
        ("ra-pids", r#"["--pids-limit=0"]"#, "--pids-limit 0"),
        ("ra-last", r#"["--hostname"]"#, "--hostname names no value"),
        ("ra-path", r#"["--tmpfs=tmp"]"#, "names no absolute path"),
        (
            "ra-twice",
            r#"["--tmpfs=/t", "--tmpfs=/t:mode=700"]"#,
            "mounted at already",
        ),
    ] {
        let message = refused(case, args);
        assert!(message.starts_with("runArgs:"), "{case}: {message}");
        assert!(message.contains(named), "{case}: {message}");
    }
}

#[test]
fn the_flags_of_a_tmpfs_are_read_as_written_and_a_contradiction_is_refused() {
    //! Verifies: API-tmpfs-flags-passed-on G-11 G-21
    let read_tmpfs = |case: &str, options: &str| {
        let text = format!(r#"{{ "image": "debian", "runArgs": ["--tmpfs", "/tmp:{options}"] }}"#);
        let folder = folder(case, &[(".devcontainer.json", text.as_str())]);
        read(&folder, &env).map(|found| found.run_args.tmpfs["/tmp"].clone())
    };
    for (case, options) in [
        ("tf-podman", "rw,exec,nosuid,nodev,mode=1777"),
        ("tf-opposites", "ro,noexec,suid,dev,size=64m"),
        ("tf-one", "exec"),
    ] {
        assert_eq!(read_tmpfs(case, options).unwrap(), options, "{case}");
    }
    for (case, options, named) in [
        ("tf-rw", "rw,ro", "'rw' and 'ro'"),
        ("tf-exec", "exec,mode=1777,noexec", "'exec' and 'noexec'"),
        ("tf-suid", "nosuid,suid", "'nosuid' and 'suid'"),
        ("tf-dev", "dev,nodev", "'dev' and 'nodev'"),
        ("tf-twice", "exec,exec", "'exec' twice"),
        ("tf-unknown", "exec,noatime", "'noatime'"),
        ("tf-value", "exec=1", "'exec=1'"),
        (
            "tf-list",
            "sync",
            "mode, size, rw, ro, exec, noexec, suid, nosuid, dev, nodev",
        ),
    ] {
        let message = read_tmpfs(case, options).unwrap_err().to_string();
        assert!(message.starts_with("runArgs:"), "{case}: {message}");
        assert!(message.contains(named), "{case}: {message}");
    }
}

#[test]
fn the_limits_of_memory_and_cpus_are_read_and_a_bad_one_is_refused() {
    //! Verifies: API-run-args-and-host-requirements G-23 G-21
    let read_args = |case: &str, args: &str| {
        let text = format!(r#"{{ "image": "debian", "runArgs": {args} }}"#);
        let folder = folder(case, &[(".devcontainer.json", text.as_str())]);
        read(&folder, &env).map(|d| d.run_args)
    };
    let args = read_args(
        "limits",
        r#"["--memory=4g", "--memory-swap", "6GB", "--cpus=1.5"]"#,
    )
    .unwrap();
    assert_eq!(args.memory, Some(4 << 30));
    assert_eq!(args.memory_swap, Some(6 << 30));
    assert_eq!(args.nano_cpus, Some(1_500_000_000));
    let args = read_args(
        "limits-bytes",
        r#"["--memory=536870912", "--memory-swap=-1"]"#,
    )
    .unwrap();
    assert_eq!(args.memory, Some(512 << 20));
    assert_eq!(args.memory_swap, Some(-1));
    // No limit of swap needs no limit of memory, as `docker run` takes it.
    let args = read_args("limits-swap-only", r#"["--memory-swap=-1"]"#).unwrap();
    assert_eq!((args.memory, args.memory_swap), (None, Some(-1)));
    for (case, args, named) in [
        ("lim-mem", r#"["--memory=lots"]"#, "--memory lots"),
        ("lim-zero", r#"["--memory=0"]"#, "--memory 0"),
        ("lim-cpus", r#"["--cpus=0"]"#, "--cpus 0"),
        ("lim-cpus-nan", r#"["--cpus=two"]"#, "--cpus two"),
        (
            "lim-swap-alone",
            r#"["--memory-swap=1g"]"#,
            "needs --memory",
        ),
        (
            "lim-swap-less",
            r#"["--memory=2g", "--memory-swap=1g"]"#,
            "less than --memory",
        ),
    ] {
        let message = read_args(case, args).unwrap_err().to_string();
        assert!(message.starts_with("runArgs:"), "{case}: {message}");
        assert!(message.contains(named), "{case}: {message}");
    }
}

#[test]
fn a_tmpfs_mount_takes_its_mode_and_size_and_another_mount_refuses_them() {
    //! Verifies: API-run-args-and-host-requirements G-21
    let tmpfs = folder(
        "tmpfs-mode",
        &[(
            ".devcontainer.json",
            r#"{ "image": "debian",
                 "mounts": [ "type=tmpfs,target=/tmp,tmpfs-mode=1777,tmpfs-size=1g" ] }"#,
        )],
    );
    let mount = &read_ok(&tmpfs).mounts[0];
    assert_eq!(mount.tmpfs.mode, Some(0o1777));
    assert_eq!(mount.tmpfs.size, Some(1 << 30));

    let bind = folder(
        "tmpfs-bind",
        &[(
            ".devcontainer.json",
            r#"{ "image": "debian", "mounts": [ "type=bind,source=/a,target=/b,tmpfs-mode=1777" ] }"#,
        )],
    );
    let message = read(&bind, &env).unwrap_err().to_string();
    assert!(
        message.contains("belong to a mount of type tmpfs"),
        "{message}"
    );
    let bad = folder(
        "tmpfs-bad",
        &[(
            ".devcontainer.json",
            r#"{ "image": "debian", "mounts": [ "type=tmpfs,target=/tmp,tmpfs-mode=999" ] }"#,
        )],
    );
    let message = read(&bad, &env).unwrap_err().to_string();
    assert!(message.contains("no mode in octal"), "{message}");
}

#[test]
fn a_build_reads_its_arguments_and_target_with_variables() {
    //! Verifies: ARC-images-built-from-dockerfile G-21
    let with = folder(
        "build-args",
        &[(
            ".devcontainer.json",
            r#"{ "build": { "dockerfile": "Dockerfile", "target": "dev",
                            "args": { "HOME_IS": "${localEnv:HOME}", "PLAIN": "1" } } }"#,
        )],
    );
    let build = read_ok(&with).build.unwrap();
    assert_eq!(build.target.as_deref(), Some("dev"));
    assert_eq!(
        build.args,
        BTreeMap::from([
            ("HOME_IS".to_string(), "/home/me".to_string()),
            ("PLAIN".to_string(), "1".to_string()),
        ])
    );
    let bad = folder(
        "build-bad-arg",
        &[(
            ".devcontainer.json",
            r#"{ "build": { "dockerfile": "Dockerfile", "args": { "N": 1 } } }"#,
        )],
    );
    let message = read(&bad, &env).unwrap_err().to_string();
    assert!(
        message.contains("the argument 'N' is no string"),
        "{message}"
    );
}
