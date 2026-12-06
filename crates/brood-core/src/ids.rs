//! The remote user of a Workspace bound from a host folder takes the host user's UID and GID in
//! the derived image, so that it writes into the folder and git takes the repository as its own
//! (ARC-host-ids-under-every-engine).

/// The host user's IDs, which the remote user takes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct HostIds {
    pub uid: u32,
    pub gid: u32,
}

impl HostIds {
    /// The IDs of this process's user, on Linux and where it is not root (§1); `None`
    /// elsewhere.
    pub fn of_this_user() -> Option<Self> {
        if !cfg!(target_os = "linux") {
            return None;
        }
        let ids = Self {
            uid: rustix::process::getuid().as_raw(),
            gid: rustix::process::getgid().as_raw(),
        };
        (ids.uid != 0).then_some(ids)
    }
}

/// Whether `user`, a name or a UID with an optional `:group`, is root, whose IDs never change
/// (§1).
pub fn is_root(user: &str) -> bool {
    matches!(user.split(':').next(), Some("root" | "0"))
}

/// The start of each line the script prints for what it keeps; the line goes on as the phase
/// `not-applied` (§5).
pub const KEPT: &str = "brood-kept: ";

/// Whether a line of `KEPT` says that the user kept its UID, so that it took none of the host
/// user's IDs that matter to a bind: its UID is held by another user, or the image lacks it.
pub fn kept_the_uid(line: &str) -> bool {
    // Only the script's own lines, which name the remote user first; a Feature's line is none.
    line.starts_with("the remote user ")
        && (line.contains("keeps the UID") || line.contains("keeps its IDs"))
}

/// The label of a derived image with the lines of `KEPT`, a JSON array, so that a Workspace
/// started from the image built before names them too (§5).
pub const KEPT_LABEL: &str = "brood.ids-kept";

/// The script that gives the user `$1`, a name or a UID with an optional `:group`, the UID `$2`
/// and the GID `$3` (§4, §5). `$4` is the
/// folder that holds `etc/`, empty in the container; a test passes a copy. It edits
/// `/etc/passwd` and `/etc/group` with `awk`, since some images lack `usermod`, and gives the
/// user's home to the new IDs.
pub const SCRIPT: &str = r#"set -e
user=${1%%:*} uid=$2 gid=$3 root=$4
# The user's line, by name, or by UID where the user is given as one.
line=$(awk -F: -v n="$user" '$1 == n || $3 == n { print; exit }' "$root/etc/passwd")
if [ -z "$line" ]; then
  echo "brood-kept: the remote user $user, which /etc/passwd does not name, keeps its IDs"
  exit 0
fi
user=$(echo "$line" | cut -d: -f1)
old_uid=$(echo "$line" | cut -d: -f3)
old_gid=$(echo "$line" | cut -d: -f4)
home=$(echo "$line" | cut -d: -f6)
if [ "$old_uid" = "$uid" ] && [ "$old_gid" = "$gid" ]; then exit 0; fi
if [ "$old_uid" != "$uid" ]; then
  other=$(awk -F: -v u="$uid" -v n="$user" '$3 == u && $1 != n { print $1; exit }' "$root/etc/passwd")
  if [ -n "$other" ]; then
    echo "brood-kept: the remote user $user keeps the UID $old_uid, since $other holds $uid"
    exit 0
  fi
fi
if [ "$old_gid" != "$gid" ]; then
  group=$(awk -F: -v g="$gid" '$3 == g { print $1; exit }' "$root/etc/group")
  # Another user whose primary group is the user's keeps it.
  sharing=$(awk -F: -v g="$old_gid" -v n="$user" '$4 == g && $1 != n { print $1; exit }' "$root/etc/passwd")
  if [ -n "$group" ]; then
    echo "brood-kept: the remote user $user keeps the GID $old_gid, since the group $group holds $gid"
    gid=$old_gid
  elif [ -n "$sharing" ]; then
    echo "brood-kept: the remote user $user keeps the GID $old_gid, which $sharing shares"
    gid=$old_gid
  fi
fi
# Rewrites the file $1 by the awk program $2, over the variables after it.
edit() {
  file=$1 program=$2
  shift 2
  awk -F: -v OFS=: "$@" "$program" "$file" > "$file.brood"
  cat "$file.brood" > "$file"
  rm -f "$file.brood"
}
edit "$root/etc/passwd" '$1 == n { $3 = u; $4 = g } { print }' -v n="$user" -v u="$uid" -v g="$gid"
if [ "$old_gid" != "$gid" ]; then
  edit "$root/etc/group" '$3 == o { $3 = g } { print }' -v o="$old_gid" -v g="$gid"
fi
if [ -z "$root" ] && [ -d "$home" ] && [ "$home" != / ]; then
  chown -R "$uid:$gid" "$home"
fi
"#;

#[cfg(test)]
mod tests {
    //! Verifies: ARC-host-ids-under-every-engine
    use super::*;
    use std::path::{Path, PathBuf};
    use std::process::Command;

