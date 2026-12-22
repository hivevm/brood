//! The record of the clones Brood made: by a random mark in each clone's `.git/config`, the URL it
//! came from (SEC-logins-given-by-trusted-sources §5). A Workspace can write its own clone's
//! `origin`, and it knows no other clone's mark. The record lies beside the settings, which no
//! Workspace without the host's logins reaches.

use std::io::Read;
use std::path::{Path, PathBuf};

use serde_json::{Map, Value, json};

use crate::{CoreError, settings, trust};

/// The key of git's configuration that holds a clone's mark.
pub(crate) const MARK: (&str, &str) = ("brood", "clone");

/// What the record says of a clone.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Provenance {
    /// Brood made it from its URL.
    Recorded,
    /// No mark, or one the record lacks or holds for another place.
    Unknown,
    /// Brood made it just now, and could not write the record, for this reason.
    Unwritten(String),
}

fn file(env: &dyn Fn(&str) -> Option<String>) -> Option<PathBuf> {
    settings::folder(env).map(|brood| brood.join("clones.json"))
}

fn read(file: &Path) -> Result<Map<String, Value>, CoreError> {
    settings::read_object(file)
        .map_err(|e| CoreError::Workspace(format!("the clones' record: {e}")))
}

/// `url` without a user or a password, which the record has no need to keep. One whose user git may
/// read otherwise is masked, not cut: cut, the URL would name a host the clone may never have come
/// from. What stands before an `@` behind the host is no user and stays.
fn without_user(url: &str) -> String {
    let Some((scheme, rest)) = url.split_once("://") else {
        return url.into();
    };
    let (authority, path) = rest.split_at(rest.find(['/', '?', '#']).unwrap_or(rest.len()));
    match authority.rsplit_once('@') {
        Some((user, host)) if trust::is_plain_user(user, true) => {
            format!("{scheme}://{host}{path}")
        }
        Some((_, host)) => format!("{scheme}://***@{host}{path}"),
        None => url.into(),
    }
}

/// Records a new mark for a clone of `url`, into `folder` where it lies on the host, and returns
/// it. Called before the clone is made, so that no clone has a mark the record lacks. `None` where
/// the host names no folder for Brood's files: such a clone stays unknown.
pub(crate) fn record(
    env: &dyn Fn(&str) -> Option<String>,
    url: &str,
    folder: Option<&Path>,
) -> Result<Option<String>, CoreError> {
    let Some(file) = file(env) else {
        return Ok(None);
    };
    let mut random = [0u8; 16];
    std::fs::File::open("/dev/urandom")
        .and_then(|mut source| source.read_exact(&mut random))
        .map_err(CoreError::Io)?;
    let mark: String = random.iter().map(|b| format!("{b:02x}")).collect();
    let entry =
        json!({ "url": without_user(url), "folder": folder.map(|f| f.display().to_string()) });
    change(&file, |clones| {
        clones.insert(mark.clone(), entry);
    })?;
    Ok(Some(mark))
}

/// Forgets the clone of `mark`, which was not made.
pub(crate) fn forget(env: &dyn Fn(&str) -> Option<String>, mark: &str) -> Result<(), CoreError> {
    match file(env) {
        Some(file) => change(&file, |clones| {
            clones.remove(mark);
        }),
        None => Ok(()),
    }
}

fn change(file: &Path, change: impl FnOnce(&mut Map<String, Value>)) -> Result<(), CoreError> {
    let failed =
        |e: std::io::Error| CoreError::Workspace(format!("cannot change {}: {e}", file.display()));
    let folder = file.parent().expect("the record is in the folder brood");
    let _lock = settings::lock(folder, "clones.lock").map_err(failed)?;
    let mut clones = read(file)?;
    change(&mut clones);
    settings::write_whole(file, &clones).map_err(failed)
}

/// What the record says of the clone at `place` with `mark`, reused for `url`, which lies in
/// `folder` where it is on the host. One recorded for another repository is refused: its `origin`
/// was changed since.
pub(crate) fn origin(
    env: &dyn Fn(&str) -> Option<String>,
    mark: Option<&str>,
    url: &str,
    folder: Option<&Path>,
    place: &str,
) -> Result<Provenance, CoreError> {
    let (Some(mark), Some(file)) = (mark, file(env)) else {
        return Ok(Provenance::Unknown);
    };
    let clones = read(&file)?;
    let Some(clone) = clones.get(mark) else {
        return Ok(Provenance::Unknown);
    };
    match clone["url"].as_str() {
        None => Ok(Provenance::Unknown),
        // The mark of a clone that lies elsewhere was copied, or the clone was moved.
        Some(_) if clone["folder"].as_str().map(Path::new) != folder => Ok(Provenance::Unknown),
        // The user may have turned the clone from `https` to `ssh`, which names the same place.
        Some(made)
            if crate::git::same_repository(made, &without_user(url))
                || trust::same_place(made, url) =>
        {
            Ok(Provenance::Recorded)
        }
        Some(made) => Err(CoreError::Workspace(format!(
            "{place} names {} as its origin, and brood cloned it from {made}; its .git/config was \
             changed since, so brood starts it for neither. Set its origin back, or move it away to \
             clone anew",
            without_user(url)
        ))),
    }
}

