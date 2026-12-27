//! Embeds the Brood Server for both musl targets where `BROOD_EMBED_SERVER_DIR` is set
//! (OPS-release-is-one-static-archive §5). It writes `servers.rs` into `OUT_DIR`, which
//! `place::EMBEDDED` includes: a table of each target and the bytes of
//! `$BROOD_EMBED_SERVER_DIR/<target>/brood-server`, or an empty table where the variable is unset.

use std::path::Path;

/// The variable that names the directory of the binaries to embed.
const VARIABLE: &str = "BROOD_EMBED_SERVER_DIR";
/// The targets of the Brood Server; `place::target_for` names the same.
const TARGETS: [&str; 2] = ["x86_64-unknown-linux-musl", "aarch64-unknown-linux-musl"];

fn main() {
    println!("cargo:rerun-if-env-changed={VARIABLE}");
    println!("cargo:rerun-if-changed=build.rs");
    let mut table = String::from("&[\n");
    if let Some(dir) = std::env::var_os(VARIABLE) {
        let dir = Path::new(&dir);
        if !dir.is_absolute() {
            fail(&format!(
                "{VARIABLE} must name an absolute path, not {}",
                dir.display()
            ));
        }
        for target in TARGETS {
            let binary = dir.join(target).join("brood-server");
            println!("cargo:rerun-if-changed={}", binary.display());
            if !binary.is_file() {
                fail(&format!(
                    "{VARIABLE} names no Brood Server for {target} at {}; build it with \
                     scripts/build-server.sh",
                    binary.display()
                ));
            }
            let Some(path) = binary.to_str() else {
                fail(&format!("the path {} is not UTF-8", binary.display()));
            };
            table.push_str(&format!("    ({target:?}, include_bytes!({path:?})),\n"));
        }
    }
    table.push(']');
    let out =
        Path::new(&std::env::var_os("OUT_DIR").expect("cargo sets OUT_DIR")).join("servers.rs");
    std::fs::write(&out, table).expect("OUT_DIR is writable");
}

/// Ends the build with `message`.
fn fail(message: &str) -> ! {
    eprintln!("error: {message}");
    std::process::exit(1);
}
