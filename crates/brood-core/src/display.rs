//! The host's display for a Workspace that asks for it: its Wayland socket, its X11 sockets with
//! a cookie for any host name, and its GPU (SEC-host-display-only-where-asked §2, §3, §4). A start
//! asks it here whether the Workspace wants the display, reads it, gives it to a new container,
//! and writes its cookie again; `brood rm` removes the cookie here.

use std::path::{Path, PathBuf};

use crate::phases::{Phase, Progress};
use crate::workspace::{Plan, Step};
use crate::{Backend, ContainerSpec, CoreError, Mount, MountKind};

/// Where the host's Wayland socket lies in the container; `WAYLAND_DISPLAY` names it by its path.
pub const WAYLAND_TARGET: &str = "/tmp/brood-wayland-0";
/// Where the host's X11 sockets lie, on the host and in the container.
pub const X11_SOCKETS: &str = "/tmp/.X11-unix";
/// Where the X11 cookie lies in the container.
pub const XAUTHORITY_TARGET: &str = "/tmp/brood-xauthority";

/// What a container needs to show its windows on the host.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Display {
    pub mounts: Vec<Mount>,
    /// `NAME=value` pairs.
    pub env: Vec<String>,
    /// Host paths of devices given to the container.
    pub devices: Vec<String>,
    /// The groups of those devices, by number.
    pub groups: Vec<u32>,
    /// What could not be given, each in a line of its own.
    pub notes: Vec<String>,
}

/// What the display is read from: the host's variables, its files, and `xauth`.
pub struct Host<'a> {
    pub env: &'a dyn Fn(&str) -> Option<String>,
    /// Whether `path` exists on the host.
    pub exists: &'a dyn Fn(&Path) -> bool,
    /// The devices under `/dev/dri`, each with its group.
    pub gpu: &'a dyn Fn() -> Vec<(String, u32)>,
    /// Writes a cookie of `display` for any host name into `file`; the error where it cannot.
    pub cookie: &'a dyn Fn(&str, &Path) -> Result<(), String>,
    /// The folder Brood keeps its state in, where the cookie of `workspace` is written; `None`
    /// where the host names none.
    pub state: Option<PathBuf>,
}

fn bind(source: &str, target: &str) -> Mount {
    Mount {
        kind: MountKind::Bind,
        source: Some(source.to_string()),
        target: target.to_string(),
        read_only: false,
        subpath: None,
        tmpfs: Default::default(),
    }
}