/// Who asks where the source of a container that exists came from.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Asker {
    /// A start that names the container's folder.
    Start,
    /// A rebuild, which also counts a folder with an `origin`, as for a container from before the
    /// label (SEC-host-access-asked-each-start, *Alternatives considered*).
    Rebuild,
}

/// Where the source of a container that exists came from.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Origin {
    /// It is a Git URL's.
    pub(crate) from_url: bool,
    /// The container carries the label that says where its source came from, as each container
    /// Brood made since 0.7.0 does.
    pub(crate) labelled: bool,
}

/// Where the source of the container with `labels`, whose folder on the host is `folder`, came
/// from, as `asker` counts it. The one place that reads the label `brood.from-url` for it
/// (SEC-host-access-asked-each-start §10).
pub(crate) fn origin_of_container(
    labels: &std::collections::HashMap<String, String>,
    folder: &Path,
    env: &dyn Fn(&str) -> Option<String>,
    asker: Asker,
) -> Result<Origin, CoreError> {
    let label = labels
        .get(crate::workspace::FROM_URL_LABEL)
        .map(String::as_str);
    let from_url = match (asker, label) {
        (_, Some("true")) => true,
        (Asker::Start, None | Some("")) => lies_in(env, folder)?,
        (Asker::Start, Some(_)) => false,
        (Asker::Rebuild, Some(_)) => {
            crate::git::host_clone_signs(folder).0 || lies_in(env, folder)?
        }
        (Asker::Rebuild, None) => {
            let (marked, has_origin) = crate::git::host_clone_signs(folder);
            has_origin || marked || lies_in(env, folder)?
        }
    };
    Ok(Origin {
        from_url,
        labelled: label.is_some(),
    })
}

/// Whether a recorded clone lies in `folder`.
pub(crate) fn lies_in(
    env: &dyn Fn(&str) -> Option<String>,
    folder: &Path,
) -> Result<bool, CoreError> {
    Ok(folders(env)?.iter().any(|f| f == folder))
}

/// The folder of each recorded clone on the host that is still there.
pub(crate) fn folders(env: &dyn Fn(&str) -> Option<String>) -> Result<Vec<PathBuf>, CoreError> {
    let Some(file) = file(env) else {
        return Ok(Vec::new());
    };
    Ok(read(&file)?
        .values()
        .filter_map(|c| c["folder"].as_str().map(PathBuf::from))
        .filter(|f| f.exists())
        .collect())
}

#[cfg(test)]
mod tests {
    //! Verifies: SEC-logins-given-by-trusted-sources
    use super::*;

    #[test]
    fn the_record_names_no_host_a_clone_may_not_have_come_from() {
        for (url, kept) in [
            (
                "https://me:token@git.example/a/b",
                "https://git.example/a/b",
            ),
            ("ssh://git@git.example/a/b", "ssh://git.example/a/b"),
            ("git@git.example:a/b", "git@git.example:a/b"),
        ] {
            assert_eq!(without_user(url), kept);
        }
        for url in [
            "https://evil.example?@git.example/a/b",
            "https://evil.example#@git.example/a/b",
            "https://evil.example/@git.example/a/b",
        ] {
            assert_eq!(without_user(url), url);
        }
        // No password is kept, and what stands in its place makes the URL match no source.
        for url in [
            "https://me:p%40ss@git.example/a/b",
            "https://me:p\\ss@git.example/a/b",
            "https://evil.example\\@git.example/a/b",
            "https://me@evil.example@git.example/a/b",
            "https://git%40evil.example%2F@git.example/a/b",
        ] {
            assert_eq!(without_user(url), "https://***@git.example/a/b");
        }
        assert!(!trust::same_place(
            "https://***@git.example/a/b",
            "https://git.example/a/b"
        ));
    }

    #[test]
    fn a_clone_being_made_keeps_its_record_while_another_is_recorded() {
        let home = std::env::temp_dir().join(format!("brood-clones-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&home);
        let text = home.display().to_string();
        let env = move |name: &str| (name == "HOME").then(|| text.clone());
        let url = "https://git.example/a/b";
        let folder = home.join("not-there-yet");
        let mark = record(&env, url, Some(&folder)).unwrap().unwrap();
        let other = record(&env, "https://git.example/a/c", None)
            .unwrap()
            .unwrap();
        let of = |mark: &str, folder| origin(&env, Some(mark), url, folder, "x");
        assert_eq!(of(&mark, Some(&folder)).unwrap(), Provenance::Recorded);
        assert_eq!(of(&mark, None).unwrap(), Provenance::Unknown);
        assert!(of(&other, None).is_err());
        // Another form of the same place is the same repository.
        let ssh = origin(
            &env,
            Some(&mark),
            "git@git.example:a/b.git",
            Some(&folder),
            "x",
        );
        assert_eq!(ssh.unwrap(), Provenance::Recorded);
        forget(&env, &mark).unwrap();
        assert_eq!(of(&mark, Some(&folder)).unwrap(), Provenance::Unknown);
        let _ = std::fs::remove_dir_all(&home);
    }
}
