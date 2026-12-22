//! The choice of a Workspace's logins, and the profiles Brood keeps for it: folders of the host,
//! each with a login of Claude Code and of `gh` (SEC-logins-one-source-per-program). No function
//! here reads a login; it looks for its file alone (§10).

use std::fmt;
use std::os::unix::fs::DirBuilderExt;
use std::path::PathBuf;

use crate::claude::Login;
use crate::{Backend, CoreError};

/// The label with the choice a container was created with (§5).
pub const LOGINS_LABEL: &str = "brood.logins";

/// The choice of logins that the label of a container names, none where a brood before the label
/// made it. A label that Brood cannot read is refused by name, with `workspace` named as the
/// container's: nothing else tells which logins the container has (§5).
pub(crate) fn logins_of_label(
    labels: &std::collections::HashMap<String, String>,
    workspace: &str,
) -> Result<Option<Logins>, CoreError> {
    let Some(text) = labels.get(LOGINS_LABEL) else {
        return Ok(None);
    };
    Logins::parse(text).map(Some).map_err(|e| {
        CoreError::Workspace(format!(
            "the label {LOGINS_LABEL} '{text}' of the container of '{workspace}' cannot be read \
             ({e}), so brood cannot tell which logins it has; `brood rm {workspace}` removes that \
             container"
        ))
    })
}

/// Where a login of a new Workspace comes from (§2).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub enum Source {
    /// The host's own.
    #[default]
    Host,
    None,
    /// Those of the profile of this name.
    Profile(String),
}

/// Which logins a new Workspace gets: each program's from a source of its own (§2).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Logins {
    pub claude: Source,
    pub gh: Source,
}

impl Logins {
    pub const HOST: Self = Self {
        claude: Source::Host,
        gh: Source::Host,
    };
    pub const NONE: Self = Self {
        claude: Source::None,
        gh: Source::None,
    };

    /// The choice `text` names: `host`, `none`, or a profile's name, which need not exist yet, for
    /// both programs; the host or a profile with `:claude` or `:gh` for that one alone; or two of
    /// these with a comma between them, as in `host:claude,work:gh`.
    pub fn parse(text: &str) -> Result<Self, CoreError> {
        if !text.contains([':', ',']) {
            let source = Source::parse(text)?;
            return Ok(Self {
                claude: source.clone(),
                gh: source,
            });
        }
        let refused =
            |why: &str| CoreError::Workspace(format!("'{text}' is no choice of logins: {why}"));
        let mut logins = Self::NONE;
        for part in text.split(',') {
            let (source, program) = part.split_once(':').ok_or_else(|| {
                refused("each of several sources names its program, as in host:claude,work:gh")
            })?;
            let login = Login::ALL
                .into_iter()
                .find(|login| login.key() == program)
                .filter(|_| source != "none")
                .ok_or_else(|| refused("only host or a profile's name takes :claude or :gh"))?;
            if logins.gives(login) {
                return Err(refused(&format!("it names {program} twice")));
            }
            *logins.source_mut(login) = Source::parse(source)?;
        }
        Ok(logins)
    }

    /// Where `login` comes from.
    pub fn source(&self, login: Login) -> &Source {
        match login {
            Login::Claude => &self.claude,
            Login::Gh => &self.gh,
        }
    }

    fn source_mut(&mut self, login: Login) -> &mut Source {
        match login {
            Login::Claude => &mut self.claude,
            Login::Gh => &mut self.gh,
        }
    }

    /// Whether the Workspace gets `login`, from wherever.
    pub fn gives(&self, login: Login) -> bool {
        *self.source(login) != Source::None
    }

    /// Whether a login comes from the profile `name`.
    pub fn names(&self, name: &str) -> bool {
        self.profiles().any(|profile| profile == name)
    }

    /// The profile of each login that comes from one.
    pub fn profiles(&self) -> impl Iterator<Item = &str> {
        Login::ALL
            .into_iter()
            .filter_map(|login| self.source(login).profile())
    }
}

impl Source {
    fn parse(text: &str) -> Result<Self, CoreError> {
        match text {
            "host" => Ok(Self::Host),
            "none" => Ok(Self::None),
            name => check_name(name).map(|()| Self::Profile(name.into())),
        }
    }

    /// The profile it names.
    pub fn profile(&self) -> Option<&str> {
        match self {
            Self::Profile(name) => Some(name),
            _ => None,
        }
    }
}

impl fmt::Display for Source {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::Host => "host",
            Self::None => "none",
            Self::Profile(name) => name,
        })
    }
}

