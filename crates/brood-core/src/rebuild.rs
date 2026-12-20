//! Replacing a Workspace's container with a new one of its source and its Definition as they are now
//! (API-workspace-rebuilt-from-its-definition).

use crate::display::DISPLAY_LABEL;
use crate::profiles::{LOGINS_LABEL, Logins};
use crate::workspace::{Progress, Rebuild, Request, Up, find, start};
use crate::{Backend, CoreError};

/// Replaces the container of the Workspace `name` with a new one of its source and its Definition
/// as they are now, as `request` asks, and with the logins and the display the old one had where
/// `request` names no other (API-workspace-rebuilt-from-its-definition §1, §5). Until the new one
/// can be created, the old one stays as it is (§4).
pub async fn rebuild<B: Backend>(
    backend: &B,
    name: &str,
    host_user: &str,
    env: &(dyn Fn(&str) -> Option<String> + Sync),
    mut request: Request,
    no_cache: bool,
    progress: Progress<'_>,
) -> Result<Up, CoreError> {
    let found = find(backend, name).await?;
    let labels = backend.inspect(&found.container).await?.labels;
    let had = labels.get(LOGINS_LABEL).map(|l| Logins::parse(l));
    let had = had
        .transpose()
        .map_err(|e| CoreError::Workspace(e.to_string()))?;
    request.logins = request.logins.or(had);
    request.rebuild = Some(Rebuild {
        no_cache,
        had_display: labels.contains_key(DISPLAY_LABEL),
    });
    let connect = || Ok(backend);
    start(
        connect,
        &found.source,
        None,
        host_user,
        env,
        request,
        progress,
    )
    .await
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;
    use std::sync::Mutex;

    use super::*;
    use crate::fake::FakeBackend;
    use crate::workspace::Outcome;
    use crate::{clones, git};

    const IMAGE: &str = r#"{ "image": "debian" }"#;
    const BUILD: &str = r#"{ "build": { "dockerfile": "Dockerfile" } }"#;

    /// A home of its own and a source folder `alpha` in it that holds `definition`, with the
    /// environment that names the home.
    fn source(case: &str, definition: &str) -> (PathBuf, impl Fn(&str) -> Option<String> + Sync) {
        let home =
            std::env::temp_dir().join(format!("brood-rebuild-{case}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&home);
        std::fs::create_dir_all(home.join("alpha/.devcontainer")).unwrap();
        let home = std::fs::canonicalize(home).unwrap();
        let alpha = home.join("alpha");
        define(&alpha, definition);
        std::fs::write(alpha.join(".devcontainer/Dockerfile"), "FROM debian\n").unwrap();
        let text = home.display().to_string();
        (alpha, move |name: &str| {
            (name == "HOME").then(|| text.clone())
        })
    }

    fn define(folder: &std::path::Path, definition: &str) {
        std::fs::write(folder.join(".devcontainer/devcontainer.json"), definition).unwrap();
    }

    type Env<'a> = &'a (dyn Fn(&str) -> Option<String> + Sync);

    /// The Workspace of `folder`, started and its calls forgotten.
    async fn started(folder: &std::path::Path, env: Env<'_>) -> FakeBackend {
        let backend = FakeBackend::default();
        let source = folder.display().to_string();
        let connect = || Ok(&backend);
        let request = Request::default();
        start(connect, &source, None, "1000:1000", env, request, &|_| {})
            .await
            .unwrap();
        backend.calls.lock().unwrap().clear();
        backend
    }

    async fn again(
        backend: &FakeBackend,
        env: Env<'_>,
        request: Request,
        no_cache: bool,
    ) -> Result<Up, CoreError> {
        rebuild(
            backend,
            "alpha",
            "1000:1000",
            env,
            request,
            no_cache,
            &|_| {},
        )
        .await
    }

    fn calls(backend: &FakeBackend) -> Vec<String> {
        backend.calls.lock().unwrap().clone()
    }

    // Verifies: API-workspace-rebuilt-from-its-definition G-38
    #[tokio::test]
    async fn the_old_container_goes_once_the_changed_definition_is_there() {
        let (alpha, env) = source("order", IMAGE);
        let backend = started(&alpha, &env).await;
        std::fs::write(alpha.join("work"), "mine").unwrap();
        define(&alpha, r#"{ "image": "fedora" }"#);
        let up = again(&backend, &env, Request::default(), false)
            .await
            .unwrap();
        assert_eq!(up.outcome, Outcome::Created);
        assert_eq!(
            calls(&backend),
            ["pull fedora", "remove new0", "create", "start new1"]
        );
        assert_eq!(std::fs::read_to_string(alpha.join("work")).unwrap(), "mine");
        let held = backend.containers.lock().unwrap();
        assert_eq!(held.len(), 1);
        assert_eq!(held[0].id, "new1");
    }

    // Verifies: API-workspace-rebuilt-from-its-definition G-38
    #[tokio::test]
    async fn a_refused_definition_and_a_failed_build_leave_the_old_container() {
        let (alpha, env) = source("refused", IMAGE);
        let mut backend = started(&alpha, &env).await;
        define(&alpha, r#"{ "image": "debian", "runArgs": ["--rm"] }"#);
        again(&backend, &env, Request::default(), false)
            .await
            .unwrap_err();
        define(&alpha, BUILD);
        backend.build_fails = Some("no space".into());
        let error = again(&backend, &env, Request::default(), false)
            .await
            .unwrap_err();
        assert!(error.to_string().contains("no space"), "{error}");
        assert!(calls(&backend).iter().all(|c| !c.starts_with("remove")));
        assert_eq!(backend.containers.lock().unwrap()[0].id, "new0");
    }

    // Verifies: API-workspace-rebuilt-from-its-definition SEC-host-access-asked-for-urls G-38
    #[tokio::test]
    async fn a_git_urls_clone_in_a_folder_needs_its_permissions_again() {
        let (alpha, env) = source("clone", IMAGE);
        let url = "https://example.com/alpha.git";
        let mark = clones::record(&env, url, Some(&alpha)).unwrap().unwrap();
        std::fs::create_dir_all(alpha.join(".git")).unwrap();
        let config = |url: &str| {
            let text = format!("[remote \"origin\"]\n\turl = {url}\n[brood]\n\tclone = {mark}\n");
            std::fs::write(alpha.join(".git/config"), text).unwrap();
        };
        config(url);
        git::check_host_clone(&alpha, &env).unwrap();
        let backend = started(&alpha, &env).await;
        define(
            &alpha,
            r#"{ "image": "debian",
                 "mounts": [ "source=/srv/data,target=/data,type=bind" ] }"#,
        );
        let error = again(&backend, &env, Request::default(), false)
            .await
            .unwrap_err();
        assert!(matches!(error, CoreError::HostAccess(_)), "{error}");
        assert!(calls(&backend).is_empty());

        let mut request = Request::default();
        request.allowed.paths.push("/srv/data".into());
        again(&backend, &env, request.clone(), false).await.unwrap();
        // A clone whose origin the Workspace changed is refused, as at each start.
        config("https://example.com/other.git");
        let error = again(&backend, &env, request, false).await.unwrap_err();
        assert!(error.to_string().contains("other.git"), "{error}");
    }

    // Verifies: API-workspace-rebuilt-from-its-definition
    #[tokio::test]
    async fn the_logins_carry_over_and_an_option_wins() {
        let (alpha, env) = source("logins", IMAGE);
        crate::profiles::make(&env, "work").unwrap();
        let mut backend = started(&alpha, &env).await;
        let labels = &mut backend.info.labels;
        labels.insert(LOGINS_LABEL.into(), "work".into());
        let label = |backend: &FakeBackend| {
            let created = backend.created.lock().unwrap();
            created.last().unwrap().labels[LOGINS_LABEL].clone()
        };
        again(&backend, &env, Request::default(), false)
            .await
            .unwrap();
        assert_eq!(label(&backend), Logins::parse("work").unwrap().to_string());
        let request = Request {
            logins: Some(Logins::HOST),
            ..Request::default()
        };
        again(&backend, &env, request, false).await.unwrap();
        assert_eq!(label(&backend), Logins::HOST.to_string());
    }

    // Verifies: API-workspace-rebuilt-from-its-definition SEC-host-display-for-workspace
    #[tokio::test]
    async fn the_display_carries_over_and_its_lack_is_named() {
        let (alpha, env) = source("display", IMAGE);
        let mut backend = started(&alpha, &env).await;
        let labels = &mut backend.info.labels;
        labels.insert(DISPLAY_LABEL.into(), "1".into());
        let notes = Mutex::new(Vec::new());
        let progress = |p| notes.lock().unwrap().push(format!("{p:?}"));
        let request = Request::default();
        rebuild(
            &backend,
            "alpha",
            "1000:1000",
            &env,
            request,
            false,
            &progress,
        )
        .await
        .unwrap();
        let notes = notes.lock().unwrap();
        assert!(notes.iter().any(|n| n.contains("cannot give")), "{notes:?}");
    }

    // Verifies: API-workspace-rebuilt-from-its-definition ARC-images-built-from-dockerfile
    #[tokio::test]
    async fn a_build_without_the_cache_moves_the_tag_and_a_failed_one_moves_it_back() {
        let (alpha, env) = source("anew", BUILD);
        let mut backend = started(&alpha, &env).await;
        let tag = backend.created.lock().unwrap()[0].image.clone();
        // With the cache, the image a start would take is taken.
        again(&backend, &env, Request::default(), false)
            .await
            .unwrap();
        assert!(calls(&backend).iter().all(|c| !c.starts_with("build")));
        assert!(!backend.builds.lock().unwrap()[0].1.anew);
        backend.calls.lock().unwrap().clear();

        again(&backend, &env, Request::default(), true)
            .await
            .unwrap();
        let aside = format!("brood-replaced:{}", tag.replace(':', "-"));
        let expected = [
            format!("tag {tag} {aside}"),
            format!("untag {tag}"),
            format!("build {tag}"),
            "remove new1".into(),
            "create".into(),
            "start new2".into(),
            format!("tag {tag} {aside}"),
            format!("untag {aside}"),
        ];
        assert_eq!(calls(&backend), expected);
        assert!(backend.builds.lock().unwrap()[1].1.anew);

        backend.build_fails = Some("no space".into());
        backend.calls.lock().unwrap().clear();
        again(&backend, &env, Request::default(), true)
            .await
            .unwrap_err();
        let expected = [
            format!("tag {tag} {aside}"),
            format!("untag {tag}"),
            format!("build {tag}"),
            format!("tag {aside} {tag}"),
            format!("untag {aside}"),
        ];
        assert_eq!(calls(&backend), expected);
        assert!(backend.images.lock().unwrap().contains_key(&tag));
    }

    // Verifies: API-workspace-rebuilt-from-its-definition
    #[tokio::test]
    async fn an_image_is_pulled_again_only_without_the_cache() {
        let (alpha, env) = source("pulled", IMAGE);
        let backend = started(&alpha, &env).await;
        again(&backend, &env, Request::default(), true)
            .await
            .unwrap();
        assert_eq!(calls(&backend)[0], "pull anew debian");
    }
}
