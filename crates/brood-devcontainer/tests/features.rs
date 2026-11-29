//! Features in a Definition: their references, their digests in the lockfile, and their own
//! metadata, read without an engine.
//! Verifies: API-devcontainer-json-subset-with-features G-3 G-13

use std::path::{Path, PathBuf};

use brood_devcontainer::{
    DefinitionError, FeatureRef, Version, lock_path, option_variable, parse_metadata, read,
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
fn a_second_feature_or_options_are_refused_until_they_join_the_subset() {
    let two = folder(
        "two",
        &[(
            ".devcontainer/devcontainer.json",
            &definition_with(&format!(
                r#"{{ "{GH}": {{}}, "ghcr.io/devcontainers/features/node:1": {{}} }}"#
            )),
        )],
    );
    let error = read(&two, &no_env).unwrap_err();
    assert!(
        matches!(&error, DefinitionError::Invalid { property, .. } if property == "features"),
        "{error:?}"
    );
    assert!(error.to_string().contains("one Feature"), "{error}");

    for options in [r#"{ "version": "2.40.0" }"#, r#""latest""#] {
        let with = folder(
            "options",
            &[(
                ".devcontainer/devcontainer.json",
                &definition_with(&format!(r#"{{ "{GH}": {options} }}"#)),
            )],
        );
        let error = read(&with, &no_env).unwrap_err().to_string();
        assert!(error.contains(GH) && error.contains("options"), "{error}");
    }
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
        r#""mounts": []"#,
        r#""dependsOn": {}"#,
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
    for id in ["", "_remote_user", "_CONTAINER_USER_HOME"] {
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
