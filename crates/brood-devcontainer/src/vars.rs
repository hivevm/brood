//! The variables of a definition (API-devcontainer-json-subset-with-features §4).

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
        let mut out = String::with_capacity(text.len());
        let mut rest = text;
        while let Some(start) = rest.find("${") {
            out.push_str(&rest[..start]);
            let after = &rest[start + 2..];
            let Some(end) = after.find('}') else {
                out.push_str(&rest[start..]);
                return Ok(out);
            };
            out.push_str(&self.value(&after[..end])?);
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
        let error = vars(None).substitute("${containerEnv:PATH}").unwrap_err();
        assert_eq!(
            error.to_string(),
            "the variable ${containerEnv:PATH} is not interpreted by brood"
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
}
