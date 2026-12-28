//! Lists the files of facet's browser bundle for `include_bytes!`, from the `SHA256SUMS` that comes
//! with the bundle (API-ui-through-local-http-api §6): an update of facet replaces the folder and
//! changes no code.

use std::fmt::Write;

fn main() {
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("web/vendor/facet");
    let sums = dir.join("SHA256SUMS");
    println!("cargo::rerun-if-changed={}", sums.display());
    let mut list = String::from("&[\n");
    for line in std::fs::read_to_string(&sums).unwrap().lines() {
        let (_, file) = line.split_once("  ").expect("a line of sha256sum");
        // Only what a page loads is served; the licences stay in the source.
        let kind = match file.rsplit_once('.').map(|(_, ext)| ext) {
            Some("js") => "text/javascript; charset=utf-8",
            Some("css") => "text/css; charset=utf-8",
            Some("woff2") => "font/woff2",
            _ => continue,
        };
        let path = dir.join(file);
        println!("cargo::rerun-if-changed={}", path.display());
        writeln!(
            list,
            "    ({:?}, {kind:?}, include_bytes!({:?})),",
            format!("/vendor/facet/{file}"),
            path.display()
        )
        .unwrap();
    }
    list.push(']');
    let out = std::path::PathBuf::from(std::env::var_os("OUT_DIR").unwrap()).join("facet.rs");
    std::fs::write(out, list).unwrap();
}
