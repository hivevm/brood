//! The host's display for a Workspace that asks for it: its Wayland socket, its X11 sockets with
//! a cookie for any host name, and its GPU (SEC-host-display-for-workspace §2, §3, §4).

use std::path::{Path, PathBuf};

use crate::{Mount, MountKind};

/// Where the host's Wayland socket lies in the container; `WAYLAND_DISPLAY` names it by its path.
pub const WAYLAND_TARGET: &str = "/tmp/brood-wayland-0";
/// Where the host's X11 sockets lie, on the host and in the container.
pub const X11_SOCKETS: &str = "/tmp/.X11-unix";
/// Where the X11 cookie lies in the container.
pub const XAUTHORITY_TARGET: &str = "/tmp/brood-xauthority";
/// The label of a container given the host's display (§5).
pub const DISPLAY_LABEL: &str = "brood.display";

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
    /// The folder Brood keeps its state in, where the cookie of `workspace` is written.
    pub state: PathBuf,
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
        let runtime = set("XDG_RUNTIME_DIR");
        let socket = if name.starts_with('/') {
            PathBuf::from(&name)
        } else {
            PathBuf::from(runtime.unwrap_or_default()).join(&name)
        };
        if (host.exists)(&socket) {
            display
                .mounts
                .push(bind(&socket.display().to_string(), WAYLAND_TARGET));
            display
                .env
                .push(format!("WAYLAND_DISPLAY={WAYLAND_TARGET}"));
        } else {
            display.notes.push(format!(
                "the Wayland socket {} is missing, so no Wayland is given",
                socket.display()
            ));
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
            display.mounts.push(bind(X11_SOCKETS, X11_SOCKETS));
            display.env.push(format!("DISPLAY={name}"));
            let file = cookie_file(&host.state, workspace);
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

/// The folder Brood keeps its state in: `$XDG_STATE_HOME/brood`, else `~/.local/state/brood`.
pub fn state_dir(env: &dyn Fn(&str) -> Option<String>) -> PathBuf {
    match env("XDG_STATE_HOME").filter(|v| v.starts_with('/')) {
        Some(state) => PathBuf::from(state).join("brood"),
        None => PathBuf::from(env("HOME").unwrap_or_default()).join(".local/state/brood"),
    }
}

#[cfg(all(test, target_os = "linux"))]
mod tests {
    //! Verifies: SEC-host-display-for-workspace G-26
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
            state: PathBuf::from("/home/me/.local/state/brood"),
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

    #[test]
    fn the_state_folder_follows_xdg_state_home_or_the_home() {
        let xdg = |n: &str| (n == "XDG_STATE_HOME").then(|| "/s".to_string());
        assert_eq!(state_dir(&xdg), PathBuf::from("/s/brood"));
        let home = |n: &str| (n == "HOME").then(|| "/home/me".to_string());
        assert_eq!(
            state_dir(&home),
            PathBuf::from("/home/me/.local/state/brood")
        );
    }
}
