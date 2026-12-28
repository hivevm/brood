//! What Brood's bind of `gh`'s `hosts.yml` alone rests on: `gh` writes that file in place.
//! Verifies: SEC-logins-host-or-none-chosen

use std::os::unix::fs::MetadataExt;
use std::process::Command;

/// A stand-in `hosts.yml` with two accounts, whose tokens are no tokens.
const HOSTS: &str = "github.com:
    users:
        alice:
            oauth_token: gho_standin_alice
        bob:
            oauth_token: gho_standin_bob
    git_protocol: https
    user: alice
    oauth_token: gho_standin_alice
";

// A later `gh` that writes `hosts.yml` by a rename gives it a new inode, so a bind of the file
// would keep the old one: this test then fails, and SEC-logins-host-or-none-chosen is revisited.
#[test]
fn gh_writes_its_hosts_file_in_place_so_a_bind_of_it_stays_shared() {
    if Command::new("gh").arg("--version").output().is_err() {
        eprintln!("skipped: no gh on the PATH");
        return;
    }
    let folder = std::env::temp_dir().join(format!("brood-gh-in-place-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&folder);
    std::fs::create_dir_all(&folder).unwrap();
    let hosts = folder.join("hosts.yml");
    std::fs::write(&hosts, HOSTS).unwrap();
    let inode = std::fs::metadata(&hosts).unwrap().ino();
    let switched = Command::new("gh")
        .args([
            "auth",
            "switch",
            "--hostname",
            "github.com",
            "--user",
            "bob",
        ])
        .env("GH_CONFIG_DIR", &folder)
        .env("GH_NO_UPDATE_NOTIFIER", "1")
        .env_remove("GH_TOKEN")
        .env_remove("GITHUB_TOKEN")
        .output()
        .unwrap();
    let said = String::from_utf8_lossy(&switched.stderr);
    assert!(switched.status.success(), "{said}");
    let text = std::fs::read_to_string(&hosts).unwrap();
    assert!(text.contains("user: bob"), "{text}");
    assert_eq!(std::fs::metadata(&hosts).unwrap().ino(), inode);
    let _ = std::fs::remove_dir_all(&folder);
}
