//! Replacing a Workspace's container with a new one of its source and its Definition as they are
//! now (API-workspace-rebuilt-from-its-definition). A rebuild plans its source and brings it up by
//! the steps of a start; what differs is decided here: where the source came from, what the old
//! container gives the new one, and that a new one is made whatever state the old one is in.

use std::path::Path;

use crate::aside::Aside;
use crate::bounded::Budget;
use crate::display::Reader;
use crate::labels::{Chosen, Kept};
use crate::phases::{Phase, Progress};
use crate::workspace::{self, Plan, Replacing, Settled, Step, Trust, Up, find, plan_url_with};
use crate::{Backend, CoreError, clones, git};

/// Replaces the container of the Workspace `name` with a new one of its source and its Definition
/// as they are now, as `request` asks, and with the choices the old one kept, by `Kept::again`,
/// where `request` names no other (API-workspace-rebuilt-from-its-definition §1, §5). Until the
/// new one can be created, the old one stays as it is (§4).
pub(crate) async fn rebuild<B: Backend>(
    backend: &B,
    name: &str,
    host_user: &str,
    env: &(dyn Fn(&str) -> Option<String> + Sync),
    request: impl Into<Settled>,
    no_cache: bool,
    progress: Progress<'_>,
) -> Result<Up, CoreError> {
    let reader = Reader::of(env);
    rebuild_reading(
        backend, name, host_user, env, request, no_cache, reader, progress,
    )
    .await
}

/// `rebuild`, with the host's display read by `reader`.
#[allow(clippy::too_many_arguments)]
async fn rebuild_reading<B: Backend>(
    backend: &B,
    name: &str,
    host_user: &str,
    env: &(dyn Fn(&str) -> Option<String> + Sync),
    request: impl Into<Settled>,
    no_cache: bool,
    reader: Reader,
    progress: Progress<'_>,
) -> Result<Up, CoreError> {
    let mut settled: Settled = request.into();
    let found = find(backend, name).await?;
    let labels = backend.inspect(&found.container).await?.labels;
    // A label naming no choice is refused, but where this rebuild names that choice (§5).
    let chosen = Chosen {
        logins: settled.request.logins.is_some(),
        git: settled.request.git.is_some(),
    };
    let had = Kept::read(&labels, name, chosen)?.again();
    // The logins and git's configuration carry over where the call names none; a container without
    // a label gets a new Workspace's (SEC-git-config-in-a-volume §2, §12).
    settled.request.logins = settled.request.logins.take().or(had.logins);
    // A git profile the settings no longer hold is made anew only by a choice (§12).
    if let Some(crate::git_config::Git::Profile(gone)) = &had.git
        && settled.request.git.is_none()
        && !settled.filled.git_profiles.contains_key(gone)
    {
        return Err(CoreError::Workspace(format!(
            "the container of '{name}' has the git profile '{gone}', which the setting \
             git.profiles no longer holds; `brood rebuild {name} --git <choice>` makes it anew \
             with a choice"
        )));
    }
    settled.request.git = settled.request.git.take().or(had.git);
    let folder = Path::new(&found.source);
    // The reads of the source folder share one budget, as at a start.
    let budget = Budget::default();
    let signs = if git::is_url(&found.source) {
        (false, false)
    } else {
        let signs = |folder: &Path| Ok(git::host_clone_signs(folder));
        budget.read(folder, signs).await?
    };
    // Its container says where a source came from. One of a brood before that label does not, and
    // a repository of it counts as a Git URL's: the record may lack its clone.
    let asker = clones::Asker::Rebuild(signs);
    let origin = clones::origin_of_container(&labels, folder, env, asker)?;
    let from_url = origin.from_url;
    // Before the label of the source, an image could name the display in Brood's place; the one
    // rule tells by the origin the folder shows (ARC-record-labels-in-one-module §10).
    let had_display = crate::labels::display_again(&labels, Some(from_url));
    if had.display && !had_display && !settled.request.display {
        progress(Phase::NotApplied(
            "the display, since this container does not say whether the user or its image asked \
             for it; `brood rebuild --display` gives it"
                .into(),
        ));
    }
    let mut plan = plan(
        backend,
        (&found.source, from_url),
        &budget,
        host_user,
        env,
        settled,
        progress,
    )
    .await?;
    plan.display_reader = reader;
    let up = replace(
        backend,
        workspace::with_programs(plan, env),
        no_cache,
        had_display,
        progress,
    )
    .await?;
    workspace::say_missing_logins(&up, env, progress);
    Ok(up)
}

/// The plan of the Workspace's `source` as a start makes it, but of a source that `from_url`
/// says came from a Git URL: its clone in a host folder is planned as a Git URL's, whose
/// permissions must be given again (§6). The folder is read within `budget`.
async fn plan<B: Backend>(
    backend: &B,
    (source, from_url): (&str, bool),
    budget: &Budget,
    host_user: &str,
    env: &(dyn Fn(&str) -> Option<String> + Sync),
    settled: Settled,
    progress: Progress<'_>,
) -> Result<Plan, CoreError> {
    // The arms of `workspace::plan_source`, but for a clone in a host folder.
    if git::is_url(source) {
        plan_url_with(backend, source, None, host_user, env, settled, progress).await
    } else if from_url {
        git::check_host_clone_within(budget, Path::new(source), env).await?;
        let chosen = (settled.logins_of_url(), Trust::Unasked);
        workspace::plan_clone(backend, budget, Path::new(source), env, settled, chosen).await
    } else {
        let connect = || Ok(backend);
        let source = Path::new(source);
        let planned = workspace::plan_by_folder(connect, budget, source, env, settled).await?;
        Ok(planned.1)
    }
}