/// The shortest form: one word where both logins have one source.
impl fmt::Display for Logins {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        if self.claude == self.gh {
            return self.claude.fmt(f);
        }
        let given = Login::ALL.into_iter().filter(|login| self.gives(*login));
        let parts: Vec<String> = given
            .map(|login| format!("{}:{}", self.source(login), login.key()))
            .collect();
        f.write_str(&parts.join(","))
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
    if kept.logins().names(name) {
        return Err(CoreError::Workspace(format!(
            "the setting {} names the login profile '{name}'; change it first",
            crate::settings::LOGINS_DEFAULT
        )));
    }
    if let Some(entry) = kept.trusted().into_iter().find(|t| t.logins.names(name)) {
        return Err(CoreError::Workspace(format!(
            "the trusted source {} names the login profile '{name}'; `brood logins untrust` takes \
             it off the list",
            entry.source
        )));
    }
    let mut users = Vec::new();
    for container in backend.list(LOGINS_LABEL).await? {
        let workspace = container.labels.get(crate::workspace::NAME_LABEL);
        let workspace = workspace.unwrap_or(&container.id);
        if logins_of_label(&container.labels, workspace)?.is_some_and(|l| l.names(name)) {
            users.push(workspace.clone());
        }
    }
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
    //! Verifies: SEC-logins-one-source-per-program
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
            let both = Logins {
                claude: source.clone(),
                gh: source,
            };
            assert_eq!(Logins::parse(name).unwrap(), both);
            assert_eq!(Logins::parse(name).unwrap().to_string(), name);
        }
        for (text, only) in [("host:gh", Login::Gh), ("work:claude", Login::Claude)] {
            let logins = Logins::parse(text).unwrap();
            assert_eq!(logins.to_string(), text);
            assert!(Login::ALL.iter().all(|l| logins.gives(*l) == (*l == only)));
        }
        assert!(!Logins::NONE.gives(Login::Gh) && Logins::HOST.gives(Login::Gh));
        for text in ["none:gh", "host:", "host:npm", "host:gh:claude", ":gh"] {
            Logins::parse(text).unwrap_err();
        }
        // Each program with a source of its own, written in the shortest form.
        for (text, claude, gh, written) in [
            ("host:claude,work:gh", "host", "work", "host:claude,work:gh"),
            ("work:gh,host:claude", "host", "work", "host:claude,work:gh"),
            ("host:gh,host:claude", "host", "host", "host"),
            ("a:claude,a:gh", "a", "a", "a"),
        ] {
            let logins = Logins::parse(text).unwrap();
            assert_eq!(logins.claude.to_string(), claude);
            assert_eq!(logins.gh.to_string(), gh);
            assert_eq!(logins.to_string(), written);
            assert_eq!(Logins::parse(written).unwrap(), logins);
        }
        for text in [
            "host:gh,work:gh",
            "host,work",
            "host,work:gh",
            "host:claude,",
            "host:claude,none:gh",
            "host:claude,work:gh,a:gh",
        ] {
            let error = Logins::parse(text).unwrap_err().to_string();
            assert!(error.contains("no choice of logins"), "{text}: {error}");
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
    async fn a_profile_is_not_removed_while_a_containers_label_of_the_logins_cannot_be_read() {
        let (home, env) = home("unread");
        make(&env, "work").unwrap();
        let backend = FakeBackend {
            containers: vec![ContainerSummary {
                id: "1".into(),
                labels: HashMap::from([
                    (LOGINS_LABEL.to_string(), "Work!".to_string()),
                    (crate::workspace::NAME_LABEL.into(), "alpha".into()),
                ]),
                state: "exited".into(),
            }]
            .into(),
            ..Default::default()
        };
        let error = remove(&backend, &env, "work")
            .await
            .unwrap_err()
            .to_string();
        for part in [LOGINS_LABEL, "Work!", "alpha"] {
            assert!(error.contains(part), "{part}: {error}");
        }
        assert_eq!(list(&env).unwrap().len(), 1);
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
                    (LOGINS_LABEL.to_string(), "host:claude,work:gh".to_string()),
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
            Some("other:claude".into()),
        )];
        crate::settings::change(&env, &default).unwrap();
        let error = remove(&backend, &env, "other").await.unwrap_err();
        assert!(error.to_string().contains("logins.default"), "{error}");
        // Verifies: SEC-logins-one-source-per-program
        crate::settings::change(&env, &[(crate::settings::LOGINS_DEFAULT.into(), None)]).unwrap();
        let work = Logins::parse("work").unwrap();
        crate::settings::trust(&env, "github.com/hivevm/*", Some(&work)).unwrap();
        let error = remove(&backend, &env, "work").await.unwrap_err();
        assert!(error.to_string().contains("github.com/hivevm/*"), "{error}");
        assert_eq!(list(&env).unwrap().len(), 2);
        let _ = std::fs::remove_dir_all(&home);
    }
}
