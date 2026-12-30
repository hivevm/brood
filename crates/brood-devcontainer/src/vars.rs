//! The variables of a definition (API-definition-subset-grown-by-adrs §4), and
//! `${containerEnv:...}` in `remoteEnv` (API-container-env-in-remote-env).

use crate::DefinitionError;

/// What the variables of one definition stand for.
pub(crate) struct Variables<'a> {
    /// The source folder on the host; none for a clone in a volume, which no host folder holds.
    pub(crate) local_folder: Option<&'a str>,
    pub(crate) local_basename: &'a str,
    /// The workspace folder in the container, once it is known.
    pub(crate) container_folder: Option<&'a str>,
    pub(crate) env: &'a dyn Fn(&str) -> Option<String>,
}

impl Variables<'_> {
    /// `text` with every `${...}` substituted. A variable outside §4 is refused by name, where the
    /// reference implementation would leave it as written.
    pub(crate) fn substitute(&self, text: &str) -> Result<String, DefinitionError> {
        self.substitute_in(text, false)
    }

    /// `text` of a `remoteEnv` value: as `substitute`, but `${containerEnv:...}` stays as written,
    /// for `container_substitute` when a process starts (API-container-env-in-remote-env §2).
    pub(crate) fn substitute_remote(&self, text: &str) -> Result<String, DefinitionError> {
        self.substitute_in(text, true)
    }

    fn substitute_in(&self, text: &str, remote: bool) -> Result<String, DefinitionError> {
        let mut out = String::with_capacity(text.len());
        for piece in pieces(text) {
            match piece {
                // No ADR decides an unclosed `${`; a definition keeps it as written.
                Piece::Text(written) | Piece::Unclosed(written) => out.push_str(written),
                Piece::Variable { name, written } => match container_variable(name) {
                    Some(Ok(_)) if remote => out.push_str(written),
                    Some(Err(error)) if remote => return Err(error),
                    Some(_) => {
                        return Err(DefinitionError::OnlyInRemoteEnv(written.to_string()));
                    }
                    None => out.push_str(&self.value(name)?),
                },
            }
        }
        Ok(out)
    }

    fn value(&self, variable: &str) -> Result<String, DefinitionError> {
        let unknown = || DefinitionError::UnknownVariable(format!("${{{variable}}}"));
        match variable {
            "localWorkspaceFolder" => self
                .local_folder
                .map(String::from)
                .ok_or(DefinitionError::NoLocalFolder),
            "localWorkspaceFolderBasename" => Ok(self.local_basename.to_string()),
            // Unknown only while `workspaceFolder` itself is resolved, which defines it.
            "containerWorkspaceFolder" => {
                self.container_folder
                    .map(String::from)
                    .ok_or_else(|| DefinitionError::Invalid {
                        property: "workspaceFolder".into(),
                        message: "${containerWorkspaceFolder} cannot stand in the property that \
                              defines it"
                            .into(),
                    })
            }
            _ => {
                let Some(env) = variable.strip_prefix("localEnv:") else {
                    return Err(unknown());
                };
                let (name, default) = match env.split_once(':') {
                    Some((name, default)) => (name, default),
                    None => (env, ""),
                };
                Ok((self.env)(name).unwrap_or_else(|| default.to_string()))
            }
        }
    }
}

/// The names of the host's variables `text` reads by `${localEnv:<name>[:<default>]}`.
pub(crate) fn host_variables(text: &str) -> impl Iterator<Item = String> {
    pieces(text).filter_map(|piece| match piece {
        Piece::Variable { name, .. } => {
            let env = name.strip_prefix("localEnv:")?;
            Some(env.split(':').next().unwrap_or_default().to_string())
        }
        _ => None,
    })
}

/// The name and default of `${containerEnv:<name>[:<default>]}`, given what stands between the
/// braces; `None` for another variable. A name left out is refused, as the reference
/// implementation refuses it.
fn container_variable(variable: &str) -> Option<Result<(&str, Option<&str>), DefinitionError>> {
    let rest = variable.strip_prefix("containerEnv")?;
    let rest = match rest.strip_prefix(':') {
        Some(rest) => rest,
        None if rest.is_empty() => "",
        None => return None,
    };
    let (name, default) = match rest.split_once(':') {
        Some((name, default)) => (name, Some(default)),
        None => (rest, None),
    };
    if name.is_empty() {
        return Some(Err(DefinitionError::Invalid {
            property: "remoteEnv".into(),
            message: format!("the variable ${{{variable}}} names no variable of the container"),
        }));
    }
    Some(Ok((name, default)))
}

/// `text`, a `remoteEnv` value as the Definition resolved it, with each `${containerEnv:<name>}`
/// replaced from `env`, the container's environment: by its value, else by the default after a
/// second colon, else by nothing (API-container-env-in-remote-env §3). Any other `${...}` stays.
pub fn container_substitute(text: &str, env: &dyn Fn(&str) -> Option<String>) -> String {
    let mut out = String::with_capacity(text.len());
    for piece in pieces(text) {
        match piece {
            Piece::Variable { name, written } => match container_variable(name) {
                Some(Ok((name, default))) => {
                    out.push_str(&env(name).unwrap_or_else(|| default.unwrap_or("").to_string()));
                }
                _ => out.push_str(written),
            },
            Piece::Text(written) | Piece::Unclosed(written) => out.push_str(written),
        }
    }
    out
}

