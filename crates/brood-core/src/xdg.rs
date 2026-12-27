//! The host's folders that Brood finds from `HOME` and the XDG variables, each by one rule: a
//! variable names a folder only where it names an absolute path, and a relative or empty one counts
//! as unset (SEC-host-paths-as-kernel-resolves §2). Every module of `brood-core`, `brood-api`, and
//! `brood-cli` finds these folders here.

use std::path::PathBuf;

/// The folder the variable `name` of `env` names, where it names an absolute path.
fn absolute(env: &dyn Fn(&str) -> Option<String>, name: &str) -> Option<PathBuf> {
    env(name).filter(|v| v.starts_with('/')).map(PathBuf::from)
}

/// The folder an XDG variable `name` names, else `default` below the home.
fn below_home(env: &dyn Fn(&str) -> Option<String>, name: &str, default: &str) -> Option<PathBuf> {
    absolute(env, name).or_else(|| home(env).map(|home| home.join(default)))
}

/// The home, where `HOME` names an absolute path.
pub fn home(env: &dyn Fn(&str) -> Option<String>) -> Option<PathBuf> {
    absolute(env, "HOME")
}

/// `$XDG_CONFIG_HOME`, else `~/.config`.
pub fn config(env: &dyn Fn(&str) -> Option<String>) -> Option<PathBuf> {
    below_home(env, "XDG_CONFIG_HOME", ".config")
}

/// `$XDG_CACHE_HOME`, else `~/.cache`.
pub fn cache(env: &dyn Fn(&str) -> Option<String>) -> Option<PathBuf> {
    below_home(env, "XDG_CACHE_HOME", ".cache")
}

/// `$XDG_DATA_HOME`, else `~/.local/share`.
pub fn data(env: &dyn Fn(&str) -> Option<String>) -> Option<PathBuf> {
    below_home(env, "XDG_DATA_HOME", ".local/share")
}

/// `$XDG_STATE_HOME`, else `~/.local/state`.
pub fn state(env: &dyn Fn(&str) -> Option<String>) -> Option<PathBuf> {
    below_home(env, "XDG_STATE_HOME", ".local/state")
}

/// `$XDG_RUNTIME_DIR`, which has no default.
pub fn runtime(env: &dyn Fn(&str) -> Option<String>) -> Option<PathBuf> {
    absolute(env, "XDG_RUNTIME_DIR")
}

/// Why the host has no folder of the kind the XDG variable `name` names, or no home where `name`
/// is `HOME`: the words a refusal names it by.
pub fn missing(name: &str) -> String {
    if name == "HOME" {
        return "HOME names no absolute folder".into();
    }
    format!("neither {name} nor HOME names an absolute folder")
}

#[cfg(test)]
mod tests {
    //! Verifies: SEC-host-paths-as-kernel-resolves
    use super::*;

    type Finder = fn(&dyn Fn(&str) -> Option<String>) -> Option<PathBuf>;

    /// Each folder, its variable, and its default below the home.
    const FOLDERS: &[(&str, Finder, &str)] = &[
        ("XDG_CONFIG_HOME", config, ".config"),
        ("XDG_CACHE_HOME", cache, ".cache"),
        ("XDG_DATA_HOME", data, ".local/share"),
        ("XDG_STATE_HOME", state, ".local/state"),
    ];

    fn found(finder: Finder, vars: &[(&str, &str)]) -> Option<PathBuf> {
        let env = |name: &str| {
            vars.iter()
                .find(|(n, _)| *n == name)
                .map(|(_, v)| v.to_string())
        };
        finder(&env)
    }

    #[test]
    fn a_relative_or_empty_variable_names_no_folder() {
        for (variable, finder, default) in FOLDERS {
            let below = |home: &str| Some(PathBuf::from(home).join(default));
            // (HOME, the variable, the folder found)
            let cases: &[(Option<&str>, Option<&str>, Option<PathBuf>)] = &[
                (Some("/h"), Some("/x"), Some("/x".into())),
                (Some("/h"), None, below("/h")),
                (Some("/h"), Some(""), below("/h")),
                (Some("/h"), Some("relative"), below("/h")),
                (None, Some("/x"), Some("/x".into())),
                (None, None, None),
                (Some(""), None, None),
                (Some("relative"), None, None),
                (Some("relative"), Some("relative"), None),
                (Some("relative"), Some(""), None),
            ];
            for (home, value, want) in cases {
                let vars: Vec<(&str, &str)> = [home.map(|h| ("HOME", h))]
                    .into_iter()
                    .chain([value.map(|v| (*variable, v))])
                    .flatten()
                    .collect();
                assert_eq!(&found(*finder, &vars), want, "{variable}: {vars:?}");
            }
        }
        for (home, want) in [
            (Some("/h"), Some(PathBuf::from("/h"))),
            (None, None),
            (Some(""), None),
            (Some("relative"), None),
            (Some("./h"), None),
        ] {
            let vars: Vec<_> = home.map(|h| ("HOME", h)).into_iter().collect();
            assert_eq!(found(super::home, &vars), want, "{vars:?}");
        }
        for (dir, want) in [
            (Some("/run/user/1"), Some(PathBuf::from("/run/user/1"))),
            (None, None),
            (Some(""), None),
            (Some("run"), None),
        ] {
            let vars: Vec<_> = [("HOME", "/h")]
                .into_iter()
                .chain(dir.map(|d| ("XDG_RUNTIME_DIR", d)))
                .collect();
            assert_eq!(found(runtime, &vars), want, "{vars:?}");
        }
    }

    #[test]
    fn a_missing_home_is_named_once() {
        assert_eq!(missing("HOME"), "HOME names no absolute folder");
        assert_eq!(
            missing("XDG_STATE_HOME"),
            "neither XDG_STATE_HOME nor HOME names an absolute folder"
        );
    }
}
