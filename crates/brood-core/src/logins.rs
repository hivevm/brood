//! The choice of a Workspace's logins: each program's from the host or none
//! (SEC-logins-host-or-none-chosen §2). Brood keeps no profile of logins (§6).

use std::fmt;

use crate::CoreError;
use crate::claude::Login;

/// What every refusal of a profile says (§2, §5).
const NO_PROFILES: &str = "brood keeps no profiles of logins; a choice is host or none, or \
                           host:claude or host:gh for one program";

/// When a local folder's new Workspace gets `gh`'s login without a choice (§7).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum GhDefault {
    /// Where the folder's repository has a GitHub remote (§18).
    #[default]
    Auto,
    On,
    Off,
}

/// The logins a local folder's new Workspace gets where its start names none: the settings
/// `logins.claude` and `logins.gh` (§7).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Defaults {
    pub claude: bool,
    pub gh: GhDefault,
}

impl Default for Defaults {
    fn default() -> Self {
        Self {
            claude: true,
            gh: GhDefault::Auto,
        }
    }
}

impl Defaults {
    /// No login, whatever the folder.
    pub const NONE: Self = Self {
        claude: false,
        gh: GhDefault::Off,
    };

    /// The logins of a Workspace of `folder`, and, where `logins.gh` is `auto`, the sentence that
    /// tells the GitHub remote that gave `gh`'s login, or that none was found. Where no folder is
    /// named, `gh`'s is withheld and no sentence is told (§18).
    pub fn of_folder(self, folder: Option<&std::path::Path>) -> (Logins, Option<String>) {
        let source = |on: bool| if on { Source::Host } else { Source::None };
        let (gh, why) = match self.gh {
            GhDefault::On => (true, None),
            GhDefault::Off => (false, None),
            GhDefault::Auto => match folder.map(crate::git::github_remote) {
                None => (false, None),
                Some(Some((remote, url))) => (
                    true,
                    Some(format!(
                        "the folder's repository has the GitHub remote {remote} ({url}), so the \
                         Workspace gets gh's login, as logins.gh auto says"
                    )),
                ),
                Some(None) => (
                    false,
                    Some(
                        "no GitHub remote was found for the folder, so the Workspace gets no gh \
                         login, as logins.gh auto says; `brood settings logins.gh on` or --logins \
                         gives it"
                            .to_string(),
                    ),
                ),
            },
        };
        let logins = Logins {
            claude: source(self.claude),
            gh: source(gh),
        };
        (logins, why)
    }
}

/// Where a login of a new Workspace comes from (§2).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub enum Source {
    /// The host's own.
    #[default]
    Host,
    None,
}

/// Which logins a new Workspace gets: each program's from the host or none (§2).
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

    /// The choice `text` names: `host` or `none` for both programs; `host:claude` or `host:gh` for
    /// that one alone; or the two with a comma between them. Every other word, the name of a
    /// profile among them, is refused (§2).
    pub fn parse(text: &str) -> Result<Self, CoreError> {
        let refused =
            |why: &str| CoreError::Workspace(format!("'{text}' is no choice of logins: {why}"));
        let source = |word: &str| match word {
            "host" => Ok(Source::Host),
            "none" => Ok(Source::None),
            _ => Err(refused(NO_PROFILES)),
        };
        if !text.contains([':', ',']) {
            let source = source(text)?;
            return Ok(Self {
                claude: source.clone(),
                gh: source,
            });
        }
        let mut logins = Self::NONE;
        let mut named = Vec::new();
        for part in text.split(',') {
            let (word, program) = part.split_once(':').ok_or_else(|| {
                refused("each of two names its program, as in host:claude,host:gh")
            })?;
            let login = Login::ALL
                .into_iter()
                .find(|login| login.key() == program)
                .filter(|_| word != "none")
                .ok_or_else(|| refused("only host takes :claude or :gh"))?;
            if named.contains(&login) {
                return Err(refused(&format!("it names {program} twice")));
            }
            named.push(login);
            *logins.source_mut(login) = source(word)?;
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

    /// Whether the Workspace gets `login`.
    pub fn gives(&self, login: Login) -> bool {
        *self.source(login) != Source::None
    }
}

impl fmt::Display for Source {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::Host => "host",
            Self::None => "none",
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

#[cfg(test)]
mod tests {
    //! Verifies: SEC-logins-host-or-none-chosen
    use super::*;

    #[test]
    fn a_choice_is_host_or_none_and_a_profile_is_refused() {
        for (text, claude, gh, written) in [
            ("host", Source::Host, Source::Host, "host"),
            ("none", Source::None, Source::None, "none"),
            ("host:claude", Source::Host, Source::None, "host:claude"),
            ("host:gh", Source::None, Source::Host, "host:gh"),
            ("host:claude,host:gh", Source::Host, Source::Host, "host"),
            ("host:gh,host:claude", Source::Host, Source::Host, "host"),
        ] {
            let logins = Logins::parse(text).unwrap();
            assert_eq!((&logins.claude, &logins.gh), (&claude, &gh), "{text}");
            assert_eq!(logins.to_string(), written, "{text}");
        }
        for text in ["work", "host:claude,work:gh", "work:gh", "Work!", ""] {
            let error = Logins::parse(text).unwrap_err().to_string();
            assert!(error.contains("keeps no profiles"), "{text}: {error}");
            assert!(error.contains("host or none"), "{text}: {error}");
        }
        for text in ["host:claude,host:claude", "none:gh", "host:x", "host,none"] {
            Logins::parse(text).unwrap_err();
        }
    }
}
