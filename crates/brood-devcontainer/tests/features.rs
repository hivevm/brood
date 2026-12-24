//! Features in a Definition: their references, their digests in the lockfile, and their own
//! metadata, read without an engine.
//! Verifies: API-definition-subset-grown-by-adrs G-3 G-11

use std::path::{Path, PathBuf};

use std::collections::BTreeMap;

use brood_devcontainer::{
    Feature, FeatureMetadata, FeatureRef, Version, install_order, lock_path, option_variable,
    option_variables, parse_metadata, read,
};

const GH: &str = "ghcr.io/devcontainers/features/github-cli:1";
const DIGEST: &str = "sha256:13b301a039ce9e0bb07d45ea0c106c946cfff01c3b9844bbec6b0c7bacba8de3";

/// A fresh source folder `<tmp>/<case>/alpha`, canonical, with `files` written into it.
fn folder(case: &str, files: &[(&str, &str)]) -> PathBuf {
    let root = std::env::temp_dir().join(format!("brood-feat-{case}-{}", std::process::id()));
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

fn no_env(_: &str) -> Option<String> {
    None
}

fn definition_with(features: &str) -> String {
    format!(r#"{{ "image": "debian", "features": {features} }}"#)
}

#[test]
fn a_registry_reference_is_split_into_repository_and_version() {
    let tagged = FeatureRef::parse(GH).unwrap();
    assert_eq!(
        tagged.repository,
        "ghcr.io/devcontainers/features/github-cli"
    );
    assert_eq!(tagged.version, Version::Tag("1".into()));
    assert_eq!(tagged.pullable(), GH);

    let plain = FeatureRef::parse("ghcr.io/devcontainers/features/github-cli").unwrap();
    assert_eq!(plain.version, Version::Tag("latest".into()));

    let pinned = FeatureRef::parse(&format!(
        "ghcr.io/devcontainers/features/github-cli@{DIGEST}"
    ))
    .unwrap();
    assert_eq!(pinned.version, Version::Digest(DIGEST.into()));

    let port = FeatureRef::parse("localhost:5000/team/feature:2.1").unwrap();
    assert_eq!(port.repository, "localhost:5000/team/feature");
    assert_eq!(port.version, Version::Tag("2.1".into()));
}

#[test]
fn a_local_feature_a_url_or_no_registry_is_refused_by_name() {
    for bad in [
        "./local-feature",
        "../shared/feature",
        "/abs/feature",
        "https://example.com/feature.tgz",
        "github-cli",
        "devcontainers/features/github-cli:1",
        "ghcr.io/Devcontainers/features/x:1",
        "ghcr.io/x/y@sha256:abc",
    ] {
        let error = FeatureRef::parse(bad).unwrap_err().to_string();
        assert!(error.contains(bad), "{bad}: {error}");
    }
    let local = FeatureRef::parse("./local-feature")
        .unwrap_err()
        .to_string();
    assert!(local.contains("local Feature"), "{local}");
}

#[test]
fn a_definition_with_one_feature_reads_it_and_refuses_a_local_one_by_name() {
    let one = folder(
        "one",
        &[(
            ".devcontainer/devcontainer.json",
            &definition_with(&format!(r#"{{ "{GH}": {{}} }}"#)),
        )],
    );
    let definition = read(&one, &no_env).unwrap();
    assert_eq!(definition.features.len(), 1);
    assert_eq!(definition.features[0].reference.written, GH);
    assert_eq!(definition.features[0].locked, None);

    let none = folder(
        "none",
        &[(".devcontainer/devcontainer.json", &definition_with("{}"))],
    );
    assert!(read(&none, &no_env).unwrap().features.is_empty());

    let local = folder(
        "local",
        &[(
            ".devcontainer/devcontainer.json",
            &definition_with(r#"{ "./local-feature": {} }"#),
        )],
    );
    let error = read(&local, &no_env).unwrap_err().to_string();
    assert!(error.contains("./local-feature"), "{error}");
}

#[test]
fn several_features_with_options_and_the_override_order_are_read() {
    let several = folder(
        "several",
        &[(
            ".devcontainer/devcontainer.json",
            &format!(
                r#"{{ "image": "debian",
                     "features": {{
                       "{GH}": {{ "version": "2.40.0", "installDirectlyFromGitHubRelease": false }},
                       "ghcr.io/devcontainers/features/node:1": "20"
                     }},
                     "overrideFeatureInstallOrder": [ "ghcr.io/devcontainers/features/node" ] }}"#
            ),
        )],
    );
    let definition = read(&several, &no_env).unwrap();
    assert_eq!(definition.features.len(), 2);
    let gh = definition
        .features
        .iter()
        .find(|f| f.reference.written == GH)
        .unwrap();
    assert_eq!(gh.options["version"], "2.40.0");
    assert_eq!(gh.options["installDirectlyFromGitHubRelease"], "false");
    let node = definition
        .features
        .iter()
        .find(|f| f.reference.written != GH)
        .unwrap();
    assert_eq!(node.options["version"], "20");
    assert_eq!(
        definition.override_order,
        ["ghcr.io/devcontainers/features/node"]
    );

    let bad = folder(
        "badoption",
        &[(
            ".devcontainer/devcontainer.json",
            &definition_with(&format!(r#"{{ "{GH}": {{ "version": 2 }} }}"#)),
        )],
    );
    let error = read(&bad, &no_env).unwrap_err().to_string();
    assert!(error.contains(GH) && error.contains("'version'"), "{error}");
}

fn meta(text: &str) -> FeatureMetadata {
    parse_metadata("ghcr.io/x/y:1", text).unwrap()
}

fn feature(reference: &str) -> Feature {
    Feature {
        reference: FeatureRef::parse(reference).unwrap(),
        options: BTreeMap::new(),
        locked: None,
    }
}

fn written(features: &[(Feature, FeatureMetadata)], order: &[usize]) -> Vec<String> {
    order
        .iter()
        .map(|&i| features[i].0.reference.written.clone())
        .collect()
}

#[test]
fn features_install_after_their_dependencies_and_their_installs_after() {
    let utils = "ghcr.io/devcontainers/features/common-utils:2";
    let rust = "ghcr.io/devcontainers/features/rust:1";
    let gh = GH;
    let features = vec![
        (
            feature(rust),
            meta(
                r#"{ "id": "rust", "installsAfter": ["ghcr.io/devcontainers/features/common-utils"] }"#,
            ),
        ),
        (feature(gh), meta(r#"{ "id": "github-cli" }"#)),
        (feature(utils), meta(r#"{ "id": "common-utils" }"#)),
    ];
    let order = install_order(&features, &[]).unwrap();
    // Round one by reference: common-utils, github-cli; round two: rust.
    assert_eq!(written(&features, &order), [utils, gh, rust]);

    // installsAfter of a Feature that is not present holds nothing back.
    let alone = vec![features[0].clone()];
    assert_eq!(install_order(&alone, &[]).unwrap(), [0]);

    // The override puts github-cli first within its round, never before a dependency.
    let first = vec!["ghcr.io/devcontainers/features/github-cli".to_string()];
    let order = install_order(&features, &first).unwrap();
    assert_eq!(written(&features, &order), [gh, utils, rust]);

    // As the specification's roundPriority: a Feature the override names waits for no other of
    // its round, and one that installs after it comes before the Features the override omits.
    let a = "ghcr.io/x/a:1";
    let b = "ghcr.io/x/b:1";
    let c = "ghcr.io/x/c:1";
    let three = vec![
        (feature(a), meta(r#"{ "id": "a" }"#)),
        (feature(b), meta(r#"{ "id": "b" }"#)),
        (
            feature(c),
            meta(r#"{ "id": "c", "installsAfter": ["ghcr.io/x/a"] }"#),
        ),
    ];
    let first = vec!["ghcr.io/x/a".to_string(), "ghcr.io/x/c".to_string()];
    let order = install_order(&three, &first).unwrap();
    assert_eq!(written(&three, &order), [a, c, b]);
}

#[test]
fn a_dependency_installs_first_and_a_cycle_is_refused_naming_its_features() {
    let a = "ghcr.io/x/a:1";
    let b = "ghcr.io/x/b:1";
    let depends = |on: &str| {
        meta(&format!(
            r#"{{ "id": "x", "dependsOn": {{ "{on}": {{}} }} }}"#
        ))
    };
    let chain = vec![
        (feature(a), depends(b)),
        (feature(b), meta(r#"{ "id": "b" }"#)),
    ];
    assert_eq!(
        written(&chain, &install_order(&chain, &[]).unwrap()),
        [b, a]
    );

    let cycle = vec![(feature(a), depends(b)), (feature(b), depends(a))];
    let error = install_order(&cycle, &[]).unwrap_err().to_string();
    assert!(
        error.contains(a) && error.contains(b) && error.contains("cycle"),
        "{error}"
    );
}

#[test]
fn a_features_dependencies_mounts_and_unapplied_properties_are_read() {
    let metadata = meta(
        r#"{ "id": "rust",
             "dependsOn": { "ghcr.io/x/base:1": { "flag": true } },
             "mounts": [ "type=volume,source=cargo-cache,target=/usr/local/cargo/registry" ],
             "capAdd": ["SYS_PTRACE"],
             "securityOpt": ["seccomp=unconfined"] }"#,
    );
    assert_eq!(metadata.depends_on.len(), 1);
    assert_eq!(metadata.depends_on[0].options["flag"], "true");
    assert_eq!(metadata.mounts[0].target, "/usr/local/cargo/registry");
    assert_eq!(
        metadata.not_applied,
        ["capAdd SYS_PTRACE", "securityOpt seccomp=unconfined"]
    );
    let error = parse_metadata(
        GH,
        r#"{ "id": "x", "mounts": [ "source=dind-${devcontainerId},target=/var/lib/docker,type=volume" ] }"#,
    )
    .unwrap_err()
    .to_string();
    assert!(error.contains("variable"), "{error}");
    // A Feature binds no host path, the engine's socket least of all.
    let error = parse_metadata(
        GH,
        r#"{ "id": "x", "mounts": [ { "type": "bind", "source": "/var/run/docker.sock", "target": "/var/run/docker-host.sock" } ] }"#,
    )
    .unwrap_err()
    .to_string();
    assert!(
        error.contains("/var/run/docker.sock") && error.contains(GH),
        "{error}"
    );
    // Nor by a volume whose source is an absolute path, which mounts the host's folder as a bind
    // does (SEC-home-reached-by-named-folders §1), in either form.
    for mounts in [
        r#"[ "type=volume,source=/home,target=/h" ]"#,
        r#"[ { "type": "volume", "source": "/home", "target": "/h" } ]"#,
    ] {
        let text = format!(r#"{{ "id": "x", "mounts": {mounts} }}"#);
        let error = parse_metadata(GH, &text).unwrap_err().to_string();
        assert!(error.contains("/home") && error.contains(GH), "{error}");
    }
}

#[test]
fn chosen_options_replace_the_defaults_by_their_variable() {
    let metadata = meta(
        r#"{ "id": "x", "options": { "version": { "default": "latest" }, "profile": { "default": "minimal" } } }"#,
    );
    let chosen = BTreeMap::from([("version".to_string(), "1.80".to_string())]);
    let variables = option_variables("ghcr.io/x/y:1", &metadata, &chosen).unwrap();
    assert_eq!(variables["VERSION"], "1.80");
    assert_eq!(variables["PROFILE"], "minimal");
}

#[test]
fn the_lockfile_beside_the_definition_pins_the_digest() {
    let lock = format!(
        r#"{{ "features": {{ "{GH}": {{
            "version": "1.0.13",
            "resolved": "ghcr.io/devcontainers/features/github-cli@{DIGEST}",
            "integrity": "{DIGEST}"
        }} }} }}"#
    );
    let pinned = folder(
        "lock",
        &[
            (
                ".devcontainer/devcontainer.json",
                &definition_with(&format!(r#"{{ "{GH}": {{}} }}"#)),
            ),
            (".devcontainer/devcontainer-lock.json", &lock),
        ],
    );
    let definition = read(&pinned, &no_env).unwrap();
    assert_eq!(definition.features[0].locked.as_deref(), Some(DIGEST));

    // A key in other case is the same Feature; a lockfile of other Features pins nothing.
    let upper = folder(
        "lockcase",
        &[
            (
                ".devcontainer.json",
                &definition_with(&format!(r#"{{ "{GH}": {{}} }}"#)),
            ),
            (
                ".devcontainer-lock.json",
                &lock.replacen(GH, &GH.to_uppercase(), 1),
            ),
        ],
    );
    assert_eq!(
        read(&upper, &no_env).unwrap().features[0].locked.as_deref(),
        Some(DIGEST)
    );
    let other = folder(
        "lockother",
        &[
            (
                ".devcontainer/devcontainer.json",
                &definition_with(&format!(r#"{{ "{GH}": {{}} }}"#)),
            ),
            (
                ".devcontainer/devcontainer-lock.json",
                &lock.replace("github-cli:1", "node:1"),
            ),
        ],
    );
    assert_eq!(read(&other, &no_env).unwrap().features[0].locked, None);

    let broken = folder(
        "lockbroken",
        &[
            (
                ".devcontainer/devcontainer.json",
                &definition_with(&format!(r#"{{ "{GH}": {{}} }}"#)),
            ),
            (
                ".devcontainer/devcontainer-lock.json",
                &format!(r#"{{ "features": {{ "{GH}": {{ "resolved": "ghcr.io/x:1" }} }} }}"#),
            ),
        ],
    );
    let error = read(&broken, &no_env).unwrap_err().to_string();
    assert!(error.contains("sha256"), "{error}");

    let elsewhere = folder(
        "lockelsewhere",
        &[
            (
                ".devcontainer/devcontainer.json",
                &definition_with(&format!(r#"{{ "{GH}": {{}} }}"#)),
            ),
            (
                ".devcontainer/devcontainer-lock.json",
                &lock.replace("features/github-cli@", "features/node@"),
            ),
        ],
    );
    let error = read(&elsewhere, &no_env).unwrap_err().to_string();
    assert!(error.contains("not the Feature's repository"), "{error}");
}

#[test]
fn the_lockfile_lies_beside_the_definition_hidden_beside_a_hidden_one() {
    assert_eq!(
        lock_path(Path::new("/s/.devcontainer/devcontainer.json")),
        Path::new("/s/.devcontainer/devcontainer-lock.json")
    );
    assert_eq!(
        lock_path(Path::new("/s/.devcontainer.json")),
        Path::new("/s/.devcontainer-lock.json")
    );
}

#[test]
fn a_features_metadata_gives_option_defaults_and_its_environment() {
    let metadata = parse_metadata(
        GH,
        r#"{
            "id": "github-cli",
            "version": "1.1.3",
            "name": "GitHub CLI",
            "options": {
                "version": { "type": "string", "default": "latest" },
                "installDirectlyFromGitHubRelease": { "type": "boolean", "default": true },
                "extensions": { "type": "string", "default": "" }
            },
            "containerEnv": { "GH_PAGER": "cat" },
            "customizations": { "vscode": {} },
            "installsAfter": [ "ghcr.io/devcontainers/features/common-utils" ]
        }"#,
    )
    .unwrap();
    assert_eq!(metadata.id, "github-cli");
    assert_eq!(metadata.options["VERSION"], "latest");
    assert_eq!(metadata.options["INSTALLDIRECTLYFROMGITHUBRELEASE"], "true");
    assert_eq!(metadata.options["EXTENSIONS"], "");
    assert_eq!(metadata.container_env["GH_PAGER"], "cat");
}

#[test]
fn a_feature_property_brood_does_not_interpret_is_refused_by_feature_and_name() {
    for property in [
        r#""privileged": true"#,
        r#""entrypoint": "/x""#,
        r#""init": true"#,
        r#""postCreateCommand": "x""#,
    ] {
        let text = format!(r#"{{ "id": "x", {property} }}"#);
        let error = parse_metadata(GH, &text).unwrap_err().to_string();
        let name = property.split('"').nth(1).unwrap();
        assert!(error.contains(GH) && error.contains(name), "{error}");
    }
}

#[test]
fn an_option_without_a_usable_variable_name_is_refused() {
    for id in ["", "1", "_remote_user", "_CONTAINER_USER_HOME"] {
        let text = format!(r#"{{ "id": "x", "options": {{ "{id}": {{ "default": "" }} }} }}"#);
        let error = parse_metadata(GH, &text).unwrap_err().to_string();
        assert!(error.contains(id), "{id}: {error}");
    }
}

#[test]
fn an_option_reaches_install_sh_by_the_specifications_variable_name() {
    assert_eq!(option_variable("version"), "VERSION");
    assert_eq!(option_variable("install-tools"), "INSTALL_TOOLS");
    assert_eq!(option_variable("3rdParty"), "_RDPARTY");
    assert_eq!(option_variable("_x.y"), "_X_Y");
}

#[test]
fn shutdown_action_and_the_storage_of_host_requirements_are_named_as_not_acted_on() {
    //! Verifies: API-host-requirements-checked-not-enforced G-23
    let folder = folder(
        "not-acted-on",
        &[(
            ".devcontainer/devcontainer.json",
            r#"{ "image": "debian", "hostRequirements": { "cpus": 2, "storage": "32gb" },
                 "shutdownAction": "stopContainer" }"#,
        )],
    );
    let definition = read(&folder, &no_env).unwrap();
    // The CPUs are checked when the Workspace starts; the storage is named as not acted on.
    assert_eq!(definition.host_requirements.cpus, Some(2));
    assert_eq!(
        definition.not_acted_on,
        ["shutdownAction", "hostRequirements.storage"]
    );

    let plain = folder_plain("acted-on");
    assert!(read(&plain, &no_env).unwrap().not_acted_on.is_empty());
}

#[test]
fn a_property_the_subset_does_not_add_is_still_refused_by_name() {
    let folder = folder(
        "post-attach",
        &[(
            ".devcontainer/devcontainer.json",
            r#"{ "image": "debian", "shutdownAction": "none", "postAttachCommand": "x" }"#,
        )],
    );
    let message = read(&folder, &no_env).unwrap_err().to_string();
    assert!(message.contains("postAttachCommand"), "{message}");
    assert!(!message.contains("shutdownAction"), "{message}");
}

#[test]
fn brood_s_own_definition_is_read_with_its_features_commands_and_logins() {
    let repository = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let home = |name: &str| (name == "HOME").then(|| "/home/someone".to_string());
    let definition = read(&repository, &home).unwrap();
    let features: Vec<&str> = definition
        .features
        .iter()
        .map(|f| f.reference.repository.as_str())
        .collect();
    assert_eq!(
        features,
        [
            "ghcr.io/devcontainers/features/github-cli",
            "ghcr.io/devcontainers/features/rust",
            "ghcr.io/hivevm/features/nuc",
        ]
    );
    // The lockfile beside it pins each Feature's digest.
    assert!(definition.features.iter().all(|f| f.locked.is_some()));
    assert!(definition.lifecycle.initialize.is_some());
    assert!(definition.lifecycle.post_start.is_some());
    assert_eq!(
        definition.not_acted_on,
        ["shutdownAction", "hostRequirements.storage"]
    );
    assert_eq!(definition.host_requirements.memory, Some(8 << 30));
    assert!(
        definition
            .mounts
            .iter()
            .any(|m| m.source.as_deref() == Some("/home/someone/.claude"))
    );
}

fn folder_plain(case: &str) -> PathBuf {
    folder(
        case,
        &[(
            ".devcontainer/devcontainer.json",
            r#"{ "image": "debian" }"#,
        )],
    )
}