/// Brings `plan` up in a new container that replaces the one its Workspace has, by the steps of a
/// start: those of a new container, whatever state the old one is in (§4). `no_cache` sets the
/// Definition's images aside and makes them anew (§8); the new container gets the display where
/// the old one `had_display` it (§5).
async fn replace<B: Backend>(
    backend: &B,
    plan: Plan,
    no_cache: bool,
    had_display: bool,
    progress: Progress<'_>,
) -> Result<Up, CoreError> {
    let existing = workspace::named(backend, &plan.name).await?;
    if let Some(other) = existing.as_ref().filter(|w| w.source != plan.source) {
        return Err(workspace::taken(&plan.name, other));
    }
    // Every refusal comes before the engine pulls, installs, or creates anything.
    let decision = workspace::decide_step(&plan, Step::Create)?;
    let replacing = Replacing {
        old: existing.as_ref(),
        aside: no_cache.then(Aside::default),
        had_display,
    };
    let (plan, claude_phases) = workspace::final_plan(backend, plan, &decision, progress).await?;
    workspace::bring_up(backend, &plan, decision, claude_phases, replacing, progress).await
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;
    use std::sync::Mutex;

    use super::*;
    use crate::fake::FakeBackend;
    use crate::git;
    use crate::labels::{DISPLAY_LABEL, FROM_URL_LABEL, LOGINS_LABEL, NAME_LABEL, SOURCE_LABEL};
    use crate::logins::Logins;
    use crate::phases::Outcome;
    use crate::workspace::{Request, start};

    const IMAGE: &str = r#"{ "image": "debian" }"#;
    const BUILD: &str = r#"{ "build": { "dockerfile": "Dockerfile" } }"#;

    /// A home of its own and a source folder `alpha` in it that holds `definition`, with the
    /// environment that names the home.
    fn source(
        case: &str,
        definition: &str,
    ) -> (PathBuf, impl Fn(&str) -> Option<String> + Sync + use<>) {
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
        headless(backend, "1000:1000", env, request, no_cache, &|_| {}).await
    }

    /// The rebuild of `alpha` on a host that gives no display, whatever the environment of the
    /// session that runs the test holds.
    async fn headless(
        backend: &FakeBackend,
        host_user: &str,
        env: Env<'_>,
        request: Request,
        no_cache: bool,
        progress: Progress<'_>,
    ) -> Result<Up, CoreError> {
        let reader = Reader::Given(Err("the host has no display to give".into()));
        rebuild_reading(
            backend, "alpha", host_user, env, request, no_cache, reader, progress,
        )
        .await
    }

    /// The calls of the engine, without the pull of the image that writes the volume of git's
    /// configuration and the write, whose order a test of its own decides
    /// (SEC-git-config-in-a-volume §6, §13).
    fn calls(backend: &FakeBackend) -> Vec<String> {
        let writer = format!("pull {}", crate::git::HELPER_IMAGE);
        let calls = backend.calls.lock().unwrap().clone();
        calls
            .into_iter()
            .filter(|c| *c != writer && c != "write brood-git-alpha")
            .collect()
    }

    // Verifies: API-workspace-rebuilt-from-its-definition G-15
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
            // The volume of git's configuration is made before the trial
            // (SEC-git-config-in-a-volume §5).
            [
                "pull fedora",
                "volume brood-git-alpha",
                "create",
                "remove new1",
                "remove new0",
                "create",
                "start new2"
            ]
        );
        assert_eq!(std::fs::read_to_string(alpha.join("work")).unwrap(), "mine");
        let held = backend.containers.lock().unwrap();
        assert_eq!(held.len(), 1);
        assert_eq!(held[0].id, "new2");
        // The trial is no Workspace at any time.
        let created = backend.created.lock().unwrap();
        assert!(!created[1].labels.contains_key(NAME_LABEL));
    }

    // Verifies: API-workspace-rebuilt-from-its-definition G-15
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

    // Verifies: SEC-home-via-workspace-and-logins API-workspace-rebuilt-from-its-definition
    #[tokio::test]
    async fn a_rebuild_whose_definition_now_mounts_the_home_is_refused_and_keeps_the_old() {
        let (alpha, env) = source("home-mount", IMAGE);
        let backend = started(&alpha, &env).await;
        define(
            &alpha,
            r#"{ "image": "debian", "mounts": [ "source=${localEnv:HOME}/.ssh,target=/s,type=bind" ] }"#,
        );
        let request = Request {
            logins: Some(Logins::HOST),
            ..Request::default()
        };
        let error = again(&backend, &env, request, false).await.unwrap_err();
        assert!(error.to_string().contains("lies in the home"), "{error}");
        assert!(calls(&backend).iter().all(|c| !c.starts_with("remove")));
        assert_eq!(backend.containers.lock().unwrap()[0].id, "new0");
    }

    // Verifies: API-workspace-rebuilt-from-its-definition SEC-host-access-asked-each-start G-15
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
        let budget = crate::bounded::Budget::default();
        git::check_host_clone_within(&budget, &alpha, &env)
            .await
            .unwrap();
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

    // Verifies: API-workspace-rebuilt-from-its-definition SEC-host-ports-allowed-per-start G-15
    #[tokio::test]
    async fn a_git_urls_rebuild_reaches_host_ports_only_with_their_permission() {
        let (alpha, env) = source("clone-ports", IMAGE);
        let url = "https://example.com/alpha.git";
        let mark = clones::record(&env, url, Some(&alpha)).unwrap().unwrap();
        std::fs::create_dir_all(alpha.join(".git")).unwrap();
        let text = format!("[remote \"origin\"]\n\turl = {url}\n[brood]\n\tclone = {mark}\n");
        std::fs::write(alpha.join(".git/config"), text).unwrap();
        let backend = started(&alpha, &env).await;
        define(
            &alpha,
            r#"{ "image": "debian", "customizations": { "brood": { "hostPorts": [9222] } } }"#,
        );
        let error = again(&backend, &env, Request::default(), false)
            .await
            .unwrap_err();
        assert!(
            matches!(&error, CoreError::HostPorts { ports, .. } if ports == &[9222]),
            "{error:?}"
        );
        assert!(error.to_string().contains("--allow-host-ports"), "{error}");
        // The old container stays.
        assert!(calls(&backend).is_empty(), "{:?}", calls(&backend));
        assert_eq!(backend.containers.lock().unwrap()[0].id, "new0");
        let request = Request {
            allow_host_ports: true,
            ..Request::default()
        };
        again(&backend, &env, request, false).await.unwrap();
    }

    // Verifies: API-workspace-rebuilt-from-its-definition G-15
    #[tokio::test]
    async fn what_the_engine_takes_no_container_for_leaves_the_old_one() {
        let (alpha, env) = source("no-create", IMAGE);
        let mut backend = started(&alpha, &env).await;
        backend.create_fails = Some("bind source path does not exist".into());
        again(&backend, &env, Request::default(), false)
            .await
            .unwrap_err();
        assert_eq!(
            calls(&backend),
            ["pull debian", "volume brood-git-alpha", "create"]
        );
        assert_eq!(backend.containers.lock().unwrap()[0].id, "new0");
    }

    // Verifies: SEC-host-access-asked-each-start API-workspace-rebuilt-from-its-definition G-15
    #[tokio::test]
    async fn a_clone_on_the_host_is_replaced_only_while_its_old_container_holds_still() {
        // Alone, with a create the engine refuses, and with an engine that cannot pause.
        for (case, expected) in [
            (
                "held",
                &[
                    "pull debian",
                    "pause new0",
                    "volume brood-git-alpha",
                    // Without Claude Code's login, its volume, made before the trial mounts it
                    // (OPS-claude-data-kept-per-workspace §3, §8).
                    "volume brood-claude-alpha",
                    "create",
                    "remove new1",
                    "remove new0",
                    "create",
                    "start new2",
                    // The remote user asked to give the volume to (§8).
                    "run new2",
                ][..],
            ),
            (
                "no-create",
                &[
                    "pull debian",
                    "pause new0",
                    "volume brood-git-alpha",
                    "volume brood-claude-alpha",
                    "create",
                    "unpause new0",
                ],
            ),
            ("no-pause", &["pull debian", "pause new0"]),
        ] {
            let (alpha, env) = source(&format!("holds-{case}"), IMAGE);
            with_origin(&alpha);
            let mut backend = started(&alpha, &env).await;
            let labels = &mut backend.info.labels;
            labels.insert(FROM_URL_LABEL.into(), "true".into());
            let refused = Some(format!("{case} here"));
            match case {
                "no-create" => backend.create_fails = refused,
                "no-pause" => backend.pause_fails = refused,
                _ => {}
            }
            let result = again(&backend, &env, Request::default(), false).await;
            assert_eq!(calls(&backend), expected, "{case}");
            let held = backend.containers.lock().unwrap()[0].id.clone();
            match result {
                Ok(_) => assert_eq!((case, held.as_str()), ("held", "new2")),
                Err(e) => {
                    assert!(e.to_string().contains(&format!("{case} here")), "{e}");
                    assert_eq!(held, "new0", "{case}");
                }
            }
        }
    }

    /// Makes `folder` a repository with an `origin`, and no mark of Brood's.
    fn with_origin(folder: &std::path::Path) {
        std::fs::create_dir_all(folder.join(".git")).unwrap();
        let text = "[remote \"origin\"]\n\turl = https://example.com/alpha.git\n";
        std::fs::write(folder.join(".git/config"), text).unwrap();
    }

    const DATA: &str = r#"{ "image": "debian",
        "mounts": [ "source=/brood-none/data,target=/data,type=bind" ] }"#;

    // Verifies: API-workspace-rebuilt-from-its-definition SEC-host-access-asked-each-start G-15
    #[tokio::test]
    async fn a_clone_the_record_lacks_is_a_git_urls_by_its_containers_label() {
        for (case, label, refused) in [
            ("url", Some("true"), true),
            ("folder", Some("false"), false),
            ("before-the-label", None, true),
        ] {
            let (alpha, env) = source(&format!("unrecorded-{case}"), IMAGE);
            with_origin(&alpha);
            let mut backend = started(&alpha, &env).await;
            let made = backend.created.lock().unwrap()[0].labels[FROM_URL_LABEL].clone();
            assert_eq!(made, "false");
            if let Some(label) = label {
                let labels = &mut backend.info.labels;
                labels.insert(FROM_URL_LABEL.into(), label.into());
            }
            define(&alpha, DATA);
            let result = again(&backend, &env, Request::default(), false).await;
            let asked = matches!(result, Err(CoreError::HostAccess(_)));
            assert_eq!(asked, refused, "{case}: {result:?}");
            let mut request = Request::default();
            request.allowed.paths.push("/brood-none/data".into());
            again(&backend, &env, request, false).await.unwrap();
            let created = backend.created.lock().unwrap();
            let label = &created.last().unwrap().labels[FROM_URL_LABEL];
            assert_eq!(label == "true", refused, "{case}");
        }
    }

    // Verifies: API-workspace-rebuilt-from-its-definition SEC-host-access-asked-each-start G-15
    #[tokio::test]
    async fn a_clone_brood_marked_or_recorded_is_a_git_urls_at_a_rebuild() {
        // A label that says otherwise, where the clone bears Brood's mark; and no label, where the
        // record holds the clone and its folder names no origin.
        for (case, label, marked, recorded) in [
            ("marked-false", Some("false"), true, false),
            ("recorded-unlabelled", None, false, true),
        ] {
            let (alpha, env) = source(&format!("brood-made-{case}"), IMAGE);
            if marked {
                std::fs::create_dir_all(alpha.join(".git")).unwrap();
                let text = "[brood]\n\tclone = a-mark\n";
                std::fs::write(alpha.join(".git/config"), text).unwrap();
            }
            let mut backend = started(&alpha, &env).await;
            if recorded {
                let url = "https://example.com/alpha.git";
                crate::clones::record(&env, url, Some(&alpha)).unwrap();
            }
            let labels = &mut backend.info.labels;
            match label {
                Some(label) => labels.insert(FROM_URL_LABEL.into(), label.into()),
                None => labels.remove(FROM_URL_LABEL),
            };
            define(&alpha, DATA);
            let result = again(&backend, &env, Request::default(), false).await;
            assert!(
                matches!(result, Err(CoreError::HostAccess(_))),
                "{case}: {result:?}"
            );
        }
    }

    // Verifies: SEC-host-access-asked-each-start API-workspace-rebuilt-from-its-definition
    #[tokio::test]
    async fn a_link_the_old_container_changes_during_the_rebuild_reaches_nothing() {
        // While the image is there but nothing is made yet, and once the trial of the new container
        // is.
        for late in [false, true] {
            let (alpha, env) = source(&format!("swapped-{late}"), IMAGE);
            with_origin(&alpha);
            let mut backend = started(&alpha, &env).await;
            let labels = &mut backend.info.labels;
            labels.insert(FROM_URL_LABEL.into(), "true".into());
            let data = alpha.join("data");
            std::fs::create_dir(&data).unwrap();
            let mount = "source=${localWorkspaceFolder}/data,target=/data,type=bind";
            define(
                &alpha,
                &format!(r#"{{ "image": "debian", "mounts": ["{mount}"] }}"#),
            );
            let home = alpha.parent().unwrap().to_path_buf();
            let swap = move || {
                if data.is_dir() && !data.is_symlink() {
                    std::fs::remove_dir(&data).unwrap();
                    std::os::unix::fs::symlink(&home, &data).unwrap();
                }
            };
            let progress = |p| {
                if !late && matches!(p, Phase::Pulling(_)) {
                    swap();
                }
            };
            if late {
                *backend.on_remove.lock().unwrap() = Some(("new1".into(), Box::new(swap.clone())));
            }
            let request = Request::default();
            let error = rebuild(&backend, "alpha", "1:1", &env, request, false, &progress)
                .await
                .unwrap_err()
                .to_string();
            assert!(error.contains("since brood checked it"), "{error}");
            let expected: &[&str] = match late {
                false => &[],
                true => &[
                    "volume brood-git-alpha",
                    "volume brood-claude-alpha",
                    "create",
                    "remove new1",
                ],
            };
            // The old container stays, or else the clone would pass for a local folder.
            let expected = [&["pull debian", "pause new0"], expected, &["unpause new0"]].concat();
            assert_eq!(calls(&backend), expected);
        }
    }

    // Verifies: SEC-home-via-workspace-and-logins API-workspace-rebuilt-from-its-definition
    #[tokio::test]
    async fn a_login_mount_that_passes_by_one_reading_is_refused_before_the_create_of_a_rebuild() {
        let (alpha, env) = source("gh-link", IMAGE);
        let backend = started(&alpha, &env).await;
        let home = alpha.parent().unwrap();
        let gh = crate::workspace::tests::gh_config_through_a_link(home, "rebuild");
        let env = move |name: &str| match name {
            "GH_CONFIG_DIR" => Some(gh.clone()),
            name => env(name),
        };
        let request = Request {
            logins: Some(Logins::parse("host:gh").unwrap()),
            ..Request::default()
        };
        let error = again(&backend, &env, request, false).await.unwrap_err();
        let error = error.to_string();
        let said = "the new container of 'alpha' would bind";
        assert!(error.contains(said), "{error}");
        // The old container stays, and the engine creates none.
        assert_eq!(calls(&backend), ["pull debian"]);
    }

    // Verifies: API-workspace-rebuilt-from-its-definition SEC-logins-host-or-none-chosen G-15
    #[tokio::test]
    async fn the_logins_carry_over_and_an_option_wins() {
        let (alpha, env) = source("logins", IMAGE);
        let mut backend = started(&alpha, &env).await;
        let labels = &mut backend.info.labels;
        labels.insert(LOGINS_LABEL.into(), "host:claude".into());
        let label = |backend: &FakeBackend| {
            let created = backend.created.lock().unwrap();
            created.last().unwrap().labels[LOGINS_LABEL].clone()
        };
        again(&backend, &env, Request::default(), false)
            .await
            .unwrap();
        assert_eq!(label(&backend), "host:claude");
        let request = Request {
            logins: Some(Logins::HOST),
            ..Request::default()
        };
        again(&backend, &env, request, false).await.unwrap();
        assert_eq!(label(&backend), Logins::HOST.to_string());
    }

    // Verifies: API-workspace-rebuilt-from-its-definition G-15
    // Verifies: ARC-record-labels-in-one-module SEC-git-config-in-a-volume
    // Verifies: OPS-claude-data-kept-per-workspace API-daemon-exposes-app-ports
    #[tokio::test]
    async fn a_rebuild_without_options_keeps_each_choice_of_the_old_container() {
        use crate::git_config::Git;
        let definition = r#"{ "image": "debian", "appPort": "0.0.0.0:4320:4320",
            "customizations": { "brood": { "hostPorts": [9222] } } }"#;
        let (alpha, env) = source("kept", definition);
        let backend = FakeBackend::default();
        let request = Request {
            logins: Some(Logins::parse("host:claude").unwrap()),
            git: Some(Git::None),
            ..Request::default()
        };
        let source = alpha.display().to_string();
        start(
            || Ok(&backend),
            &source,
            None,
            "1:1",
            &env,
            request,
            &|_| {},
        )
        .await
        .unwrap();
        let mut backend = backend;
        let made = backend
            .created
            .lock()
            .unwrap()
            .last()
            .unwrap()
            .labels
            .clone();
        backend.info.labels = made;
        // The display is the user's, and no host here gives it, so the rebuild names it.
        let labels = &mut backend.info.labels;
        labels.insert(DISPLAY_LABEL.into(), "1".into());
        let old = Kept::read(&backend.info.labels, "alpha", Chosen::default()).unwrap();
        let notes = Mutex::new(Vec::new());
        let progress = |p| notes.lock().unwrap().push(format!("{p:?}"));
        headless(&backend, "1:1", &env, Request::default(), false, &progress)
            .await
            .unwrap();
        let created = backend
            .created
            .lock()
            .unwrap()
            .last()
            .unwrap()
            .labels
            .clone();
        let new = Kept::read(&created, "alpha", Chosen::default()).unwrap();
        let notes = notes.into_inner().unwrap();
        // Each field the old container kept, none of them a new Workspace's choice, and that the
        // new one has it. The logins, git, and the display carry over by `Kept::again`. The folder
        // of Claude Code's data follows the setting and the name, and the addresses and the host's
        // ports follow the Definition (OPS-claude-data-kept-per-workspace §1, §9,
        // API-workspace-rebuilt-from-its-definition §6): with those unchanged here, their equality
        // pins that the rebuild keeps them. A field added to `Kept` fails to compile here until it
        // is treated.
        let Kept {
            logins,
            display,
            git,
            claude_data,
            exposed,
            host_ports,
            app_ports,
            collector_port,
        } = old;
        assert_eq!(logins, Some(Logins::parse("host:claude").unwrap()));
        assert_eq!(new.logins, logins);
        assert!(display);
        assert!(notes.iter().any(|n| n.contains("cannot give")), "{notes:?}");
        assert_eq!(git, Some(Git::None));
        assert_eq!(new.git, git);
        assert!(claude_data.is_some());
        assert_eq!(new.claude_data, claude_data);
        assert!(!exposed.is_empty());
        assert_eq!(new.exposed, exposed);
        assert_eq!(host_ports, [9222]);
        assert_eq!(new.host_ports, host_ports);
        assert!(!app_ports.is_empty());
        assert_eq!(new.app_ports, app_ports);
        assert_eq!(new.collector_port, collector_port);
    }

    // Verifies: OPS-claude-data-kept-per-workspace G-30 G-15
    #[tokio::test]
    async fn a_login_withheld_from_root_comes_back_by_a_rebuild_with_logins_host() {
        let (alpha, env) = source("root", r#"{ "image": "debian" }"#);
        let mut backend = FakeBackend {
            rootful: true,
            ..Default::default()
        };
        let request = Request {
            logins: Some(Logins::HOST),
            ..Request::default()
        };
        let source = alpha.display().to_string();
        let up = start(
            || Ok(&backend),
            &source,
            None,
            "1000:1000",
            &env,
            request,
            &|_| {},
        );
        up.await.unwrap();
        let label = |backend: &FakeBackend| {
            let created = backend.created.lock().unwrap();
            created.last().unwrap().labels[LOGINS_LABEL].clone()
        };
        assert_eq!(label(&backend), "host:gh");
        backend
            .info
            .labels
            .insert(LOGINS_LABEL.into(), label(&backend));
        let rebuilt = async |backend: &FakeBackend, request: Request| {
            let phases = std::sync::Mutex::new(Vec::new());
            let progress = |p: Phase| phases.lock().unwrap().push(p.key().to_string());
            rebuild(
                backend,
                "alpha",
                "1000:1000",
                &env,
                request,
                false,
                &progress,
            )
            .await
            .unwrap();
            phases.into_inner().unwrap()
        };
        // Root still: the login asked for again is withheld again, and the phase says so.
        let asked = Request {
            logins: Some(Logins::HOST),
            ..Request::default()
        };
        let phases = rebuilt(&backend, asked.clone()).await;
        assert!(
            phases.iter().any(|k| k == "claude-login-withheld"),
            "{phases:?}"
        );
        assert_eq!(label(&backend), "host:gh");
        // With a remoteUser, a rebuild keeps the label it carries over, and one that asks for the
        // host's logins gets Claude Code's.
        define(&alpha, r#"{ "image": "debian", "remoteUser": "vscode" }"#);
        let phases = rebuilt(&backend, Request::default()).await;
        assert!(
            !phases.iter().any(|k| k == "claude-login-withheld"),
            "{phases:?}"
        );
        assert_eq!(label(&backend), "host:gh");
        rebuilt(&backend, asked).await;
        assert_eq!(label(&backend), "host");
    }

    // Verifies: OPS-claude-data-kept-per-workspace API-workspace-rebuilt-from-its-definition G-15
    #[tokio::test]
    async fn a_rebuild_that_newly_withholds_the_login_makes_claudes_volume_before_the_trial() {
        let (alpha, env) = source("claude-volume", IMAGE);
        let backend = FakeBackend::default();
        let host = Request {
            logins: Some(Logins::HOST),
            ..Request::default()
        };
        let source = alpha.display().to_string();
        let up = start(
            || Ok(&backend),
            &source,
            None,
            "1000:1000",
            &env,
            host,
            &|_| {},
        );
        up.await.unwrap();
        let volume = crate::own_volume::Kind::ClaudeData.volume("alpha");
        let mounts = |spec: &crate::ContainerSpec| {
            spec.mounts
                .iter()
                .any(|m| m.source.as_deref() == Some(volume.as_str()))
        };
        assert!(!mounts(backend.created.lock().unwrap().last().unwrap()));
        let before = backend.created.lock().unwrap().len();
        backend.calls.lock().unwrap().clear();
        let none = Request {
            logins: Some(Logins::NONE),
            ..Request::default()
        };
        again(&backend, &env, none, false).await.unwrap();
        // The trial mounts the volume as the new container does. So Brood makes it with its label
        // before the first create, and the engine makes none without it (§3, §8).
        let calls = calls(&backend);
        let made = calls.iter().position(|c| *c == format!("volume {volume}"));
        let created = calls.iter().position(|c| c == "create");
        assert!(made.is_some() && made < created, "{calls:?}");
        let trial = backend.created.lock().unwrap()[before].clone();
        assert!(mounts(&trial), "{:?}", trial.mounts);
        let labels = backend.made_volumes.lock().unwrap().clone();
        let labels = labels.iter().find(|(n, _)| *n == volume).unwrap();
        assert_eq!(labels.1, crate::own_volume::labels(&source));
        let _ = std::fs::remove_dir_all(alpha.parent().unwrap());
    }

    // Verifies: SEC-git-config-in-a-volume G-15
    #[tokio::test]
    async fn the_git_configuration_carries_over_and_an_option_wins() {
        use crate::git_config::Git;
        use crate::labels::GIT_LABEL;
        let (alpha, env) = source("git", IMAGE);
        let mut backend = started(&alpha, &env).await;
        let label = |backend: &FakeBackend| {
            let created = backend.created.lock().unwrap();
            created.last().unwrap().labels[GIT_LABEL].clone()
        };
        // A container without the label gets a new Workspace's choice.
        backend.info.labels.remove(GIT_LABEL);
        again(&backend, &env, Request::default(), false)
            .await
            .unwrap();
        assert_eq!(label(&backend), "host");
        backend.info.labels.insert(GIT_LABEL.into(), "none".into());
        again(&backend, &env, Request::default(), false)
            .await
            .unwrap();
        assert_eq!(label(&backend), "none");
        let request = Request {
            git: Some(Git::Host),
            ..Request::default()
        };
        again(&backend, &env, request, false).await.unwrap();
        assert_eq!(label(&backend), "host");
        // A label that is no choice is refused by its text, and made anew by a choice.
        backend.info.labels.insert(GIT_LABEL.into(), "Work!".into());
        let said = again(&backend, &env, Request::default(), false)
            .await
            .map(|up| up.name)
            .unwrap_err()
            .to_string();
        for named in [GIT_LABEL, "'Work!'", "brood rm alpha", "--git <choice>"] {
            assert!(said.contains(named), "{named}: {said}");
        }
        let request = Request {
            git: Some(Git::None),
            ..Request::default()
        };
        again(&backend, &env, request, false).await.unwrap();
        assert_eq!(label(&backend), "none");
    }

    // Verifies: SEC-git-config-in-a-volume G-15
    #[tokio::test]
    async fn a_rebuild_writes_the_volume_once_the_old_container_is_gone_and_none_removes_it() {
        use crate::git_config::Git;
        let (alpha, env) = source("git-volume", IMAGE);
        let mut backend = started(&alpha, &env).await;
        let at = |calls: &[String], call: &str| {
            calls
                .iter()
                .position(|c| c == call)
                .unwrap_or_else(|| panic!("{call}: {calls:?}"))
        };
        let old = backend.containers.lock().unwrap()[0].id.clone();
        // An engine that cannot pull the writer's image keeps the old container (§8).
        backend.pull_fails = Some((crate::git::HELPER_IMAGE.into(), "offline".into()));
        let error = again(&backend, &env, Request::default(), false)
            .await
            .map(|up| up.name)
            .unwrap_err()
            .to_string();
        assert!(
            error.contains("brood-git-alpha") && error.contains("offline"),
            "{error}"
        );
        let calls = backend.calls.lock().unwrap().clone();
        assert!(!calls.contains(&format!("remove {old}")), "{calls:?}");
        assert_eq!(backend.containers.lock().unwrap()[0].id, old);
        backend.pull_fails = None;
        backend.calls.lock().unwrap().clear();
        again(&backend, &env, Request::default(), false)
            .await
            .unwrap();
        let calls = backend.calls.lock().unwrap().clone();
        // Made before any container mounts it, the trial's included; written once the old
        // container, which mounts it too, is gone (§5, §6).
        assert!(
            at(&calls, "volume brood-git-alpha") < at(&calls, "create"),
            "{calls:?}"
        );
        let removed = at(&calls, &format!("remove {old}"));
        assert!(removed < at(&calls, "write brood-git-alpha"), "{calls:?}");
        // A rebuild to none removes it after the old container (§13).
        let old = backend.containers.lock().unwrap()[0].id.clone();
        backend.calls.lock().unwrap().clear();
        let request = Request {
            git: Some(Git::None),
            ..Request::default()
        };
        again(&backend, &env, request, false).await.unwrap();
        let calls = backend.calls.lock().unwrap().clone();
        let gone = at(&calls, "remove volume brood-git-alpha");
        assert!(at(&calls, &format!("remove {old}")) < gone, "{calls:?}");
        assert!(!calls.iter().any(|c| c.starts_with("write ")), "{calls:?}");
        let created = backend.created.lock().unwrap().last().unwrap().clone();
        assert!(
            !created
                .mounts
                .iter()
                .any(|m| m.target.starts_with("/brood/git"))
        );
        assert!(
            backend
                .made_volumes
                .lock()
                .unwrap()
                .iter()
                .all(|(n, _)| n != "brood-git-alpha")
        );
    }

    // Verifies: SEC-git-config-in-a-volume G-15
    #[tokio::test]
    async fn a_container_from_before_the_volume_starts_with_its_copy_and_a_rebuild_moves_it() {
        use crate::git_config::{HOST_TARGET, PROFILE_TARGET};
        use crate::labels::GIT_LABEL;
        use std::os::unix::fs::PermissionsExt;
        let (alpha, env) = source("git-before", IMAGE);
        let home = alpha.parent().unwrap().to_path_buf();
        std::fs::create_dir_all(home.join(".config/git")).unwrap();
        std::fs::write(home.join(".config/git/config"), "[user]\n\tname = Host\n").unwrap();
        let work = serde_json::json!({ "work": { "name": "Me", "email": "me@work" } });
        crate::settings::change(
            &env,
            &[(crate::settings::GIT_PROFILES.into(), Some(work.clone()))],
        )
        .unwrap();
        let mut backend = started(&alpha, &env).await;
        // The container as a brood before the volume made it: a bind of the copy and of the git
        // profile's folder, and no volume (§17).
        let git = home.join(".config/brood/git");
        let bind = |folder: &str, target: &str| {
            (git.join(folder).display().to_string(), target.to_string())
        };
        backend.info.binds = vec![bind("host", HOST_TARGET), bind("work", PROFILE_TARGET)];
        backend.info.labels.insert(GIT_LABEL.into(), "work".into());
        for container in backend.containers.lock().unwrap().iter_mut() {
            container.state = "exited".into();
        }
        let writes = backend.git_writes.lock().unwrap().len();
        let source = alpha.display().to_string();
        let up = start(
            || Ok(&backend),
            &source,
            None,
            "1000:1000",
            &env,
            Request::default(),
            &|_| {},
        )
        .await
        .unwrap();
        assert_eq!(up.outcome, Outcome::Started);
        // Its copy on the host is written anew, each folder 0700 and each file 0600; its volume,
        // which it has not, is not written.
        assert_eq!(backend.git_writes.lock().unwrap().len(), writes);
        let mode = |p: &std::path::Path| std::fs::metadata(p).unwrap().permissions().mode() & 0o777;
        for folder in ["host", "work"] {
            assert_eq!(mode(&git.join(folder)), 0o700, "{folder}");
        }
        for file in ["host/config", "host/system", "work/config"] {
            assert_eq!(mode(&git.join(file)), 0o600, "{file}");
        }
        let text = std::fs::read_to_string(git.join("work/config")).unwrap();
        assert!(text.contains("me@work"), "{text}");
        // A rebuild makes it anew with the volume, and binds nothing under brood/git.
        let settled = Settled {
            request: Request::default(),
            filled: crate::settings::Filled {
                git_profiles: crate::git_config::profiles_of(&work).unwrap(),
                ..crate::settings::Filled::default()
            },
        };
        rebuild(
            &backend,
            "alpha",
            "1000:1000",
            &env,
            settled,
            false,
            &|_| {},
        )
        .await
        .unwrap();
        let created = backend.created.lock().unwrap().last().unwrap().clone();
        assert_eq!(created.labels[GIT_LABEL], "work");
        let mounted: Vec<_> = created
            .mounts
            .iter()
            .filter(|m| m.target.starts_with("/brood/git"))
            .map(|m| (m.kind, m.source.clone().unwrap(), m.target.as_str()))
            .collect();
        let volume = (
            brood_devcontainer::MountKind::Volume,
            "brood-git-alpha".to_string(),
            "/brood/git",
        );
        assert_eq!(mounted, [volume]);
        assert_eq!(backend.git_writes.lock().unwrap().len(), writes + 1);
    }

    // Verifies: SEC-git-config-in-a-volume G-15
    #[tokio::test]
    async fn a_git_profile_carries_over_and_one_that_is_gone_is_made_anew_only_by_a_choice() {
        use crate::git_config::Git;
        use crate::labels::GIT_LABEL;
        use crate::settings::Filled;
        let (alpha, env) = source("git-profile", IMAGE);
        let mut backend = started(&alpha, &env).await;
        backend.info.labels.insert(GIT_LABEL.into(), "work".into());
        let settled = |git: Option<Git>, profiles: serde_json::Value| Settled {
            request: Request {
                git,
                ..Request::default()
            },
            filled: Filled {
                git_profiles: crate::git_config::profiles_of(&profiles).unwrap(),
                ..Filled::default()
            },
        };
        let rebuilt = |settled: Settled| {
            rebuild(
                &backend,
                "alpha",
                "1000:1000",
                &env,
                settled,
                false,
                &|_| {},
            )
        };
        let label = || {
            let created = backend.created.lock().unwrap();
            created.last().unwrap().labels[GIT_LABEL].clone()
        };
        let work = serde_json::json!({ "work": { "name": "Me", "email": "me@work" } });
        // The settings hold it, which a start reads its file from.
        crate::settings::change(
            &env,
            &[(crate::settings::GIT_PROFILES.into(), Some(work.clone()))],
        )
        .unwrap();
        rebuilt(settled(None, work)).await.unwrap();
        assert_eq!(label(), "work");
        let count = backend.created.lock().unwrap().len();
        let said = rebuilt(settled(None, serde_json::json!({})))
            .await
            .map(|up| up.name)
            .unwrap_err()
            .to_string();
        for named in [
            "'work'",
            "git.profiles",
            "brood rebuild alpha --git <choice>",
        ] {
            assert!(said.contains(named), "{named}: {said}");
        }
        assert_eq!(backend.created.lock().unwrap().len(), count);
        rebuilt(settled(Some(Git::Host), serde_json::json!({})))
            .await
            .unwrap();
        assert_eq!(label(), "host");
    }

    // Verifies: API-workspace-rebuilt-from-its-definition SEC-logins-host-or-none-chosen
    #[tokio::test]
    async fn a_label_brood_cannot_read_is_refused_but_made_anew_by_a_choice() {
        // One that names a profile of an older brood, and one that is no choice at all.
        for (case, text) in [(0, "host:claude,work:gh"), (1, "Work!")] {
            let (alpha, env) = source(&format!("unread-label-{case}"), IMAGE);
            let mut backend = started(&alpha, &env).await;
            let labels = &mut backend.info.labels;
            labels.insert(LOGINS_LABEL.into(), text.into());
            let refused = again(&backend, &env, Request::default(), false).await;
            let said = refused.map(|up| up.name).unwrap_err().to_string();
            for named in [
                LOGINS_LABEL,
                &format!("'{text}'"),
                "'alpha'",
                "cannot be read",
                "`brood rm alpha`",
                "`brood rebuild alpha --logins <choice>`",
            ] {
                assert!(said.contains(named), "{named}: {said}");
            }
            assert!(!calls(&backend).contains(&"create".to_string()));
            let request = Request {
                logins: Some(Logins::parse("host:claude").unwrap()),
                ..Request::default()
            };
            again(&backend, &env, request, false).await.unwrap();
            let created = backend.created.lock().unwrap().last().unwrap().clone();
            assert_eq!(created.labels[LOGINS_LABEL], "host:claude");
            let targets: Vec<&str> = created.mounts.iter().map(|m| m.target.as_str()).collect();
            assert!(targets.contains(&"/brood/claude"), "{targets:?}");
            assert!(
                !targets.iter().any(|t| t.starts_with("/brood/gh")),
                "{targets:?}"
            );
        }
    }

    // Verifies: SEC-home-via-workspace-and-logins G-15
    #[tokio::test]
    async fn a_container_that_binds_the_home_is_made_anew_by_a_rebuild_without_that_mount() {
        let (alpha, env) = source("held", IMAGE);
        let home = alpha.parent().unwrap().to_path_buf();
        let mut backend = started(&alpha, &env).await;
        let (data, gh) = (home.join("data"), home.join(".config/gh"));
        let text = |path: &std::path::Path| path.display().to_string();
        // Made by hand, or by an older brood that mounted gh's whole folder.
        backend.info.binds = vec![
            (text(&data), "/data".into()),
            (text(&gh), "/brood/gh".into()),
        ];
        let with_data = format!(
            r#"{{ "image": "debian", "mounts": ["source={},target=/data,type=bind"] }}"#,
            data.display()
        );
        define(&alpha, &with_data);
        let gh_alone = || Request {
            logins: Some(Logins::parse("host:gh").unwrap()),
            ..Request::default()
        };
        // Its Definition has the mount still: the rebuild is refused, and the old container stays.
        let refused = again(&backend, &env, gh_alone(), false).await;
        let said = refused.map(|up| up.name).unwrap_err().to_string();
        assert!(
            said.contains(&format!("{} → /data", data.display())),
            "{said}"
        );
        let made = calls(&backend);
        assert!(
            !made
                .iter()
                .any(|c| c == "create" || c.starts_with("remove")),
            "{made:?}"
        );
        // Dropped there: the rebuild makes it anew, with gh's hosts.yml alone.
        define(&alpha, IMAGE);
        let up = again(&backend, &env, gh_alone(), false).await.unwrap();
        assert_eq!(up.outcome, Outcome::Created);
        let created = backend.created.lock().unwrap().last().unwrap().clone();
        let sources: Vec<&str> = created
            .mounts
            .iter()
            .filter_map(|m| m.source.as_deref())
            .collect();
        assert!(
            sources.contains(&text(&gh.join("hosts.yml")).as_str()),
            "{sources:?}"
        );
        assert!(!sources.contains(&text(&gh).as_str()), "{sources:?}");
        assert!(!sources.contains(&text(&data).as_str()), "{sources:?}");
    }

    // Verifies: API-workspace-rebuilt-from-its-definition SEC-host-display-only-where-asked G-15
    #[tokio::test]
    async fn the_display_carries_over_and_its_lack_is_named() {
        let (alpha, env) = source("display", IMAGE);
        let mut backend = started(&alpha, &env).await;
        let labels = &mut backend.info.labels;
        labels.insert(DISPLAY_LABEL.into(), "1".into());
        let notes = Mutex::new(Vec::new());
        let progress = |p| notes.lock().unwrap().push(format!("{p:?}"));
        let request = Request::default();
        headless(&backend, "1000:1000", &env, request, false, &progress)
            .await
            .unwrap();
        let notes = notes.lock().unwrap();
        assert!(notes.iter().any(|n| n.contains("cannot give")), "{notes:?}");
    }

    // Verifies: API-workspace-rebuilt-from-its-definition SEC-host-display-only-where-asked G-15
    #[tokio::test]
    async fn the_display_an_image_names_is_no_display_of_the_old_container() {
        let (alpha, env) = source("display-of-image", IMAGE);
        with_origin(&alpha);
        for (label, from_url, has) in [
            ("1", Some("true"), true),
            ("", Some("true"), false),
            ("1", None, false),
        ] {
            let mut backend = started(&alpha, &env).await;
            let labels = &mut backend.info.labels;
            labels.insert(DISPLAY_LABEL.into(), label.into());
            if let Some(from_url) = from_url {
                labels.insert(FROM_URL_LABEL.into(), from_url.into());
            }
            let notes = Mutex::new(Vec::new());
            let progress = |p| notes.lock().unwrap().push(format!("{p:?}"));
            let request = Request::default();
            headless(&backend, "1:1", &env, request, false, &progress)
                .await
                .unwrap();
            // No display can be given here, so the rebuild names it where it was asked for.
            let notes = notes.lock().unwrap();
            let asked = notes.iter().any(|n| n.contains("cannot give"));
            let named = notes.iter().any(|n| n.contains("does not say"));
            assert_eq!(named, from_url.is_none());
            assert_eq!(asked, has, "{label:?} {from_url:?}: {notes:?}");
        }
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
            "volume brood-git-alpha".into(),
            "create".into(),
            "remove new3".into(),
            "remove new2".into(),
            "create".into(),
            "start new4".into(),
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

    // Verifies: SEC-host-access-asked-each-start API-workspace-rebuilt-from-its-definition
    #[tokio::test]
    async fn a_link_changed_until_the_old_container_is_gone_reaches_nothing() {
        // A clone in the volume, whose running container is not held still, and one on the host
        // whose container was stopped when the rebuild began and started since.
        for (volume_clone, state) in [(true, "running"), (false, "exited")] {
            let case = format!("late-link-{volume_clone}");
            let (alpha, env) = source(&case, IMAGE);
            let home = alpha.parent().unwrap().to_path_buf();
            // The data lies outside the home, which no mount reaches
            // (SEC-home-via-workspace-and-logins §1).
            let data = home.with_file_name(format!("{}-data", home.file_name().unwrap().display()));
            let _ = std::fs::remove_dir_all(&data);
            std::fs::create_dir(&data).unwrap();
            let mount = format!("source={},target=/data,type=bind", data.display());
            let definition = format!(r#"{{ "image": "debian", "mounts": ["{mount}"] }}"#);
            define(&alpha, &definition);
            with_origin(&alpha);
            let source = alpha.display().to_string();
            let backend = FakeBackend::default();
            let labels = [
                (NAME_LABEL, "alpha"),
                (SOURCE_LABEL, &source),
                (FROM_URL_LABEL, "true"),
            ];
            let summary = crate::ContainerSummary {
                id: "old".into(),
                labels: labels.map(|(k, v)| (k.to_string(), v.to_string())).into(),
                state: state.into(),
            };
            backend.containers.lock().unwrap().push(summary);
            let mut request = Settled::default();
            request.request.allowed.paths.push(data.clone());
            let budget = Budget::default();
            let planned = plan(
                &backend,
                (&source, true),
                &budget,
                "1:1",
                &env,
                request,
                &|_| {},
            );
            let mut plan = planned.await.unwrap();
            if volume_clone {
                let home = plan.kind.host_folder().map(Path::to_path_buf);
                plan.kind = workspace::SourceKind::VolumeClone { home };
            }
            let (from, to) = (data.clone(), home.clone());
            let swap = move || {
                std::fs::remove_dir(&from).unwrap();
                std::os::unix::fs::symlink(&to, &from).unwrap();
            };
            *backend.on_remove.lock().unwrap() = Some(("old".into(), Box::new(swap)));
            let replaced = replace(&backend, plan, false, false, &|_| {});
            let refused = replaced.await.unwrap_err();
            let said = refused.to_string();
            assert!(said.contains("since brood checked it"), "{case}: {said}");
            let calls = backend.calls.lock().unwrap().clone();
            assert_eq!(calls.last().unwrap(), "remove old", "{case}: {calls:?}");
            let _ = std::fs::remove_dir_all(&home);
            let _ = std::fs::remove_file(&data);
            let _ = std::fs::remove_dir_all(&data);
        }
    }

    // Verifies: API-host-folder-reads-bounded API-workspace-rebuilt-from-its-definition
    #[tokio::test]
    async fn a_rebuild_gives_up_its_folder_at_any_read_after_the_first() {
        let held_for = std::time::Duration::from_millis(20);
        let (alpha, env) = source("held-later", IMAGE);
        let backend = started(&alpha, &env).await;
        let mut failed = 0;
        for answered in 1..100 {
            let held = crate::bounded::hold_after(&alpha, held_for, answered);
            let began = std::time::Instant::now();
            let rebuilt = again(&backend, &env, Request::default(), false).await;
            let took = began.elapsed();
            drop(held);
            let Err(error) = rebuilt else {
                break;
            };
            let error = error.to_string();
            assert!(
                error.contains(&crate::bounded::late(&alpha, held_for)),
                "after {answered} reads: {error}"
            );
            assert!(took < std::time::Duration::from_secs(3), "{took:?}");
            failed += 1;
        }
        // After the folder's marks of a clone, the reads of a start: the first, its links, its
        // GitHub remote, its Definition, the rules of its mounts, and the container it has.
        assert_eq!(failed, 6);
    }
}
