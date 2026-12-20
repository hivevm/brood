//! The choice of a Workspace's logins, and the profiles Brood keeps for it: folders of the host,
//! each with a login of Claude Code and of `gh` (SEC-logins-chosen-per-program). No function here
//! reads a login; it looks for its file alone (§10).

use std::fmt;
use std::os::unix::fs::DirBuilderExt;
use std::path::PathBuf;

use crate::claude::Login;
use crate::{Backend, CoreError};

/// The label with the choice a container was created with (§5).
pub const LOGINS_LABEL: &str = "brood.logins";

/// Where the logins of a new Workspace come from (§2).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub enum Source {
    /// The host's own.
    #[default]
    Host,
    None,
    /// Those of the profile of this name.
    Profile(String),
}

/// Which logins a new Workspace gets: those of both programs from `source`, or that of `only` one
/// (§2).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Logins {
    pub source: Source,
    /// Never set where the source is `None`.
    pub only: Option<Login>,
}

impl Logins {
    pub const HOST: Self = Self {
        source: Source::Host,
        only: None,
    };
    pub const NONE: Self = Self {
        source: Source::None,
        only: None,
    };

    /// The choice `text` names: `host`, `none`, or a profile's name, which need not exist yet. The
    /// host and a profile may be followed by `:claude` or `:gh`.
    pub fn parse(text: &str) -> Result<Self, CoreError> {
        let (source, only) = match text.split_once(':') {
            Some((source, program)) => {
                let login = Login::ALL
                    .into_iter()
                    .find(|login| login.key() == program)
                    .filter(|_| source != "none");
                let refused = || {
                    CoreError::Workspace(format!(
                        "'{text}' is no choice of logins: only host or a profile's name takes \
                         :claude or :gh"
                    ))
                };
                (source, Some(login.ok_or_else(refused)?))
            }
            None => (text, None),
        };
        let source = match source {
            "host" => Source::Host,
            "none" => Source::None,
            name => check_name(name).map(|()| Source::Profile(name.into()))?,
        };
        Ok(Self { source, only })
    }

    /// Whether the Workspace gets `login`, from wherever.
    pub fn gives(&self, login: Login) -> bool {
        self.source != Source::None && self.only.is_none_or(|only| only == login)
    }

    /// The profile the choice names.
    pub fn profile(&self) -> Option<&str> {
        match &self.source {
            Source::Profile(name) => Some(name),
            _ => None,
        }
    }
}

impl fmt::Display for Logins {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match &self.source {
            Source::Host => "host",
            Source::None => "none",
            Source::Profile(name) => name,
        })?;
        self.only
            .map_or(Ok(()), |login| write!(f, ":{}", login.key()))
    }
}

/// A profile, and which of its two folders hold a login.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Profile {
    pub name: String,
    pub claude: bool,
    pub gh: bool,
}

/// Refuses a name outside 1 to 32 characters of `a-z`, `0-9`, and `-` that start with a letter, and
/// the two names of a choice (§6). It becomes a folder's name.
fn check_name(name: &str) -> Result<(), CoreError> {
    let plain = |c: char| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-';
    if (1..=32).contains(&name.len())
        && name.starts_with(|c: char| c.is_ascii_lowercase())
        && name.chars().all(plain)
        && !matches!(name, "host" | "none")
    {
        Ok(())
    } else {
        Err(CoreError::Workspace(format!(
            "'{name}' is no name of a login profile: it takes 1 to 32 characters of a-z, 0-9, and \
             -, starts with a letter, and is neither host nor none"
        )))
    }
}

/// The folder of all profiles: `brood/logins` under `$XDG_CONFIG_HOME`, else under `~/.config`
/// (§6); `None` where the host names neither.
pub fn root(env: &dyn Fn(&str) -> Option<String>) -> Option<PathBuf> {
    crate::settings::folder(env).map(|brood| brood.join("logins"))
}

fn root_or_refusal(env: &dyn Fn(&str) -> Option<String>) -> Result<PathBuf, CoreError> {
    root(env).ok_or_else(|| {
        CoreError::Workspace(
            "the host names no folder for login profiles: neither XDG_CONFIG_HOME nor HOME is set"
                .into(),
        )
    })
}

/// The folder of the profile `name`; refused by its name where there is none (§6).
pub(crate) fn folder(
    env: &dyn Fn(&str) -> Option<String>,
    name: &str,
) -> Result<PathBuf, CoreError> {
    check_name(name)?;
    let folder = root_or_refusal(env)?.join(name);
    if folder.is_dir() {
        Ok(folder)
    } else {
        Err(CoreError::Workspace(format!(
            "no login profile is named '{name}'; `brood logins` lists them, and \
             `brood logins add {name}` makes it"
        )))
    }
}

