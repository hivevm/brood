//! The files and processes services in one process, after the test pattern of `handshake.rs`:
//! the real file system and commands of the user who runs the test, behind an in-memory duplex
//! stream in place of the Exec Tunnel. The test against a real container is in
//! `crates/brood-cli/tests/exec_tunnel.rs`.
//! Verifies: G-7

use std::time::Duration;

use brood_client::{ClientError, Connection, EntryKind, ExitStatus, Process, ProcessEvent};
use brood_server::{BroodService, Identity, serve};

async fn connection() -> Connection {
    let (client_end, server_end) = tokio::io::duplex(64 * 1024);
    let service = BroodService::new(brood_proto::PROTOCOL_VERSION, Identity::of_this_process());
    tokio::spawn(serve(server_end, service));
    Connection::connect(client_end).await.expect("handshake")
}

/// A fresh directory for one test, as an absolute path without `..`.
fn scratch(case: &str) -> String {
    let dir = std::env::temp_dir().join(format!("brood-fp-{case}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::canonicalize(dir).unwrap().display().to_string()
}

/// What a command printed on each stream, and how it ended, within 10 s.
async fn collect(process: &mut Process) -> (String, String, ExitStatus) {
    let read = async {
        let (mut out, mut err) = (String::new(), String::new());
        loop {
            match process.next().await.expect("process output") {
                Some(ProcessEvent::Stdout(d)) => out.push_str(&String::from_utf8_lossy(&d)),
                Some(ProcessEvent::Stderr(d)) => err.push_str(&String::from_utf8_lossy(&d)),
                Some(ProcessEvent::Exit(status)) => return (out, err, status),
                Some(ProcessEvent::TakenOver) => panic!("another client took the process over"),
                None => panic!("the process ended without an exit; out {out:?}, err {err:?}"),
            }
        }
    };
    tokio::time::timeout(Duration::from_secs(10), read)
        .await
        .expect("the process ended within 10 s")
}

fn argv(words: &[&str]) -> Vec<String> {
    words.iter().map(|w| w.to_string()).collect()
}

fn code(error: ClientError) -> tonic::Code {
    match error {
        ClientError::Call(status) => status.code(),
        other => panic!("expected a refused call, got {other}"),
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn a_written_file_reads_back_and_its_directory_lists_it() {
    let dir = scratch("write");
    let mut connection = connection().await;
    // Larger than one chunk, so the content crosses several messages each way.
    let content: Vec<u8> = (0..200_000u32).map(|i| (i % 251) as u8).collect();
    let path = format!("{dir}/sub/data.bin");
    let written = connection
        .write_file(&path, &content, 0o600, true)
        .await
        .expect("write");
    assert_eq!(written, content.len() as u64);
    assert_eq!(connection.read_file(&path).await.expect("read"), content);

    // From an open file, from its position on.
    let mut file = std::fs::File::open(&path).unwrap();
    std::io::Seek::seek(&mut file, std::io::SeekFrom::Start(7)).unwrap();
    let copy = format!("{dir}/copy.bin");
    let written = connection.write_file_from(&copy, file, 0o700).await;
    assert_eq!(
        written.expect("write from a file"),
        content.len() as u64 - 7
    );
    assert_eq!(std::fs::read(&copy).unwrap(), content[7..]);
    std::fs::remove_file(&copy).unwrap();

    let entries = connection
        .list_dir(&format!("{dir}/sub"))
        .await
        .expect("list");
    assert_eq!(entries.len(), 1);
    assert_eq!(entries[0].name, "data.bin");
    assert_eq!(entries[0].kind, EntryKind::File);
    assert_eq!(entries[0].size, content.len() as u64);
    assert_eq!(entries[0].mode, 0o600);
    let parent = connection.list_dir(&dir).await.expect("list the parent");
    assert_eq!(parent[0].kind, EntryKind::Directory);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_path_outside_the_root_or_relative_is_refused_not_read() {
    let mut connection = connection().await;
    for path in [
        "/../../etc/hostname",
        "/tmp/../etc/hostname",
        "etc/hostname",
    ] {
        let error = connection.read_file(path).await.unwrap_err();
        assert_eq!(code(error), tonic::Code::InvalidArgument, "{path}");
    }
    let missing = connection.read_file("/no/such/file").await.unwrap_err();
    assert_eq!(code(missing), tonic::Code::NotFound);
    let directory = connection.read_file("/").await.unwrap_err();
    assert_eq!(code(directory), tonic::Code::FailedPrecondition);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_command_reports_both_streams_and_its_exit_status() {
    let mut connection = connection().await;
    let mut process = connection
        .run(
            &argv(&["sh", "-c", "echo out; echo err >&2; exit 3"]),
            &[],
            "",
        )
        .await
        .expect("run");
    let (out, err, status) = collect(&mut process).await;
    assert_eq!(out, "out\n");
    assert_eq!(err, "err\n");
    assert_eq!(status, ExitStatus { code: 3, signal: 0 });
}

#[tokio::test(flavor = "multi_thread")]
async fn a_command_reads_its_input_and_runs_with_env_and_cwd() {
    let dir = scratch("cwd");
    let mut connection = connection().await;
    let env = [("BROOD_X".to_string(), "x".to_string())];
    let mut process = connection
        .run(
            &argv(&["sh", "-c", "read line; echo \"$line $BROOD_X $(pwd)\""]),
            &env,
            &dir,
        )
        .await
        .expect("run");
    let control = process.control();
    control.write(b"typed\n").await.expect("stdin");
    control.close_stdin().await.expect("close stdin");
    let (out, _, status) = collect(&mut process).await;
    assert_eq!(out, format!("typed x {dir}\n"));
    assert_eq!(status.code, 0);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_stopped_command_ends_and_reports_its_signal() {
    let mut connection = connection().await;
    let mut process = connection
        .run(&argv(&["sh", "-c", "echo started; exec sleep 30"]), &[], "")
        .await
        .expect("run");
    match process.next().await.expect("output") {
        Some(ProcessEvent::Stdout(data)) => assert_eq!(data, b"started\n"),
        other => panic!("expected the start, got {other:?}"),
    }
    process.control().signal(15).await.expect("signal");
    let (_, _, status) = collect(&mut process).await;
    assert_eq!(
        status,
        ExitStatus {
            code: 0,
            signal: 15
        }
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn an_unknown_program_is_refused() {
    let mut connection = connection().await;
    let error = match connection
        .run(&argv(&["brood-no-such-program"]), &[], "")
        .await
    {
        Ok(_) => panic!("started a program that does not exist"),
        Err(e) => e,
    };
    assert_eq!(code(error), tonic::Code::NotFound);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_link_lists_as_a_link_and_a_missing_parent_is_not_made_unasked() {
    let dir = scratch("link");
    std::os::unix::fs::symlink("/etc", format!("{dir}/to-etc")).unwrap();
    let mut connection = connection().await;
    let entries = connection.list_dir(&dir).await.expect("list");
    assert_eq!(entries[0].kind, EntryKind::Symlink);
    let error = connection
        .write_file(&format!("{dir}/no/such/file"), b"x", 0, false)
        .await
        .unwrap_err();
    assert_eq!(code(error), tonic::Code::NotFound);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_command_through_the_login_shell_keeps_its_arguments() {
    let mut connection = connection().await;
    let mut process = connection
        .run_in_login_shell(&argv(&["printf", "[%s]", "a b", "$HOME", "'c'"]), &[], "")
        .await
        .expect("run");
    let (out, _, status) = collect(&mut process).await;
    assert_eq!(out, "[a b][$HOME]['c']");
    assert_eq!(status.code, 0);

    let mut missing = connection
        .run_in_login_shell(&argv(&["brood-no-such-program"]), &[], "")
        .await
        .expect("run");
    let (_, _, status) = collect(&mut missing).await;
    assert_eq!(status.code, 127);
}
