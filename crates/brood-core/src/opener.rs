//! Opens a URL in the host's browser (API-host-browser-opened-on-request §1).

use std::process::{Command, Stdio};

/// Opens URLs; the daemon, `brood launch`, and `brood serve` each hold one, and a test its own.
pub type Opener = std::sync::Arc<dyn Fn(&str) -> Result<(), String> + Send + Sync>;

/// The opener of the host: the program `BROWSER` names, else `xdg-open` on Linux and `open` on
/// macOS, started detached with its output dropped.
pub fn host() -> Opener {
    std::sync::Arc::new(|url| {
        checked(url)?;
        open_with(&program(std::env::var("BROWSER").ok()), url)
    })
}

/// Refuses any URL but one of `http` or `https`: a URL may come from a repository's files or from
/// what a program in the Workspace prints, and the host's opener reads other schemes and flags
/// (API-host-browser-opened-on-request §1).
pub fn checked(url: &str) -> Result<(), String> {
    let lower = url.to_ascii_lowercase();
    let web = (lower.starts_with("http://") || lower.starts_with("https://"))
        && !url.chars().any(|c| c.is_whitespace() || c.is_control());
    if web {
        Ok(())
    } else {
        Err(format!(
            "'{url}' is no http or https URL, so brood does not open it"
        ))
    }
}

/// The program that opens a URL, from `BROWSER` where it is set.
fn program(browser: Option<String>) -> String {
    match browser.filter(|b| !b.trim().is_empty()) {
        // `BROWSER` may list several, separated by colons; the first is taken.
        Some(list) => list
            .split(':')
            .next()
            .unwrap_or_default()
            .trim()
            .to_string(),
        None if cfg!(target_os = "macos") => "open".into(),
        None => "xdg-open".into(),
    }
}

fn open_with(program: &str, url: &str) -> Result<(), String> {
    // A `%s` in the program's words stands for the URL, as `BROWSER` allows.
    let mut words = program.split_whitespace();
    let first = words.next().ok_or("no program opens a browser")?;
    let mut command = Command::new(first);
    let mut placed = false;
    for word in words {
        if word.contains("%s") {
            command.arg(word.replace("%s", url));
            placed = true;
        } else {
            command.arg(word);
        }
    }
    if !placed {
        command.arg(url);
    }
    command
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null());
    let mut child = command
        .spawn()
        .map_err(|e| format!("{first} did not start to open {url}: {e}"))?;
    // Reaped on a thread of its own, so that no zombie stays behind.
    std::thread::spawn(move || {
        let _ = child.wait();
    });
    Ok(())
}

#[cfg(test)]
mod tests {
    //! Verifies: API-host-browser-opened-on-request G-27
    use super::*;

    #[test]
    fn only_a_web_url_is_opened() {
        assert!(checked("http://localhost:5173").is_ok());
        assert!(checked("HTTPS://example.org/a?b=c").is_ok());
        for bad in [
            "file:///etc/passwd",
            "--new-window=x",
            "vscode://x",
            "http://a b",
            "javascript:alert(1)",
        ] {
            assert!(checked(bad).is_err(), "{bad}");
        }
    }

    #[test]
    fn browser_names_the_program_and_its_first_entry_counts() {
        assert_eq!(program(Some("firefox:chromium".into())), "firefox");
        assert_eq!(program(Some("  ".into())), program(None));
        let fallback = if cfg!(target_os = "macos") {
            "open"
        } else {
            "xdg-open"
        };
        assert_eq!(program(None), fallback);
    }

    #[test]
    fn a_program_is_given_the_url_where_its_percent_s_stands_or_last() {
        let dir = std::env::temp_dir().join(format!("brood-opener-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let script = dir.join("browser");
        std::fs::write(&script, "printf '%s|' \"$@\" > \"$0.out\"\n").unwrap();
        let out = dir.join("browser.out");
        let seen = |program: &str| {
            let _ = std::fs::remove_file(&out);
            open_with(program, "http://localhost:1420").unwrap();
            let deadline = std::time::Instant::now() + std::time::Duration::from_secs(5);
            while std::fs::read_to_string(&out).map_or(true, |t| t.is_empty())
                && std::time::Instant::now() < deadline
            {
                std::thread::sleep(std::time::Duration::from_millis(20));
            }
            std::fs::read_to_string(&out).unwrap()
        };
        // `sh` reads the script. Run as a program itself, it fails with "Text file busy" where a
        // child that another test forks just then still holds the file open for writing.
        let path = format!("sh {}", script.display());
        assert_eq!(seen(&path), "http://localhost:1420|");
        assert_eq!(
            seen(&format!("{path} --new-tab=%s -x")),
            "--new-tab=http://localhost:1420|-x|"
        );
        let error = open_with("brood-no-such-browser", "http://x").unwrap_err();
        assert!(error.contains("brood-no-such-browser"), "{error}");
    }
}
