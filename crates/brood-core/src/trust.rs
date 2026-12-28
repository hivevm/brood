//! The trusted sources of the setting `logins.trusted`: which Git URLs get which logins without an
//! option of the call (SEC-logins-host-or-none-chosen §14). An entry is `<host>/<path>`, for
//! one repository, or `<host>/<path>/*`, for each repository directly below. Only the URL the user
//! gave is matched, and one Brood cannot read beyond doubt matches nothing.

use crate::CoreError;
use crate::logins::Logins;

/// An entry of the list, as the user wrote it, and the logins it gives.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Trusted {
    pub source: String,
    pub logins: Logins,
}

/// Where a repository lies, in the one form in which a URL and an entry compare: the host in lower
/// case and the segments of the path, the last one without `.git`.
#[derive(Debug, PartialEq, Eq)]
pub(crate) struct Place {
    host: String,
    path: Vec<String>,
}

impl Place {
    fn new(host: &str, path: &str) -> Option<Self> {
        let plain = |c: char| c.is_ascii_alphanumeric() || c == '.' || c == '-';
        if host.is_empty() || !host.chars().all(plain) {
            return None;
        }
        let path = path.strip_suffix('/').unwrap_or(path);
        let path = path.strip_suffix(".git").unwrap_or(path);
        let segment = |s: &str| {
            let odd = |c: char| c.is_whitespace() || c.is_control() || "%?#@:\\*".contains(c);
            !matches!(s, "" | "." | "..") && !s.contains(odd)
        };
        path.split('/').all(segment).then(|| Self {
            host: host.to_ascii_lowercase(),
            path: path.split('/').map(String::from).collect(),
        })
    }

    /// The place `url` names: a URL of `https` or `ssh` without a port, or `user@host:path`.
    fn of_url(url: &str) -> Option<Self> {
        let (authority, path) = match url.split_once("://") {
            Some(("https" | "ssh", rest)) => rest.split_once('/')?,
            Some(_) => return None,
            None => url.split_once(':').filter(|(a, _)| a.contains('@'))?,
        };
        let host = match authority.split_once('@') {
            Some((user, host)) if is_plain_user(user, url.starts_with("https://")) => host,
            Some(_) => return None,
            None => authority,
        };
        Self::new(host, path)
    }
}

/// Whether `user`, what stands before the `@` of a URL, is read the same by every reader: git
/// decodes a `%` there before it looks for the host, and ends the host at other characters than a
/// browser. A password follows a `:` where `password` allows one.
pub(crate) fn is_plain_user(user: &str, password: bool) -> bool {
    let plain = |part: &str| {
        let allowed = |c: char| c.is_ascii_alphanumeric() || "._~-".contains(c);
        !part.is_empty() && !part.starts_with('-') && part.chars().all(allowed)
    };
    match user.split_once(':') {
        Some((user, secret)) => password && plain(user) && plain(secret),
        None => plain(user),
    }
}

/// What an entry covers: its place, and whether that is the parent of each repository it names.
fn covered(source: &str) -> Option<(Place, bool)> {
    let (host, path) = source.split_once('/')?;
    match path.strip_suffix("/*") {
        // `.git` ends the name of a repository alone: an owner's stays as it is written.
        Some(parent) => {
            let mut place = Place::new(host, &format!("{parent}/x"))?;
            place.path.pop();
            Some((place, true))
        }
        None => Some((Place::new(host, path)?, false)),
    }
}

/// Refuses what is no entry of the list.
pub(crate) fn check(source: &str) -> Result<(), CoreError> {
    covered(source).map(|_| ()).ok_or_else(|| {
        CoreError::Workspace(format!(
            "'{source}' is no trusted source: it takes a repository such as \
             github.com/hivevm/brood, or an owner's repositories such as 'github.com/hivevm/*'"
        ))
    })
}

/// Whether two entries cover the same.
pub(crate) fn same(a: &str, b: &str) -> bool {
    covered(a).is_some_and(|a| Some(a) == covered(b))
}

/// Whether two URLs name the same place, in any of the forms an entry matches.
pub(crate) fn same_place(a: &str, b: &str) -> bool {
    Place::of_url(a).is_some_and(|a| Some(a) == Place::of_url(b))
}

/// The entry of `list` that matches `url`; one that names the repository itself wins over its
/// owner's.
pub(crate) fn matching<'a>(list: &'a [Trusted], url: &str) -> Option<&'a Trusted> {
    let place = Place::of_url(url)?;
    let covers = |entry: &Trusted, owners: bool| match covered(&entry.source) {
        Some((named, false)) => !owners && named == place,
        Some((parent, true)) => {
            let above = place.path.split_last().map(|(_, above)| above);
            owners && parent.host == place.host && above == Some(parent.path.as_slice())
        }
        None => false,
    };
    list.iter()
        .find(|e| covers(e, false))
        .or_else(|| list.iter().find(|e| covers(e, true)))
}

#[cfg(test)]
mod tests {
    //! Verifies: SEC-logins-host-or-none-chosen
    use super::*;