/// A piece of a text as the one scanner of `${...}` reads it, for a definition
/// (API-definition-subset-grown-by-adrs §4) and for the VS Code files
/// (API-vscode-runs-with-guessed-uri §6) alike. Each reader decides what an unclosed `${` means.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Piece<'a> {
    /// Text outside any variable.
    Text(&'a str),
    /// A `${...}`: what stands between its braces, and the whole of it as written.
    Variable { name: &'a str, written: &'a str },
    /// The rest of the text from a `${` that no `}` closes.
    Unclosed(&'a str),
}

/// The pieces of `text`, in order; together they are `text` again.
pub(crate) fn pieces(text: &str) -> impl Iterator<Item = Piece<'_>> {
    let mut rest = text;
    std::iter::from_fn(move || {
        if rest.is_empty() {
            return None;
        }
        let (piece, after) = match rest.find("${") {
            None => (Piece::Text(rest), ""),
            Some(0) => match rest[2..].find('}') {
                None => (Piece::Unclosed(rest), ""),
                Some(end) => {
                    let (written, after) = rest.split_at(end + 3);
                    let name = &written[2..end + 2];
                    (Piece::Variable { name, written }, after)
                }
            },
            Some(start) => (Piece::Text(&rest[..start]), &rest[start..]),
        };
        rest = after;
        Some(piece)
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn env(name: &str) -> Option<String> {
        (name == "HOME").then(|| "/home/me".to_string())
    }

    fn vars(container_folder: Option<&str>) -> Variables<'_> {
        Variables {
            local_folder: Some("/src/alpha"),
            local_basename: "alpha",
            container_folder,
            env: &env,
        }
    }

    #[test]
    fn each_variable_is_substituted() {
        let v = vars(Some("/workspaces/alpha"));
        let text = "${localWorkspaceFolder}|${localWorkspaceFolderBasename}|\
                    ${containerWorkspaceFolder}|${localEnv:HOME}|${localEnv:NONE}|\
                    ${localEnv:NONE:fall:back}";
        assert_eq!(
            v.substitute(text).unwrap(),
            "/src/alpha|alpha|/workspaces/alpha|/home/me||fall:back"
        );
    }

    #[test]
    fn an_unknown_variable_is_refused_by_name() {
        let error = vars(None).substitute("${devcontainerId}").unwrap_err();
        assert_eq!(
            error.to_string(),
            "the variable ${devcontainerId} is not interpreted by brood"
        );
        assert!(
            vars(None)
                .substitute("${containerWorkspaceFolder}")
                .is_err()
        );
    }

    // Verifies: API-definition-subset-grown-by-adrs API-vscode-runs-with-guessed-uri
    #[test]
    fn the_pieces_of_a_text_are_the_text_again() {
        let text = "a $${x} ${env:A}}b${ ${open";
        let pieces: Vec<Piece<'_>> = pieces(text).collect();
        let variable = |name, written| Piece::Variable { name, written };
        assert_eq!(
            pieces,
            [
                Piece::Text("a $"),
                variable("x", "${x}"),
                Piece::Text(" "),
                variable("env:A", "${env:A}"),
                Piece::Text("}b"),
                Piece::Unclosed("${ ${open"),
            ]
        );
        let whole: String = pieces
            .iter()
            .map(|piece| match piece {
                Piece::Text(written)
                | Piece::Unclosed(written)
                | Piece::Variable { written, .. } => *written,
            })
            .collect();
        assert_eq!(whole, text);
    }

    #[test]
    fn text_without_variables_or_unclosed_stays() {
        // No ADR decides an unclosed `${`; a definition keeps it as written, where the VS Code
        // files refuse it.
        assert_eq!(vars(None).substitute("plain").unwrap(), "plain");
        assert_eq!(vars(None).substitute("a ${b").unwrap(), "a ${b");
    }

    // Verifies: API-container-env-in-remote-env G-13
    #[test]
    fn container_env_stays_in_remote_env_and_is_refused_elsewhere() {
        let v = vars(Some("/w"));
        assert_eq!(
            v.substitute_remote("${containerEnv:PATH}:${localEnv:HOME}/bin:${containerEnv:X:a:b}")
                .unwrap(),
            "${containerEnv:PATH}:/home/me/bin:${containerEnv:X:a:b}"
        );
        let elsewhere = v.substitute("${containerEnv:PATH}").unwrap_err();
        assert!(
            elsewhere.to_string().contains("only in remoteEnv"),
            "{elsewhere}"
        );
        for nameless in ["${containerEnv}", "${containerEnv:}", "${containerEnv::x}"] {
            let error = v.substitute_remote(nameless).unwrap_err();
            assert!(error.to_string().contains("names no variable"), "{error}");
        }
        assert!(v.substitute_remote("${containerEnvX}").is_err());
        assert!(v.substitute("${containerEnv}").is_err());
    }

    // Verifies: API-container-env-in-remote-env G-13
    #[test]
    fn a_container_env_variable_a_local_env_value_holds_is_read_too() {
        let host = |name: &str| (name == "FOO").then(|| "${containerEnv:A}".to_string());
        let v = Variables {
            local_folder: Some("/src/alpha"),
            local_basename: "alpha",
            container_folder: Some("/w"),
            env: &host,
        };
        let kept = v.substitute_remote("${localEnv:FOO}").unwrap();
        let container = |name: &str| (name == "A").then(|| "a".to_string());
        assert_eq!(container_substitute(&kept, &container), "a");
    }

    // Verifies: API-container-env-in-remote-env G-13
    #[test]
    fn container_env_takes_the_value_then_the_default_then_nothing() {
        let env = |name: &str| (name == "PATH").then(|| "/usr/bin".to_string());
        assert_eq!(
            container_substitute(
                "${containerEnv:PATH}:/x|${containerEnv:NONE:fall:back}|${containerEnv:NONE}|${other}|${open",
                &env
            ),
            "/usr/bin:/x|fall:back||${other}|${open"
        );
    }
}