/// The display of the host for the Workspace `workspace`. Only a Linux host gives its display.
pub fn of_host(workspace: &str, host: &Host<'_>) -> Result<Display, String> {
    if !cfg!(target_os = "linux") {
        return Err("only a Linux host gives its display to a Workspace".into());
    }
    let mut display = Display::default();
    let set = |name: &str| (host.env)(name).filter(|v| !v.trim().is_empty());

    // Wayland: the socket itself, since its file descriptors cross no relay (§2).
    if let Some(name) = set("WAYLAND_DISPLAY") {
        // A relative runtime folder counts as unset (SEC-home-via-workspace-and-logins §2).
        let runtime = crate::xdg::runtime(host.env);
        let socket = if name.starts_with('/') {
            Some(PathBuf::from(&name))
        } else {
            runtime.map(|runtime| runtime.join(&name))
        };
        match socket {
            None => display
                .notes
                .push("XDG_RUNTIME_DIR names no absolute folder, so no Wayland is given".into()),
            Some(socket) if (host.exists)(&socket) => {
                display
                    .mounts
                    .push(bind(&socket.display().to_string(), WAYLAND_TARGET));
                display
                    .env
                    .push(format!("WAYLAND_DISPLAY={WAYLAND_TARGET}"));
            }
            Some(socket) => display.notes.push(format!(
                "the Wayland socket {} is missing, so no Wayland is given",
                socket.display()
            )),
        }
    }

    // X11: a local display, its sockets, and a cookie for any host name (§3).
    if let Some(name) = set("DISPLAY") {
        if !name.starts_with(':') {
            display.notes.push(format!(
                "DISPLAY {name} is no local display, so no X11 is given"
            ));
        } else if !(host.exists)(Path::new(X11_SOCKETS)) {
            display
                .notes
                .push(format!("{X11_SOCKETS} is missing, so no X11 is given"));
        } else {
            // The cookie lies in the state folder, which a relative home names none of
            // (SEC-home-via-workspace-and-logins §2).
            let Some(state) = &host.state else {
                return Err(
                    "HOME is no absolute path, and XDG_STATE_HOME names none, so brood has \
                            no state folder for the X11 cookie; set HOME to an absolute path"
                        .into(),
                );
            };
            display.mounts.push(bind(X11_SOCKETS, X11_SOCKETS));
            display.env.push(format!("DISPLAY={name}"));
            let file = cookie_file(state, workspace);
            match (host.cookie)(&name, &file) {
                Ok(()) => {
                    display
                        .mounts
                        .push(bind(&file.display().to_string(), XAUTHORITY_TARGET));
                    display.env.push(format!("XAUTHORITY={XAUTHORITY_TARGET}"));
                }
                Err(e) => display
                    .notes
                    .push(format!("no X11 cookie is given, so X11 may refuse: {e}")),
            }
        }
    }
    if display.env.is_empty() {
        return Err("the host has neither a Wayland socket nor a local X11 display to give".into());
    }

    // The GPU, where the host has one (§4).
    for (device, group) in (host.gpu)() {
        display.devices.push(device);
        if !display.groups.contains(&group) {
            display.groups.push(group);
        }
    }
    Ok(display)
}

/// Whether the host has a display to give, or why not, as `of_host` finds it for a start. It writes
/// no cookie and changes nothing.
pub fn offered(env: &dyn Fn(&str) -> Option<String>) -> Result<(), String> {
    let host = Host {
        env,
        exists: &|p: &Path| p.exists(),
        gpu: &Vec::new,
        cookie: &|_, _| Ok(()),
        state: state_dir(env),
    };
    of_host("", &host).map(|_| ())
}

/// Whether the Workspace of `plan` shows its windows on the host's display: as the user asked, or
/// as a local folder's Definition asks (SEC-host-display-only-where-asked §1).
pub fn wanted(plan: &Plan) -> bool {
    plan.request.display || (plan.definition.brood.display && !plan.kind.from_url())
}

/// Gives `spec` the host's `display`: its binds, its variables, its devices with their groups,
/// and the label that records it (SEC-host-display-only-where-asked §2 to §5). Under rootless
/// Podman
/// (`keep_groups`) the user keeps the host's groups in place of their numbers.
pub fn give(spec: &mut ContainerSpec, display: &Display, keep_groups: bool) {
    spec.mounts.extend(display.mounts.iter().cloned());
    spec.env.extend(display.env.iter().cloned());
    spec.devices.extend(display.devices.iter().cloned());
    if !display.devices.is_empty() {
        if keep_groups {
            spec.group_add.push("keep-groups".into());
        } else {
            spec.group_add
                .extend(display.groups.iter().map(u32::to_string));
        }
    }
    crate::labels::give_display(&mut spec.labels);
}

/// The variables the display is read by, and its cookie written by: those of the caller of a
/// start or a rebuild, as its env closure gives them.
const READ: [&str; 5] = [
    "DISPLAY",
    "WAYLAND_DISPLAY",
    "XDG_RUNTIME_DIR",
    "XDG_STATE_HOME",
    "HOME",
];

/// The caller's values of the variables in `READ`.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Vars(Vec<(&'static str, String)>);

impl Vars {
    /// The values `env` gives.
    pub fn of(env: &dyn Fn(&str) -> Option<String>) -> Self {
        Self(
            READ.iter()
                .filter_map(|name| env(name).map(|value| (*name, value)))
                .collect(),
        )
    }

    fn get(&self, name: &str) -> Option<String> {
        self.0
            .iter()
            .find(|(n, _)| *n == name)
            .map(|(_, value)| value.clone())
    }
}