    #[test]
    fn an_owner_whose_name_ends_in_git_is_no_other_owner() {
        let list = [Trusted {
            source: "git.example/a.git/*".into(),
            logins: Logins::HOST,
        }];
        assert!(matching(&list, "https://git.example/a/x").is_none());
        assert!(matching(&list, "https://git.example/a.git/x").is_some());
        assert!(!same("git.example/a.git/*", "git.example/a/*"));
    }

    fn list(entries: &[(&str, &str)]) -> Vec<Trusted> {
        let entry = |(source, logins): &(&str, &str)| Trusted {
            source: source.to_string(),
            logins: Logins::parse(logins).unwrap(),
        };
        entries.iter().map(entry).collect()
    }

    #[test]
    fn an_entry_matches_each_form_of_its_repositorys_url_and_nothing_in_doubt() {
        let one = list(&[("GitHub.com/hivevm/brood", "host")]);
        let owner = list(&[("github.com/hivevm/*", "host")]);
        for url in [
            "https://github.com/hivevm/brood",
            "https://github.com/hivevm/brood/",
            "https://github.com/hivevm/brood.git",
            "https://GITHUB.com/hivevm/brood.git",
            "https://me:token@github.com/hivevm/brood.git",
            "ssh://git@github.com/hivevm/brood.git",
            "git@github.com:hivevm/brood.git",
        ] {
            assert!(matching(&one, url).is_some(), "{url}");
            assert!(matching(&owner, url).is_some(), "{url}");
        }
        for url in [
            "http://github.com/hivevm/brood",
            "git://github.com/hivevm/brood",
            "file:///github.com/hivevm/brood",
            "ext::sh -c x github.com/hivevm/brood",
            "https://github.com@evil.example/hivevm/brood",
            "https://github.com.evil.example/hivevm/brood",
            "https://evil.example/github.com/hivevm/brood",
            "https://evil.example\\@github.com/hivevm/brood",
            "https://evil.example@x@github.com/hivevm/brood",
            "https://evil.example#@github.com/hivevm/brood",
            "https://evil.example?@github.com/hivevm/brood",
            "https://evil.example%2F@github.com/hivevm/brood",
            "https://@github.com/hivevm/brood",
            "ssh://git%40evil.example%2Fx@github.com/hivevm/brood",
            "ssh://git:x@github.com/hivevm/brood",
            "ssh://-oProxyCommand=x@github.com/hivevm/brood",
            "evil/b@github.com:hivevm/brood",
            "./b@github.com:hivevm/brood",
            "a:b@github.com:hivevm/brood",
            "https://github.com./hivevm/brood",
            "https://github.com:8443/hivevm/brood",
            "ssh://git@github.com:22/hivevm/brood",
            "git@github.com:/hivevm/brood",
            "https://github.com/hivevm/../evil/brood",
            "https://github.com/hivevm/./brood",
            "https://github.com//hivevm/brood",
            "https://github.com/hivevm/brood//",
            "https://github.com/hivevm/br%6fod",
            "https://github.com/hivevm/brood?x",
            "https://github.com/hivevm/brood#x",
            "https://github.com/hivevm/brood x",
            "https://github.com/Hivevm/brood",
            "https://github.com/hivevm/brood/deeper",
            "https://github.com/hivevm",
            "https://github.com/hivevm-evil/brood",
            "github.com/hivevm/brood",
            "/src/github.com/hivevm/brood",
        ] {
            assert!(matching(&one, url).is_none(), "{url}");
            assert!(matching(&owner, url).is_none(), "{url}");
        }
    }

    #[test]
    fn a_star_stands_for_one_last_segment_and_the_nearer_entry_wins() {
        let trusted = list(&[
            ("gitlab.com/team/*", "host:claude"),
            ("gitlab.com/team/public", "none"),
        ]);
        for (path, logins) in [
            ("team/app", Some("host:claude")),
            ("team/public", Some("none")),
            ("team/group/app", None),
            ("app", None),
        ] {
            let entry = matching(&trusted, &format!("https://gitlab.com/{path}"));
            let given = entry.map(|e| e.logins.to_string());
            assert_eq!(given.as_deref(), logins, "{path}");
        }
    }

    #[test]
    fn an_entry_names_a_path_below_a_host_with_a_star_at_its_end_alone() {
        for source in [
            "github.com/hivevm/brood",
            "github.com/hivevm/*",
            "git.example/a/b/*",
            "git.example/repo",
        ] {
            check(source).unwrap_or_else(|e| panic!("{source}: {e}"));
        }
        for source in [
            "",
            "*",
            "github.com",
            "github.com/",
            "github.com/*",
            "*/hivevm/brood",
            "*.example/a/b",
            "github.com/*/brood",
            "github.com/hivevm/*/x",
            "github.com/hivevm/br*",
            "github.com/hivevm/**",
            "github.com/hivevm//brood",
            "github.com/../brood",
            "github.com:22/hivevm/brood",
            "https://github.com/hivevm/brood",
            "git@github.com:hivevm/brood",
        ] {
            let error = check(source).unwrap_err().to_string();
            assert!(error.contains("no trusted source"), "{source}: {error}");
        }
        assert!(same("GitHub.com/a/b.git", "github.com/a/b"));
        assert!(!same("github.com/a/*", "github.com/a/b"));
    }
}