    const PASSWD: &str = "root:x:0:0:root:/root:/bin/bash\n\
                          vscode:x:1000:1000::/home/vscode:/bin/bash\n\
                          other:x:1002:1002::/home/other:/bin/sh\n";
    const GROUP: &str = "root:x:0:\nvscode:x:1000:\nrustlang:x:999:vscode\nothers:x:1003:\n";

    /// A folder with a copy of `etc/passwd` and `etc/group`.
    fn root(case: &str) -> PathBuf {
        let root = std::env::temp_dir().join(format!("brood-ids-{case}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(root.join("etc")).unwrap();
        std::fs::write(root.join("etc/passwd"), PASSWD).unwrap();
        std::fs::write(root.join("etc/group"), GROUP).unwrap();
        root
    }

    fn run(root: &Path, user: &str, uid: u32, gid: u32) -> String {
        let out = Command::new("/bin/sh")
            .args(["-c", SCRIPT, "-", user])
            .arg(uid.to_string())
            .arg(gid.to_string())
            .arg(root)
            .output()
            .unwrap();
        assert!(out.status.success(), "{out:?}");
        String::from_utf8(out.stdout).unwrap()
    }

    fn read(root: &Path, file: &str) -> String {
        std::fs::read_to_string(root.join("etc").join(file)).unwrap()
    }

    #[test]
    fn the_user_takes_the_uid_and_gid_and_its_group_follows() {
        let root = root("take");
        assert_eq!(run(&root, "vscode", 1001, 1001), "");
        assert!(read(&root, "passwd").contains("vscode:x:1001:1001::/home/vscode:/bin/bash\n"));
        assert!(read(&root, "passwd").contains("other:x:1002:1002:"));
        assert!(read(&root, "group").contains("vscode:x:1001:\n"));
        assert!(read(&root, "group").contains("rustlang:x:999:vscode\n"));
    }

    #[test]
    fn the_same_ids_change_nothing() {
        let root = root("same");
        assert_eq!(run(&root, "vscode", 1000, 1000), "");
        assert_eq!(read(&root, "passwd"), PASSWD);
        assert_eq!(read(&root, "group"), GROUP);
    }

    #[test]
    fn a_uid_another_user_holds_keeps_everything_and_is_named() {
        let root = root("uid-taken");
        let out = run(&root, "vscode", 1002, 1002);
        assert!(
            out.starts_with(KEPT) && out.contains("other holds 1002"),
            "{out}"
        );
        assert_eq!(read(&root, "passwd"), PASSWD);
        assert_eq!(read(&root, "group"), GROUP);
    }

    #[test]
    fn a_gid_another_group_holds_keeps_the_users_group_and_is_named() {
        let root = root("gid-taken");
        let out = run(&root, "vscode", 1001, 1003);
        assert!(
            out.starts_with(KEPT) && out.contains("group others holds 1003"),
            "{out}"
        );
        assert!(read(&root, "passwd").contains("vscode:x:1001:1000:"));
        assert_eq!(read(&root, "group"), GROUP);
    }

    #[test]
    fn a_user_without_a_line_keeps_its_ids_and_is_named() {
        let root = root("missing");
        let out = run(&root, "nobody-here", 1001, 1001);
        assert!(
            out.starts_with(KEPT) && out.contains("nobody-here"),
            "{out}"
        );
        assert_eq!(read(&root, "passwd"), PASSWD);
    }

    #[test]
    fn a_user_given_by_uid_and_group_is_found_by_its_uid() {
        let root = root("by-uid");
        assert_eq!(run(&root, "1000:1000", 1001, 1001), "");
        assert!(read(&root, "passwd").contains("vscode:x:1001:1001:"));
    }

    #[test]
    fn a_primary_group_another_user_shares_stays_and_is_named() {
        let root = root("shared-group");
        std::fs::write(
            root.join("etc/passwd"),
            "vscode:x:1000:100::/home/vscode:/bin/sh\nbob:x:1004:100::/home/bob:/bin/sh\n",
        )
        .unwrap();
        std::fs::write(root.join("etc/group"), "users:x:100:\n").unwrap();
        let out = run(&root, "vscode", 1001, 1001);
        assert!(
            out.starts_with(KEPT) && out.contains("which bob shares"),
            "{out}"
        );
        assert!(read(&root, "passwd").contains("vscode:x:1001:100:"));
        assert_eq!(read(&root, "group"), "users:x:100:\n");
    }

    #[test]
    fn a_kept_uid_is_told_from_a_kept_gid() {
        let kept = |user: &str, uid: u32, gid: u32, case: &str| {
            let out = run(&root(case), user, uid, gid);
            out.lines()
                .filter_map(|l| l.strip_prefix(KEPT))
                .any(kept_the_uid)
        };
        assert!(kept("vscode", 1002, 1002, "kept-uid"));
        assert!(kept("nobody-here", 1001, 1001, "kept-missing"));
        assert!(!kept("vscode", 1001, 1003, "kept-gid"));
        assert!(!kept_the_uid(
            "the Feature x asks for y, which keeps the UID"
        ));
    }

    #[test]
    fn root_is_root_by_name_and_by_uid() {
        assert!(is_root("root") && is_root("0") && is_root("0:0") && is_root("root:root"));
        assert!(!is_root("vscode") && !is_root("1000:0"));
    }
}