/// The profile `name` as it is now.
pub(crate) fn read(env: &dyn Fn(&str) -> Option<String>, name: &str) -> Result<Profile, CoreError> {
    let folder = folder(env, name)?;
    let has = |login: Login| folder.join(login.key()).join(login.file()).is_file();
    Ok(Profile {
        name: name.into(),
        claude: has(Login::Claude),
        gh: has(Login::Gh),
    })
}

/// Every profile, by its name.
pub fn list(env: &dyn Fn(&str) -> Option<String>) -> Result<Vec<Profile>, CoreError> {
    let Some(root) = root(env) else {
        return Ok(Vec::new());
    };
    let entries = match std::fs::read_dir(&root) {
        Ok(entries) => entries,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(Vec::new()),
        Err(e) => return Err(CoreError::Io(e)),
    };
    let mut profiles: Vec<Profile> = entries
        .flatten()
        .filter_map(|entry| read(env, entry.file_name().to_str()?).ok())
        .collect();
    profiles.sort_by(|a, b| a.name.cmp(&b.name));
    Ok(profiles)
}

/// Makes the profile `name` with its two empty folders, for the user alone (§6).
pub fn make(env: &dyn Fn(&str) -> Option<String>, name: &str) -> Result<(), CoreError> {
    check_name(name)?;
    let folder = root_or_refusal(env)?.join(name);
    let mut private = std::fs::DirBuilder::new();
    private.recursive(true).mode(0o700);
    private
        .create(folder.parent().expect("a profile lies in a folder"))
        .map_err(CoreError::Io)?;
    private.recursive(false);
    match private.create(&folder) {
        Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => {
            return Err(CoreError::Workspace(format!(
                "a login profile is named '{name}' already"
            )));
        }
        made => made.map_err(CoreError::Io)?,
    }
    for login in Login::ALL {
        private
            .create(folder.join(login.key()))
            .map_err(CoreError::Io)?;
    }
    Ok(())
}

/// Removes the profile `name` with its logins. Refused where a container, running or not, names it
/// (§11), and where a setting does, which a later start reads: `logins.default`, or an entry of
/// `logins.trusted`.
pub async fn remove<B: Backend>(
    backend: &B,
    env: &(dyn Fn(&str) -> Option<String> + Sync),
    name: &str,
) -> Result<(), CoreError> {
    let folder = folder(env, name)?;
    let kept = crate::settings::Kept::read(env).map_err(|e| CoreError::Workspace(e.to_string()))?;
    if kept.logins().profile() == Some(name) {
        return Err(CoreError::Workspace(format!(
            "the setting {} names the login profile '{name}'; change it first",
            crate::settings::LOGINS_DEFAULT
        )));
    }
    if let Some(entry) = kept
        .trusted()
        .into_iter()
        .find(|t| t.logins.profile() == Some(name))
    {
        return Err(CoreError::Workspace(format!(
            "the trusted source {} names the login profile '{name}'; `brood logins untrust` takes \
             it off the list",
            entry.source
        )));
    }
    let mut users: Vec<String> = backend
        .list(LOGINS_LABEL)
        .await?
        .into_iter()
        .filter(|c| {
            let label = c.labels.get(LOGINS_LABEL);
            label.is_some_and(|l| Logins::parse(l).is_ok_and(|l| l.profile() == Some(name)))
        })
        .map(|c| {
            let workspace = c.labels.get(crate::workspace::NAME_LABEL);
            workspace.unwrap_or(&c.id).clone()
        })
        .collect();
    if !users.is_empty() {
        users.sort();
        return Err(CoreError::Workspace(format!(
            "the login profile '{name}' is in use by {}; `brood rm` removes a Workspace",
            users.join(", ")
        )));
    }
    std::fs::remove_dir_all(&folder).map_err(|e| {
        CoreError::Workspace(format!("{} cannot be removed whole: {e}", folder.display()))
    })
}

#[cfg(test)]
mod tests {
    //! Verifies: SEC-logins-chosen-per-program
    use super::*;
    use crate::ContainerSummary;
    use crate::fake::FakeBackend;
    use std::collections::HashMap;
    use std::os::unix::fs::PermissionsExt;
    use std::path::Path;

