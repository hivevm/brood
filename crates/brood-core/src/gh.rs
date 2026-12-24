//! `gh` placed into a Workspace from the copy this host keeps
//! (OPS-programs-installed-from-host-copies §7).

use std::io::Read;

use crate::{Backend, CoreError, host_copy};

/// Where `gh` lies in a container Brood brought it to.
pub const PATH: &str = "/usr/local/bin/gh";

/// The platform of `architecture`, as the engine names it, as the releases of `gh` name it.
pub fn platform(architecture: &str) -> Result<&'static str, String> {
    match architecture {
        "amd64" | "x86_64" => Ok("linux_amd64"),
        "arm64" | "aarch64" => Ok("linux_arm64"),
        other => Err(format!("gh has no release for the architecture '{other}'")),
    }
}

/// Places the `gh` of `copy` at `PATH` in `container`, as root.
pub async fn place<B: Backend>(
    backend: &B,
    container: &str,
    copy: host_copy::Copy,
) -> Result<(), String> {
    let unpack = tokio::task::spawn_blocking(move || packed(copy.file));
    let archive = unpack
        .await
        .map_err(|e| e.to_string())?
        .map_err(|e| format!("the host's copy of gh cannot be unpacked: {e}"))?;
    let failed = |e: CoreError| format!("gh did not reach the Workspace: {e}");
    // The folder is the image's where it has one, and keeps its mode; an engine need not make
    // the parents of an entry.
    let command = ["mkdir", "-p", "/usr/local/bin"].map(String::from).to_vec();
    let (code, output) = backend
        .run(container, command, Some("0".into()))
        .await
        .map_err(failed)?;
    if code != 0 {
        return Err(format!(
            "the Workspace makes no /usr/local/bin: {}",
            output.trim()
        ));
    }
    backend
        .upload(container, "/", archive)
        .await
        .map_err(failed)
}

/// The tar archive that puts the binary of `release`, an archive of `gh`, at `PATH`.
fn packed(release: impl Read) -> std::io::Result<Vec<u8>> {
    let mut release = tar::Archive::new(flate2::read::GzDecoder::new(release));
    for entry in release.entries()? {
        let mut entry = entry?;
        if entry.header().entry_type().is_file() && entry.path()?.ends_with("bin/gh") {
            let mut binary = Vec::new();
            entry.read_to_end(&mut binary)?;
            let mut builder = tar::Builder::new(Vec::new());
            crate::place::executable(&mut builder, PATH.trim_start_matches('/'), &binary)?;
            return builder.into_inner();
        }
    }
    Err(std::io::Error::other("it holds no bin/gh"))
}

#[cfg(test)]
mod tests {
    //! Verifies: OPS-programs-installed-from-host-copies
    use super::*;
    use crate::fake::FakeBackend;
    use std::io::{Seek, Write};

    /// A release of `gh` as GitHub packs it, its file at `path` holding `binary`.
    fn release(case: &str, path: &str, binary: &[u8]) -> host_copy::Copy {
        let gzip = flate2::write::GzEncoder::new(Vec::new(), flate2::Compression::fast());
        let mut builder = tar::Builder::new(gzip);
        for (path, content) in [("gh_2/LICENSE", &b"MIT"[..]), (path, binary)] {
            let mut header = tar::Header::new_gnu();
            header.set_size(content.len() as u64);
            header.set_mode(0o755);
            builder.append_data(&mut header, path, content).unwrap();
        }
        let bytes = builder.into_inner().unwrap().finish().unwrap();
        let name = format!("brood-gh-{case}-{}", std::process::id());
        let path = std::env::temp_dir().join(name);
        let mut file = std::fs::File::options()
            .create(true)
            .truncate(true)
            .read(true)
            .write(true)
            .open(&path)
            .unwrap();
        std::fs::remove_file(path).unwrap();
        file.write_all(&bytes).unwrap();
        file.rewind().unwrap();
        host_copy::Copy {
            file,
            version: "2".into(),
            unchecked: None,
        }
    }

    #[tokio::test]
    async fn the_binary_of_the_release_is_placed_as_root_for_every_user() {
        let backend = FakeBackend::default();
        let copy = release("placed", "gh_2/bin/gh", b"binary");
        place(&backend, "c", copy).await.unwrap();
        let uploads = backend.uploads.lock().unwrap();
        let mut archive = tar::Archive::new(&uploads[0][..]);
        let mut entries = archive.entries().unwrap();
        let mut entry = entries.next().unwrap().unwrap();
        assert_eq!(entry.path().unwrap().to_str(), Some("usr/local/bin/gh"));
        let header = entry.header();
        assert_eq!(header.mode().unwrap(), 0o755);
        assert_eq!((header.uid().unwrap(), header.gid().unwrap()), (0, 0));
        let mut content = String::new();
        entry.read_to_string(&mut content).unwrap();
        assert_eq!(content, "binary");
        assert!(entries.next().is_none());
        assert_eq!(backend.runs.lock().unwrap()[0].1.as_deref(), Some("0"));
    }

    #[tokio::test]
    async fn an_archive_without_gh_and_an_unknown_architecture_are_named() {
        let backend = FakeBackend::default();
        let copy = release("none", "gh_2/share/gh", b"");
        let why = place(&backend, "c", copy).await.unwrap_err();
        assert!(why.contains("it holds no bin/gh"), "{why}");
        assert!(backend.uploads.lock().unwrap().is_empty());
        assert_eq!(platform("arm64"), Ok("linux_arm64"));
        assert!(platform("riscv64").unwrap_err().contains("riscv64"));
    }
}