/// Where a start reads the host's display from: the caller's variables and this host's files,
/// those of `brood up` or of the `brood serve` that starts it; in a test, a display of the test's
/// own.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Reader {
    Host(Vars),
    /// The display read, or why the host has none.
    #[cfg(test)]
    Given(Result<Display, String>),
}

impl Reader {
    /// The host's display by the variables `env` gives.
    pub fn of(env: &dyn Fn(&str) -> Option<String>) -> Self {
        Self::Host(Vars::of(env))
    }

    /// The host's display for the Workspace `name`.
    fn read(&self, name: &str) -> Result<Display, CoreError> {
        self.read_by(name, &|p: &Path| p.exists(), &host_gpu, &host_cookie)
    }

    fn read_by(
        &self,
        name: &str,
        exists: &dyn Fn(&Path) -> bool,
        gpu: &dyn Fn() -> Vec<(String, u32)>,
        cookie: &dyn Fn(&str, &Path) -> Result<(), String>,
    ) -> Result<Display, CoreError> {
        match self {
            Self::Host(vars) => {
                let env = |n: &str| vars.get(n);
                let host = Host {
                    env: &env,
                    exists,
                    gpu,
                    cookie,
                    state: state_dir(&env),
                };
                of_host(name, &host).map_err(CoreError::Workspace)
            }
            #[cfg(test)]
            Self::Given(display) => display.clone().map_err(CoreError::Workspace),
        }
    }

    /// The variables its cookie is written again by; none for a display of a test's own.
    fn vars(&self) -> Vars {
        match self {
            Self::Host(vars) => vars.clone(),
            #[cfg(test)]
            Self::Given(_) => Vars::default(),
        }
    }
}

/// The display of one start of a Workspace: read where a new container asks for it, given to
/// that container, and its cookie written again where a container with it starts again.
pub struct Start {
    name: String,
    display: Option<Display>,
    /// The caller's variables, which the cookie is written again by.
    vars: Vars,
}

/// Begins the start of `plan`, which goes on by `step`, before anything is pulled or created.
/// It reads the host's display where a new container asks for it; a container that runs or starts
/// again keeps what it was created with (§5), and one without the display is named with the
/// commands that create it anew. A display the user asked for and the host lacks refuses the
/// start; one a Definition asks for is named as not given, so that a Definition asks it of every
/// host (§6). It names to `progress` what it does not give. A rebuild gives it where the old
/// container `had` it (API-workspace-rebuilt-from-its-definition §5). An existing container
/// `has` the display or not, as its labels say; a new one has neither.
pub fn start(
    plan: &Plan,
    step: &Step,
    had: bool,
    has: Option<bool>,
    progress: Progress<'_>,
) -> Result<Start, CoreError> {
    let wanted = had || wanted(plan);
    let display = if wanted && matches!(step, Step::Create) {
        match plan.display_reader.read(&plan.name) {
            Ok(display) => Some(display),
            Err(e) if plan.request.display => return Err(e),
            Err(e) => {
                progress(Phase::NotApplied(format!(
                    "the host's display, which this host cannot give: {e}"
                )));
                None
            }
        }
    } else {
        None
    };
    if plan.kind.from_url() && !wanted && plan.definition.brood.display {
        progress(Phase::NotApplied(
            "customizations.brood.display of a Git URL's definition, which shows its windows \
             only with --display"
                .into(),
        ));
    }
    if wanted && has == Some(false) {
        progress(Phase::NotApplied(format!(
            "the display, which a container gets only when it is created; {}",
            crate::workspace::anew(plan, " --display")
        )));
    }
    for note in display.iter().flat_map(|d| d.notes.iter()) {
        progress(Phase::NotApplied(note.clone()));
    }
    Ok(Start {
        name: plan.name.clone(),
        display,
        vars: plan.display_reader.vars(),
    })
}