    /// A home of the test's own, as the environment that names it.
    fn home(case: &str) -> (PathBuf, impl Fn(&str) -> Option<String> + Sync) {
        let home = std::env::temp_dir().join(format!("brood-prof-{case}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&home);
        std::fs::create_dir_all(&home).unwrap();
        let text = home.display().to_string();
        (home, move |name: &str| {
            (name == "HOME").then(|| text.clone())
        })
    }

    #[test]
    fn a_choice_is_host_none_or_a_profiles_name() {
        assert_eq!(Logins::parse("host").unwrap(), Logins::HOST);
        assert_eq!(Logins::parse("none").unwrap(), Logins::NONE);
        let longest = "a".repeat(32);
        for name in ["work", "a", "a-1", longest.as_str()] {
            let source = Source::Profile(name.into());
            assert_eq!(Logins::parse(name).unwrap(), Logins { source, only: None });
            assert_eq!(Logins::parse(name).unwrap().to_string(), name);
        }
        for (text, only) in [("host:gh", Login::Gh), ("work:claude", Login::Claude)] {
            let logins = Logins::parse(text).unwrap();
            assert_eq!((logins.only, logins.to_string()), (Some(only), text.into()));
            assert!(Login::ALL.iter().all(|l| logins.gives(*l) == (*l == only)));
        }
        assert!(!Logins::NONE.gives(Login::Gh) && Logins::HOST.gives(Login::Gh));
        for text in ["none:gh", "host:", "host:npm", "host:gh:claude", ":gh"] {
            Logins::parse(text).unwrap_err();
        }
        let too_long = "a".repeat(33);
        for name in [
            "", "1a", "-a", "Work", "a_b", "a/b", "..", "a.b", "ä", &too_long,
        ] {
            let error = Logins::parse(name).unwrap_err().to_string();
            assert!(error.contains("no name of a login profile"), "{error}");
        }
    }

    #[tokio::test]
    async fn a_profile_is_made_for_its_user_alone_listed_and_removed() {
        let (home, env) = home("make");
        assert_eq!(list(&env).unwrap(), []);
        assert!(!home.join(".config").exists(), "a list makes nothing");
        make(&env, "work").unwrap();
        make(&env, "a-first").unwrap();
        let work = home.join(".config/brood/logins/work");
        let mode = |p: &Path| std::fs::metadata(p).unwrap().permissions().mode() & 0o777;
        for path in [&work, &work.join("claude"), &work.join("gh")] {
            assert_eq!(mode(path), 0o700, "{}", path.display());
        }
        let error = make(&env, "work").unwrap_err().to_string();
        assert!(error.contains("'work' already"), "{error}");
        // A login is told by its file alone, which nothing reads: this one cannot be.
        let file = work.join("claude/.credentials.json");
        std::fs::write(&file, "secret").unwrap();
        std::fs::set_permissions(&file, std::fs::Permissions::from_mode(0o000)).unwrap();
        let profile = |name: &str, claude| Profile {
            name: name.into(),
            claude,
            gh: false,
        };
        assert_eq!(
            list(&env).unwrap(),
            [profile("a-first", false), profile("work", true)]
        );
        remove(&FakeBackend::default(), &env, "work").await.unwrap();
        assert!(!work.exists());
        let error = remove(&FakeBackend::default(), &env, "work").await;
        let error = error.unwrap_err().to_string();
        assert!(
            error.contains("no login profile is named 'work'"),
            "{error}"
        );
        let _ = std::fs::remove_dir_all(&home);
    }

    #[tokio::test]
    async fn a_profile_a_container_or_the_default_names_is_not_removed() {
        let (home, env) = home("used");
        make(&env, "work").unwrap();
        make(&env, "other").unwrap();
        let backend = FakeBackend {
            containers: vec![ContainerSummary {
                id: "1".into(),
                labels: HashMap::from([
                    (LOGINS_LABEL.to_string(), "work".to_string()),
                    (crate::workspace::NAME_LABEL.into(), "alpha".into()),
                ]),
                state: "exited".into(),
            }]
            .into(),
            ..Default::default()
        };
        let error = remove(&backend, &env, "work").await.unwrap_err();
        assert!(error.to_string().contains("in use by alpha"), "{error}");
        let default = [(
            crate::settings::LOGINS_DEFAULT.to_string(),
            Some("other".into()),
        )];
        crate::settings::change(&env, &default).unwrap();
        let error = remove(&backend, &env, "other").await.unwrap_err();
        assert!(error.to_string().contains("logins.default"), "{error}");
        // Verifies: SEC-logins-chosen-per-program
        crate::settings::change(&env, &[(crate::settings::LOGINS_DEFAULT.into(), None)]).unwrap();
        let work = Logins::parse("work").unwrap();
        crate::settings::trust(&env, "github.com/hivevm/*", Some(&work)).unwrap();
        let error = remove(&backend, &env, "work").await.unwrap_err();
        assert!(error.to_string().contains("github.com/hivevm/*"), "{error}");
        assert_eq!(list(&env).unwrap().len(), 2);
        let _ = std::fs::remove_dir_all(&home);
    }
}
