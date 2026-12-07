//! The variables of a definition (API-devcontainer-json-subset-with-features §4), and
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
        let mut rest = text;
        while let Some(start) = rest.find("${") {
            out.push_str(&rest[..start]);
            let after = &rest[start + 2..];
            let Some(end) = after.find('}') else {
                out.push_str(&rest[start..]);
                return Ok(out);
            };
            let variable = &after[..end];
            match container_variable(variable) {
                Some(Ok(_)) if remote => out.push_str(&rest[start..start + end + 3]),
                Some(Err(error)) if remote => return Err(error),
                Some(_) => {
                    return Err(DefinitionError::OnlyInRemoteEnv(format!("${{{variable}}}")));
                }
                None => out.push_str(&self.value(variable)?),
            }
            rest = &after[end + 1..];
        }
        out.push_str(rest);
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
    let mut rest = text;
    while let Some(start) = rest.find("${") {
        out.push_str(&rest[..start]);
        let after = &rest[start + 2..];
        let Some(end) = after.find('}') else {
            rest = &rest[start..];
            break;
        };
        match container_variable(&after[..end]) {
            Some(Ok((name, default))) => {
                out.push_str(&env(name).unwrap_or_else(|| default.unwrap_or("").to_string()));
            }
            _ => out.push_str(&rest[start..start + end + 3]),
        }
        rest = &after[end + 1..];
    }
    out.push_str(rest);
    out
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

    #[test]
    fn text_without_variables_or_unclosed_stays() {
        assert_eq!(vars(None).substitute("plain").unwrap(), "plain");
        assert_eq!(vars(None).substitute("a ${b").unwrap(), "a ${b");
    }

    // Verifies: API-container-env-in-remote-env G-24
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

    // Verifies: API-container-env-in-remote-env G-24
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

    // Verifies: API-container-env-in-remote-env G-24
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