impl Start {
    /// Writes the X11 cookie of a container with the display again as it starts again, since a
    /// login of the host makes a new one (§3). It writes only where the host has a local display
    /// and the Workspace's cookie file exists; nothing fails where it cannot. The file alone
    /// decides, since a start need not ask for the display again. One that a removal past Brood
    /// left behind gets a new cookie too, in a file no container mounts.
    pub fn refresh(&self) {
        self.refresh_with(&host_cookie);
    }

    fn refresh_with(&self, cookie: &dyn Fn(&str, &Path) -> Result<(), String>) {
        let env = |n: &str| self.vars.get(n);
        let Some(state) = state_dir(&env) else {
            return;
        };
        let file = cookie_file(&state, &self.name);
        if let Some(display) = env("DISPLAY").filter(|d| d.starts_with(':'))
            && file.exists()
        {
            let _ = cookie(&display, &file);
        }
    }

    /// Whether the host's display was read for a new container.
    pub fn is_given(&self) -> bool {
        self.display.is_some()
    }

    /// Gives the display read to `spec` of the new container, where one was read. Under a rootless
    /// engine, the host's sockets and cookie belong to the Workspace's user only where it took the
    /// host's IDs, which `spec.userns` records; otherwise this is named to `progress` (§7).
    pub async fn give<B: Backend>(
        &self,
        backend: &B,
        spec: &mut ContainerSpec,
        progress: Progress<'_>,
    ) -> Result<(), CoreError> {
        let Some(display) = &self.display else {
            return Ok(());
        };
        let keep_groups = backend.keep_id().await?;
        give(spec, display, keep_groups);
        if spec.userns.is_none() && backend.rootless().await? {
            progress(Phase::NotApplied(
                "the display for a user that is not the host's here: the host's sockets \
                 and its X11 cookie can refuse it, as a Git URL's Workspace in a volume \
                 under a rootless engine has"
                    .into(),
            ));
        }
        Ok(())
    }
}

/// Removes the X11 cookie of the Workspace `name`, which goes with its container (§3), from
/// Brood's state folder `state`, where there is one.
pub(crate) fn forget_in(state: Option<&Path>, name: &str) {
    if let Some(state) = state {
        let _ = std::fs::remove_file(cookie_file(state, name));
    }
}

/// The devices under `/dev/dri` of this host, each with its group.
pub fn host_gpu() -> Vec<(String, u32)> {
    use std::os::unix::fs::MetadataExt;
    let Ok(entries) = std::fs::read_dir("/dev/dri") else {
        return Vec::new();
    };
    let mut devices: Vec<(String, u32)> = entries
        .filter_map(Result::ok)
        .filter(|e| e.file_type().is_ok_and(|t| !t.is_dir()))
        .filter_map(|e| {
            let gid = e.metadata().ok()?.gid();
            Some((e.path().display().to_string(), gid))
        })
        .collect();
    devices.sort();
    devices
}

/// Writes a cookie of `display` for any host name into `file`, as `xauth nlist` lists it with
/// its family set to `ffff`, and `xauth nmerge` reads it.
pub fn host_cookie(display: &str, file: &Path) -> Result<(), String> {
    use std::io::Write;
    use std::process::{Command, Stdio};
    let listed = Command::new("xauth")
        .args(["nlist", display])
        .output()
        .map_err(|e| format!("xauth did not run: {e}"))?;
    if !listed.status.success() || listed.stdout.is_empty() {
        return Err(format!("xauth names no cookie of {display}"));
    }
    let any_host: String = String::from_utf8_lossy(&listed.stdout)
        .lines()
        .filter(|l| l.len() > 4)
        .map(|l| format!("ffff{}\n", &l[4..]))
        .collect();
    if let Some(parent) = file.parent() {
        std::fs::create_dir_all(parent).map_err(|e| e.to_string())?;
    }
    // `xauth` writes a file of its own beside it; its bytes then go into `file` in place, so that
    // a container that binds `file` sees the new cookie.
    let fresh = file.with_extension("new");
    let _ = std::fs::remove_file(&fresh);
    let mut merge = Command::new("xauth")
        .arg("-f")
        .arg(&fresh)
        .args(["nmerge", "-"])
        .stdin(Stdio::piped())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|e| format!("xauth did not run: {e}"))?;
    merge
        .stdin
        .take()
        .ok_or("xauth took no input")?
        .write_all(any_host.as_bytes())
        .map_err(|e| e.to_string())?;
    let merged = merge.wait().map_err(|e| e.to_string())?;
    if !merged.success() {
        return Err("xauth did not write the cookie".into());
    }
    let cookie = std::fs::read(&fresh).map_err(|e| e.to_string())?;
    let _ = std::fs::remove_file(&fresh);
    // Readable by its owner alone, and written over in place.
    {
        use std::os::unix::fs::OpenOptionsExt;
        let mut kept = std::fs::OpenOptions::new()
            .create(true)
            .write(true)
            .truncate(true)
            .mode(0o600)
            .open(file)
            .map_err(|e| e.to_string())?;
        kept.write_all(&cookie).map_err(|e| e.to_string())?;
    }
    Ok(())
}

/// The file of the X11 cookie of the Workspace `name` in the state folder.
pub fn cookie_file(state: &Path, name: &str) -> PathBuf {
    state.join("display").join(format!("{name}.xauth"))
}

/// The folder Brood keeps its state in: `$XDG_STATE_HOME/brood`, else `~/.local/state/brood`;
/// `None` where neither names an absolute folder (SEC-home-via-workspace-and-logins §2).
pub fn state_dir(env: &dyn Fn(&str) -> Option<String>) -> Option<PathBuf> {
    crate::xdg::state(env).map(|state| state.join("brood"))
}

#[cfg(all(test, target_os = "linux"))]
mod tests {
    //! Verifies: SEC-host-display-only-where-asked G-28
    use super::*;

    fn host_with<'a>(
        env: &'a dyn Fn(&str) -> Option<String>,
        exists: &'a dyn Fn(&Path) -> bool,
        gpu: &'a dyn Fn() -> Vec<(String, u32)>,
        cookie: &'a dyn Fn(&str, &Path) -> Result<(), String>,
    ) -> Host<'a> {
        Host {
            env,
            exists,
            gpu,
            cookie,
            state: Some(PathBuf::from("/home/me/.local/state/brood")),
        }
    }

    #[test]
    fn wayland_x11_with_its_cookie_and_the_gpu_are_given() {
        let env = |name: &str| match name {
            "WAYLAND_DISPLAY" => Some("wayland-0".into()),
            "XDG_RUNTIME_DIR" => Some("/run/user/1000".into()),
            "DISPLAY" => Some(":0".into()),
            _ => None,
        };
        let exists = |_: &Path| true;
        let gpu = || {
            vec![
                ("/dev/dri/card0".to_string(), 44),
                ("/dev/dri/renderD128".to_string(), 105),
            ]
        };
        let cookie = |display: &str, file: &Path| {
            assert_eq!(display, ":0");
            assert_eq!(
                file,
                Path::new("/home/me/.local/state/brood/display/alpha.xauth")
            );
            Ok(())
        };
        let display = of_host("alpha", &host_with(&env, &exists, &gpu, &cookie)).unwrap();
        let binds: Vec<(&str, &str)> = display
            .mounts
            .iter()
            .map(|m| (m.source.as_deref().unwrap(), m.target.as_str()))
            .collect();
        assert_eq!(
            binds,
            [
                ("/run/user/1000/wayland-0", WAYLAND_TARGET),
                (X11_SOCKETS, X11_SOCKETS),
                (
                    "/home/me/.local/state/brood/display/alpha.xauth",
                    XAUTHORITY_TARGET
                ),
            ]
        );
        assert_eq!(
            display.env,
            [
                format!("WAYLAND_DISPLAY={WAYLAND_TARGET}"),
                "DISPLAY=:0".to_string(),
                format!("XAUTHORITY={XAUTHORITY_TARGET}"),
            ]
        );
        assert_eq!(display.devices, ["/dev/dri/card0", "/dev/dri/renderD128"]);
        assert_eq!(display.groups, [44, 105]);
        assert!(display.notes.is_empty());
    }

    #[test]
    fn a_remote_display_or_a_missing_xauth_is_named_and_nothing_is_refused_by_name() {
        let env = |name: &str| match name {
            "DISPLAY" => Some(":1".into()),
            _ => None,
        };
        let exists = |_: &Path| true;
        let no_gpu = Vec::new;
        let no_xauth = |_: &str, _: &Path| Err("xauth did not run".to_string());
        let display = of_host("alpha", &host_with(&env, &exists, &no_gpu, &no_xauth)).unwrap();
        assert_eq!(display.env, ["DISPLAY=:1"]);
        assert!(
            display.notes[0].contains("no X11 cookie"),
            "{:?}",
            display.notes
        );

        let remote = |name: &str| (name == "DISPLAY").then(|| "otherhost:0".to_string());
        let ok = |_: &str, _: &Path| Ok(());
        let error = of_host("alpha", &host_with(&remote, &exists, &no_gpu, &ok)).unwrap_err();
        assert!(error.contains("neither"), "{error}");
        let none = |_: &str| None;
        assert!(of_host("alpha", &host_with(&none, &exists, &no_gpu, &ok)).is_err());
    }

    /// The one start of a container with the display that asks for none is the web UI's and a
    /// plain `brood up`.
    #[test]
    fn a_start_again_writes_the_cookie_of_a_workspace_that_has_one_and_of_no_other() {
        let state = std::env::temp_dir().join(format!("brood-cookie-{}", std::process::id()));
        let file = cookie_file(&state.join("brood"), "alpha");
        std::fs::create_dir_all(file.parent().unwrap()).unwrap();
        std::fs::write(&file, "old").unwrap();
        let home = state.display().to_string();
        let env = |n: &str| match n {
            "XDG_STATE_HOME" => Some(home.clone()),
            "DISPLAY" => Some(":0".into()),
            _ => None,
        };
        let cookie = |display: &str, file: &Path| {
            std::fs::write(file, format!("new of {display}")).map_err(|e| e.to_string())
        };
        for name in ["alpha", "beta"] {
            let start = Start {
                name: name.into(),
                display: None,
                vars: Reader::of(&env).vars(),
            };
            start.refresh_with(&cookie);
        }
        assert_eq!(std::fs::read_to_string(&file).unwrap(), "new of :0");
        assert!(!cookie_file(&state.join("brood"), "beta").exists());
        let _ = std::fs::remove_dir_all(&state);
    }

    /// A cookie writer that writes only below `state` and records each file it is asked to
    /// write, so that a test sees a file in any other folder without writing it there.
    fn cookie_below<'a>(
        state: &'a Path,
        asked: &'a std::cell::RefCell<Vec<PathBuf>>,
    ) -> impl Fn(&str, &Path) -> Result<(), String> + 'a {
        move |display: &str, file: &Path| {
            asked.borrow_mut().push(file.to_path_buf());
            if !file.starts_with(state) {
                return Err(format!(
                    "{} is not below {}",
                    file.display(),
                    state.display()
                ));
            }
            std::fs::create_dir_all(file.parent().unwrap()).map_err(|e| e.to_string())?;
            std::fs::write(file, format!("new of {display}")).map_err(|e| e.to_string())
        }
    }

    #[test]
    fn a_start_writes_the_cookie_in_the_state_folder_of_the_callers_variables() {
        let state =
            std::env::temp_dir().join(format!("brood-cookie-caller-{}", std::process::id()));
        let name = format!("caller-{}", std::process::id());
        let home = state.display().to_string();
        let env = |n: &str| match n {
            "XDG_STATE_HOME" => Some(home.clone()),
            "DISPLAY" => Some(":0".into()),
            _ => None,
        };
        let asked = std::cell::RefCell::new(Vec::new());
        let cookie = cookie_below(&state, &asked);
        let display = Reader::of(&env)
            .read_by(&name, &|_| true, &Vec::new, &cookie)
            .unwrap();
        let file = cookie_file(&state.join("brood"), &name);
        assert!(
            display.env.iter().any(|e| e.starts_with("XAUTHORITY=")),
            "{display:?}"
        );
        assert_eq!(*asked.borrow(), std::slice::from_ref(&file));
        assert_eq!(std::fs::read_to_string(&file).unwrap(), "new of :0");
        let _ = std::fs::remove_dir_all(&state);
    }

    #[test]
    fn a_start_again_writes_the_cookie_in_the_state_folder_of_the_callers_variables() {
        let state = std::env::temp_dir().join(format!("brood-cookie-again-{}", std::process::id()));
        let name = format!("again-{}", std::process::id());
        let file = cookie_file(&state.join("brood"), &name);
        std::fs::create_dir_all(file.parent().unwrap()).unwrap();
        std::fs::write(&file, "old").unwrap();
        let home = state.display().to_string();
        let env = |n: &str| match n {
            "XDG_STATE_HOME" => Some(home.clone()),
            "DISPLAY" => Some(":0".into()),
            name => crate::workspace::tests::no_env(name),
        };
        let source =
            crate::workspace::tests::folder("display-again", &name, r#"{ "image": "debian" }"#);
        let plan = crate::workspace::plan(&source, &env).unwrap();
        let start = start(
            &plan,
            &Step::Start(Default::default()),
            false,
            Some(true),
            &|_| {},
        )
        .unwrap();
        let asked = std::cell::RefCell::new(Vec::new());
        start.refresh_with(&cookie_below(&state, &asked));
        assert_eq!(*asked.borrow(), std::slice::from_ref(&file));
        assert_eq!(std::fs::read_to_string(&file).unwrap(), "new of :0");
        let _ = std::fs::remove_dir_all(&state);
    }

    #[test]
    fn the_state_folder_follows_xdg_state_home_or_the_home() {
        let xdg = |n: &str| (n == "XDG_STATE_HOME").then(|| "/s".to_string());
        assert_eq!(state_dir(&xdg), Some(PathBuf::from("/s/brood")));
        let home = |n: &str| (n == "HOME").then(|| "/home/me".to_string());
        assert_eq!(
            state_dir(&home),
            Some(PathBuf::from("/home/me/.local/state/brood"))
        );
    }

    #[test]
    fn a_relative_home_names_no_state_folder_and_x11_is_refused_by_name() {
        //! Verifies: SEC-home-via-workspace-and-logins
        // (HOME, XDG_STATE_HOME): neither names an absolute folder.
        for (home, state) in [("relative", None), ("", None), ("relative", Some("state"))] {
            let env = |n: &str| match n {
                "HOME" => Some(home.to_string()),
                "XDG_STATE_HOME" => state.map(String::from),
                "DISPLAY" => Some(":0".into()),
                _ => None,
            };
            assert_eq!(state_dir(&env), None, "{home:?} {state:?}");
            let mut host = host_with(&env, &|_| true, &Vec::new, &|_, _| Ok(()));
            host.state = state_dir(&env);
            let error = of_host("alpha", &host).unwrap_err();
            assert!(error.contains("HOME is no absolute path"), "{error}");
        }
    }

    #[test]
    fn a_relative_runtime_folder_gives_no_wayland() {
        //! Verifies: SEC-home-via-workspace-and-logins
        for runtime in [Some("run/user/1000"), None] {
            let env = |n: &str| match n {
                "WAYLAND_DISPLAY" => Some("wayland-0".into()),
                "XDG_RUNTIME_DIR" => runtime.map(String::from),
                _ => None,
            };
            let host = host_with(&env, &|_| true, &Vec::new, &|_, _| Ok(()));
            let error = of_host("alpha", &host).unwrap_err();
            assert!(
                error.contains("neither a Wayland socket"),
                "{runtime:?}: {error}"
            );
        }
    }
}
