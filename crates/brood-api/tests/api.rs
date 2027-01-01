//! The API of `brood serve` in one process: a Backend that keeps its containers in memory, and
//! whose exec reaches a Brood Server in this process over an in-memory stream, so that a
//! terminal runs the real login shell of the user who runs the test. The test against a real
//! container is in `tests/engine.rs`.
//! Verifies: G-36 API-ui-through-local-http-api

#[path = "../../brood-client/tests/common/mod.rs"]
mod common;

mod page;
#[path = "../../brood-core/src/source_files.rs"]
mod source_files;
mod wait;

use std::collections::HashMap;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use brood_core::{
    Backend, ContainerInfo, ContainerSpec, ContainerSummary, CoreError, ImageInfo, Tunnel,
};
use common::free_port;
use futures_util::{SinkExt, StreamExt};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio_tungstenite::tungstenite::client::IntoClientRequest;
use tokio_tungstenite::tungstenite::{Error as WsError, Message};

/// The containers of a test, shared with the server.
#[derive(Clone, Default)]
struct Fake {
    /// From when each log was followed, in seconds since the Unix epoch.
    followed_since: Arc<Mutex<Vec<i64>>>,
    containers: Arc<Mutex<Vec<ContainerSummary>>>,
    /// The engine fails every call to list.
    down: Arc<std::sync::atomic::AtomicBool>,
    /// The exit code of every helper container, and what it printed: a clone that fails.
    helper: Arc<Mutex<(i64, String)>>,
    /// The `forwardPorts` every container's label records.
    ports: Arc<Mutex<Vec<u16>>>,
    /// The ports' attributes every container records, in place of ignoring each found port.
    attributes: Arc<Mutex<Option<brood_core::PortsAttributes>>>,
    /// Labels every container carries beside its name and source, such as `brood.app-ports`.
    labels: Arc<Mutex<HashMap<String, String>>>,
    /// The Workspace's folder, in place of the scratch folder's `work`.
    folder: Arc<Mutex<Option<std::path::PathBuf>>>,
    /// The host binds every container keeps, as (source, target).
    binds: Arc<Mutex<Vec<(String, String)>>>,
    /// The URLs `brood serve` opened in the host's browser.
    opened: Arc<Mutex<Vec<String>>>,
    /// How many Exec Tunnels fail to open before one opens.
    tunnel_failures: Arc<std::sync::atomic::AtomicU32>,
    /// The Brood Server hangs: the relay reaches it, and it never answers.
    hangs: Arc<std::sync::atomic::AtomicBool>,
    /// The one Brood Server every tunnel reaches, with its Sessions, made by the first tunnel.
    server: Arc<std::sync::OnceLock<Arc<brood_server::BroodService>>>,
    /// The containers of the engine beside the Workspaces, which Brood did not start.
    others: Arc<Mutex<Vec<brood_core::ContainerEntry>>>,
    /// What was asked of `others`, such as `stop id-db`, in order.
    changes: Arc<Mutex<Vec<String>>>,
    /// The ids of those among `others` the engine removes once they stop.
    removed_once_stopped: Arc<Mutex<Vec<String>>>,
    /// How long each count of a container's use takes, as the engine's two samples do.
    count_takes: Arc<Mutex<Duration>>,
    /// The volumes of the engine, and the size of each the engine measured.
    volumes: Arc<Mutex<Vec<brood_core::VolumeEntry>>>,
    sizes: Arc<Mutex<HashMap<String, i64>>>,
    /// The variables of each container created, in order.
    created: Arc<Mutex<Vec<Vec<String>>>>,
    /// The networks of the engine.
    networks: Arc<Mutex<Vec<brood_core::NetworkEntry>>>,
    /// The containers whose storage was measured, in order, and whether the engine fails it.
    measured: Arc<Mutex<Vec<String>>>,
    measure_fails: Arc<std::sync::atomic::AtomicBool>,
    /// The folders that hold the engine's data.
    data_folders: Arc<Mutex<Vec<std::path::PathBuf>>>,
    /// The CPUs the engine reports; 0 where it reports none.
    cpus: Arc<std::sync::atomic::AtomicU64>,
    /// The log of `id-alpha`, once the test writes a line to it; until then, each log is one line.
    log: Log,
}

/// A container's log as the engine keeps it: each part of a line with its stream and the time the
/// engine gave it, in nanoseconds since the Unix epoch. A reader gets the parts of a second and
/// later, in the order they were kept, each after its time as `timestamps` writes it, and then
/// waits for the next.
#[derive(Clone, Default)]
struct Log(Arc<LogState>);

#[derive(Default)]
struct LogState {
    /// `None` until the first line is written.
    lines: Mutex<Option<Vec<Part>>>,
    /// How many lines some reader took and then asked for the next, or let go of.
    handled: std::sync::atomic::AtomicUsize,
    /// How many readers are open, and how many were opened.
    readers: std::sync::atomic::AtomicUsize,
    opened: std::sync::atomic::AtomicUsize,
    /// Whether every reader waits before it gives a line, as an engine that is slow to answer.
    held: std::sync::atomic::AtomicBool,
    /// Whether every reader ends where it has no line to give, as an engine that ends the stream.
    ended: std::sync::atomic::AtomicBool,
    written: tokio::sync::Notify,
}

/// The seconds since the Unix epoch.
fn seconds_now() -> i64 {
    let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH);
    now.unwrap().as_secs() as i64
}

/// A part of a line of a `Log`.
#[derive(Clone)]
struct Part {
    nanos: i128,
    text: String,
    error: bool,
    /// Whether the line ends with it.
    ends: bool,
}

/// The longest part of a line Docker keeps; a longer line is kept in parts.
const ENGINE_PART: usize = 16 * 1024;

/// `nanos` since the Unix epoch in RFC 3339, as Docker's `timestamps` writes it: UTC, with nine
/// digits of the second.
fn rfc3339(nanos: i128) -> String {
    let (seconds, fraction) = (
        nanos.div_euclid(1_000_000_000),
        nanos.rem_euclid(1_000_000_000),
    );
    let (days, rest) = (seconds.div_euclid(86_400), seconds.rem_euclid(86_400));
    // Howard Hinnant's `civil_from_days`.
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = doy - (153 * mp + 2) / 5 + 1;
    let month = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = yoe + era * 400 + i128::from(month <= 2);
    format!(
        "{year:04}-{month:02}-{day:02}T{:02}:{:02}:{:02}.{fraction:09}Z",
        rest / 3600,
        rest / 60 % 60,
        rest % 60
    )
}

impl Log {
    /// Writes `line` now, and returns how many lines the log holds, with the second it was written
    /// in.
    fn write(&self, line: &str) -> (usize, i64) {
        let times = self.write_parts(line, false);
        let lines = self.0.lines.lock().unwrap().as_ref().unwrap().len();
        (lines, times[0].div_euclid(1_000_000_000) as i64)
    }

    /// Writes `line` to standard error where `error`, else to standard output, now, in parts of at
    /// most 16 KiB, as Docker keeps a long one; returns the time of each part.
    fn write_parts(&self, line: &str, error: bool) -> Vec<i128> {
        let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH);
        let mut nanos = now.unwrap().as_nanos() as i128;
        let mut lines = self.0.lines.lock().unwrap();
        let lines = lines.get_or_insert_default();
        // Each part has a time of its own, after the one before.
        if let Some(last) = lines.iter().map(|p| p.nanos).max() {
            nanos = nanos.max(last + 1);
        }
        let texts: Vec<&str> = if line.is_empty() {
            vec![""]
        } else {
            (0..line.len())
                .step_by(ENGINE_PART)
                .map(|at| &line[at..line.len().min(at + ENGINE_PART)])
                .collect()
        };
        let mut times = Vec::new();
        for (n, text) in texts.iter().enumerate() {
            lines.push(Part {
                nanos: nanos + n as i128,
                text: text.to_string(),
                error,
                ends: n + 1 == texts.len(),
            });
            times.push(nanos + n as i128);
        }
        self.0.written.notify_waiters();
        times
    }

    /// Keeps `line` of standard error where `error`, else of standard output, with the time
    /// `nanos`, after every part kept before, whatever their times.
    fn write_at(&self, nanos: i128, line: &str, error: bool) {
        let mut lines = self.0.lines.lock().unwrap();
        lines.get_or_insert_default().push(Part {
            nanos,
            text: line.to_string(),
            error,
            ends: true,
        });
        self.0.written.notify_waiters();
    }

    /// Keeps `text` now as a part of standard output that ends its line where `ends`, as Docker
    /// keeps the parts of a long line; returns how many parts the log holds.
    fn write_part(&self, text: &str, ends: bool) -> usize {
        let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH);
        let mut lines = self.0.lines.lock().unwrap();
        let lines = lines.get_or_insert_default();
        let last = lines.iter().map(|p| p.nanos + 1).max().unwrap_or(0);
        lines.push(Part {
            nanos: (now.unwrap().as_nanos() as i128).max(last),
            text: text.to_string(),
            error: false,
            ends,
        });
        self.0.written.notify_waiters();
        lines.len()
    }

    /// Opens the log before any line is written, as a running container's is: a reader waits for
    /// its first line, rather than reading the one line of a log nobody writes.
    fn open(&self) {
        self.0.lines.lock().unwrap().get_or_insert_default();
    }

    /// Holds every reader before its next line, or lets them go on.
    fn hold(&self, held: bool) {
        self.0.held.store(held, std::sync::atomic::Ordering::SeqCst);
        self.0.written.notify_waiters();
    }

    /// Ends every reader where it has no line to give, or lets them wait for the next again.
    fn end(&self, ended: bool) {
        self.0
            .ended
            .store(ended, std::sync::atomic::Ordering::SeqCst);
        self.0.written.notify_waiters();
    }

    /// How many readers were opened in all.
    fn openings(&self) -> usize {
        self.0.opened.load(std::sync::atomic::Ordering::SeqCst)
    }

    /// Waits until no reader is open.
    async fn closed(&self) {
        let open = || self.0.readers.load(std::sync::atomic::Ordering::SeqCst);
        wait::until("a reader stays open", async || open() == 0).await;
    }

    /// Waits until `readers` readers were opened in all.
    async fn opened(&self, readers: usize) {
        let opened = || self.0.opened.load(std::sync::atomic::Ordering::SeqCst);
        let what = format!("{readers} readers were not opened");
        wait::until(&what, async || opened() >= readers).await;
    }

    /// A reader of the lines written in `since` or later, once a line was written.
    fn read_from(&self, since: i64) -> Option<brood_core::LogStream> {
        self.0.lines.lock().unwrap().as_ref()?;
        let reader = Reader {
            log: self.clone(),
            at: 0,
        };
        self.0
            .readers
            .fetch_add(1, std::sync::atomic::Ordering::SeqCst);
        self.0
            .opened
            .fetch_add(1, std::sync::atomic::Ordering::SeqCst);
        Some(Box::pin(futures_util::stream::unfold(
            reader,
            move |mut reader| async move {
                reader.done();
                loop {
                    let log = reader.log.0.clone();
                    let written = log.written.notified();
                    tokio::pin!(written);
                    written.as_mut().enable();
                    let next = (!log.held.load(std::sync::atomic::Ordering::SeqCst))
                        .then(|| log.lines.lock().unwrap().as_ref()?.get(reader.at).cloned())
                        .flatten();
                    if let Some(next) = next {
                        reader.at += 1;
                        if next.nanos.div_euclid(1_000_000_000) < i128::from(since) {
                            continue;
                        }
                        let end = if next.ends { "\n" } else { "" };
                        let bytes = format!("{} {}{end}", rfc3339(next.nanos), next.text);
                        let bytes = bytes.into_bytes();
                        let part = if next.error {
                            brood_core::LogPart::Stderr(bytes)
                        } else {
                            brood_core::LogPart::Stdout(bytes)
                        };
                        return Some((Ok(part), reader));
                    }
                    if log.ended.load(std::sync::atomic::Ordering::SeqCst) {
                        return None;
                    }
                    written.await;
                }
            },
        )))
    }

    /// Waits until some reader has handled the first `lines` lines, or none is open to read them.
    async fn handled(&self, lines: usize) {
        let state = &self.0;
        let open = || state.readers.load(std::sync::atomic::Ordering::SeqCst) > 0;
        let handled = || state.handled.load(std::sync::atomic::Ordering::SeqCst);
        let what = format!("no reader handled {lines} lines");
        wait::until(&what, async || !open() || handled() >= lines).await;
    }
}

/// A reader of a `Log`, past the lines before `at`.
struct Reader {
    log: Log,
    at: usize,
}

impl Reader {
    fn done(&self) {
        let handled = &self.log.0.handled;
        handled.fetch_max(self.at, std::sync::atomic::Ordering::SeqCst);
    }
}

impl Drop for Reader {
    fn drop(&mut self) {
        self.done();
        let readers = &self.log.0.readers;
        readers.fetch_sub(1, std::sync::atomic::Ordering::SeqCst);
    }
}

impl Fake {
    fn with(workspaces: &[(&str, &str, &str)]) -> Self {
        let fake = Self::default();
        *fake.containers.lock().unwrap() = workspaces
            .iter()
            .map(|(name, source, state)| ContainerSummary {
                id: format!("id-{name}"),
                labels: HashMap::from([
                    ("brood.workspace".to_string(), name.to_string()),
                    ("brood.source".to_string(), source.to_string()),
                ]),
                state: state.to_string(),
            })
            .collect();
        fake
    }

    /// Keeps what is asked of any container, so that a test sees what must not be asked too.
    fn change(&self, verb: &str, container: &str) {
        let change = format!("{verb} {container}");
        self.changes.lock().unwrap().push(change);
    }

    fn set_state(&self, name: &str, state: &str) {
        for c in self.containers.lock().unwrap().iter_mut() {
            if c.labels["brood.workspace"] == name {
                c.state = state.into();
            }
        }
    }
}

impl Backend for Fake {
    async fn list(&self, label: &str) -> Result<Vec<ContainerSummary>, CoreError> {
        if self.down.load(std::sync::atomic::Ordering::SeqCst) {
            return Err(CoreError::Engine("the engine is down".into()));
        }
        let containers = self.containers.lock().unwrap();
        Ok(containers
            .iter()
            .filter(|c| c.labels.contains_key(label))
            .cloned()
            .collect())
    }
    async fn containers(&self) -> Result<Vec<brood_core::ContainerEntry>, CoreError> {
        if self.down.load(std::sync::atomic::Ordering::SeqCst) {
            return Err(CoreError::Engine("the engine is down".into()));
        }
        let workspaces = self.containers.lock().unwrap().clone();
        Ok(workspaces
            .into_iter()
            .map(|c| brood_core::ContainerEntry {
                name: c.labels.get("brood.workspace").cloned().unwrap_or_default(),
                id: c.id,
                state: c.state,
                labels: c.labels,
                ..Default::default()
            })
            .chain(self.others.lock().unwrap().iter().cloned())
            .collect())
    }
    async fn volumes(&self) -> Result<Vec<brood_core::VolumeEntry>, CoreError> {
        if self.down.load(std::sync::atomic::Ordering::SeqCst) {
            return Err(CoreError::Engine("the engine is down".into()));
        }
        Ok(self.volumes.lock().unwrap().clone())
    }
    async fn networks(&self) -> Result<Vec<brood_core::NetworkEntry>, CoreError> {
        if self.down.load(std::sync::atomic::Ordering::SeqCst) {
            return Err(CoreError::Engine("the engine is down".into()));
        }
        Ok(self.networks.lock().unwrap().clone())
    }
    async fn volume_sizes(&self) -> Result<HashMap<String, i64>, CoreError> {
        Ok(self.sizes.lock().unwrap().clone())
    }
    async fn tail_logs(&self, _: &str, lines: usize) -> Result<brood_core::LogStream, CoreError> {
        let parts = [
            brood_core::LogPart::Stdout(format!("the last {lines} lines\n").into_bytes()),
            brood_core::LogPart::Stderr(b"a warning\n".to_vec()),
        ];
        Ok(Box::pin(futures_util::stream::iter(parts.map(Ok))))
    }
    async fn build(
        &self,
        _: Vec<u8>,
        _: &brood_core::BuildRequest,
        _: &(dyn Fn(String) + Send + Sync),
    ) -> Result<(), CoreError> {
        unreachable!("the API's tests start no Definition with a build")
    }
    async fn download_stream(
        &self,
        _: &str,
        _: &str,
    ) -> Result<Option<brood_core::Archive>, CoreError> {
        unreachable!("the API's tests start no Definition with a build")
    }
    async fn link_target(&self, _: &str, _: &str) -> Result<Option<String>, CoreError> {
        // No path in the volume of the clones is a symbolic link.
        Ok(None)
    }
    async fn pull(&self, _: &str) -> Result<(), CoreError> {
        Ok(())
    }
    async fn image(&self, _: &str) -> Result<Option<ImageInfo>, CoreError> {
        Ok(Some(ImageInfo::default()))
    }
    async fn commit(&self, _: &str, _: &str, _: &str, _: ImageInfo) -> Result<(), CoreError> {
        Ok(())
    }
    async fn create(&self, spec: ContainerSpec) -> Result<String, CoreError> {
        self.created.lock().unwrap().push(spec.env.clone());
        let mut containers = self.containers.lock().unwrap();
        let id = format!("new{}", containers.len());
        containers.push(ContainerSummary {
            id: id.clone(),
            labels: spec.labels,
            state: "created".into(),
        });
        Ok(id)
    }
    async fn start(&self, container: &str) -> Result<(), CoreError> {
        self.change("start", container);
        for c in self.containers.lock().unwrap().iter_mut() {
            if c.id == container {
                c.state = "running".into();
            }
        }
        Ok(())
    }
    async fn inspect(&self, container: &str) -> Result<ContainerInfo, CoreError> {
        Ok(ContainerInfo {
            id: container.into(),
            architecture: "amd64".into(),
            working_dir: self
                .folder
                .lock()
                .unwrap()
                .clone()
                .unwrap_or_else(|| scratch().join("work"))
                .display()
                .to_string(),
            forward_ports: self.ports.lock().unwrap().clone(),
            // The test's own ports, and those of the tests beside it, listen on this machine,
            // where the in-process server finds them: only the named ports are forwarded.
            ports_attributes: self.attributes.lock().unwrap().clone().unwrap_or(
                brood_core::PortsAttributes {
                    entries: Vec::new(),
                    other: Some(brood_core::PortAttributes {
                        on_auto_forward: brood_core::OnAutoForward::Ignore,
                        ..Default::default()
                    }),
                },
            ),
            labels: self.labels.lock().unwrap().clone(),
            binds: self.binds.lock().unwrap().clone(),
            ..Default::default()
        })
    }
    async fn upload(&self, _: &str, _: &str, _: Vec<u8>) -> Result<(), CoreError> {
        Ok(())
    }
    // Rootless, so that a root user keeps Claude Code's login (OPS-claude-data-kept-per-workspace
    // §4).
    async fn rootless(&self) -> Result<bool, CoreError> {
        Ok(true)
    }
    async fn capacity(&self) -> Result<brood_core::Capacity, CoreError> {
        if self.down.load(std::sync::atomic::Ordering::SeqCst) {
            return Err(CoreError::Engine("connection refused".into()));
        }
        Ok(brood_core::Capacity {
            cpus: self.cpus.load(std::sync::atomic::Ordering::SeqCst),
            memory: 8 << 30,
        })
    }
    async fn usage(&self, _: &str) -> Result<brood_core::Usage, CoreError> {
        let takes = *self.count_takes.lock().unwrap();
        tokio::time::sleep(takes).await;
        Ok(brood_core::Usage {
            cpu_percent: Some(12.5),
            memory: Some(256 << 20),
            memory_limit: Some(8 << 30),
            pids: Some(9),
            ..Default::default()
        })
    }
    async fn data_folders(&self) -> Result<Vec<std::path::PathBuf>, CoreError> {
        if self.down.load(std::sync::atomic::Ordering::SeqCst) {
            return Err(CoreError::Engine("connection refused".into()));
        }
        Ok(self.data_folders.lock().unwrap().clone())
    }
    async fn storage(&self, container: &str) -> Result<Option<brood_core::Storage>, CoreError> {
        self.measured.lock().unwrap().push(container.into());
        if self.measure_fails.load(std::sync::atomic::Ordering::SeqCst) {
            return Err(CoreError::Engine("the measurement timed out".into()));
        }
        Ok(Some(brood_core::Storage {
            writable: Some(4096),
            total: None,
        }))
    }
    async fn keep_id(&self) -> Result<bool, CoreError> {
        Ok(false)
    }
    async fn selinux(&self) -> Result<bool, CoreError> {
        Ok(false)
    }
    async fn create_volume(&self, _: &str, _: &HashMap<String, String>) -> Result<(), CoreError> {
        Ok(())
    }
    async fn remove_volume(&self, name: &str) -> Result<(), CoreError> {
        self.changes
            .lock()
            .unwrap()
            .push(format!("remove volume {name}"));
        self.volumes.lock().unwrap().retain(|v| v.name != name);
        Ok(())
    }
    async fn wait(&self, _: &str) -> Result<i64, CoreError> {
        Ok(self.helper.lock().unwrap().0)
    }
    async fn logs(&self, _: &str) -> Result<String, CoreError> {
        Ok(self.helper.lock().unwrap().1.clone())
    }
    async fn follow_logs(
        &self,
        container: &str,
        since: i64,
    ) -> Result<brood_core::LogStream, CoreError> {
        self.followed_since.lock().unwrap().push(since);
        if let Some(read) = (container == "id-alpha")
            .then(|| self.log.read_from(since))
            .flatten()
        {
            return Ok(read);
        }
        let line = brood_core::LogPart::Stdout(b"hello from the container\n".to_vec());
        Ok(Box::pin(futures_util::stream::iter([Ok(line)])))
    }
    async fn remove(&self, container: &str) -> Result<(), CoreError> {
        self.containers
            .lock()
            .unwrap()
            .retain(|c| c.id != container);
        Ok(())
    }
    async fn stop(&self, container: &str) -> Result<(), CoreError> {
        self.change("stop", container);
        let mut containers = self.containers.lock().unwrap();
        for stopped in containers.iter_mut().filter(|c| c.id == container) {
            stopped.state = "exited".into();
        }
        Ok(())
    }
    async fn pull_anew(&self, image: &str) -> Result<(), CoreError> {
        self.change("pull anew", image);
        self.pull(image).await
    }

    async fn tag(&self, image: &str, _repo: &str, _tag: &str) -> Result<(), CoreError> {
        Err(CoreError::Engine(format!("no image {image}")))
    }

    async fn untag(&self, name: &str) -> Result<(), CoreError> {
        Err(CoreError::Engine(format!("no image {name}")))
    }

    async fn remove_stopped(&self, container: &str) -> Result<(), CoreError> {
        self.change("remove", container);
        Ok(())
    }
    async fn pause(&self, _container: &str) -> Result<(), CoreError> {
        Ok(())
    }
    async fn unpause(&self, _container: &str) -> Result<(), CoreError> {
        Ok(())
    }
    async fn removed_once_stopped(&self, container: &str) -> Result<bool, CoreError> {
        let ids = self.removed_once_stopped.lock().unwrap();
        Ok(ids.iter().any(|id| id == container))
    }
    async fn file_size(&self, _: &str, _: &str) -> Result<Option<u64>, CoreError> {
        Ok(None)
    }
    async fn download(&self, _: &str, _: &str) -> Result<Option<Vec<u8>>, CoreError> {
        Ok(None)
    }
    async fn run(
        &self,
        _: &str,
        _: Vec<String>,
        _: Option<String>,
    ) -> Result<(i64, String), CoreError> {
        Ok((0, String::new()))
    }
    /// The Exec Tunnel to a Brood Server in this process.
    async fn exec(
        &self,
        _: &str,
        _: Vec<String>,
        _: Option<String>,
        _: Vec<String>,
    ) -> Result<Tunnel, CoreError> {
        let failures = &self.tunnel_failures;
        if failures
            .try_update(
                std::sync::atomic::Ordering::SeqCst,
                std::sync::atomic::Ordering::SeqCst,
                |n| n.checked_sub(1),
            )
            .is_ok()
        {
            return Err(CoreError::Engine("the exec failed".into()));
        }
        let (client_end, mut server_end) = tokio::io::duplex(64 * 1024);
        // The relay's first byte: a server answered (API-server-relay-and-listen-ports §4).
        tokio::io::AsyncWriteExt::write_all(&mut server_end, &[1])
            .await
            .map_err(CoreError::Io)?;
        if self.hangs.load(std::sync::atomic::Ordering::SeqCst) {
            tokio::spawn(async move {
                let _open = server_end;
                std::future::pending::<()>().await
            });
            return Ok(Box::pin(client_end));
        }
        let service = self.server.get_or_init(|| {
            Arc::new(brood_server::BroodService::new(
                brood_proto_version(),
                brood_server::Identity::of_this_process(),
            ))
        });
        tokio::spawn(brood_server::serve_shared(server_end, Arc::clone(service)));
        Ok(Box::pin(client_end))
    }
    /// The start of the Brood Server, which `exec` stands in for.
    async fn exec_detached(
        &self,
        _: &str,
        _: Vec<String>,
        _: Option<String>,
        _: Vec<String>,
    ) -> Result<(), CoreError> {
        Ok(())
    }
}

fn brood_proto_version() -> u32 {
    brood_client::PROTOCOL_VERSION
}

/// The folder of this test process: the Workspace's folder `work`, a home, and the stub.
fn scratch() -> std::path::PathBuf {
    let dir = std::env::temp_dir().join(format!("brood-api-scratch-{}", std::process::id()));
    std::fs::create_dir_all(dir.join("work")).unwrap();
    std::fs::canonicalize(dir).unwrap()
}

/// A stub of `claude` that names its arguments and its folder, and ends with 7. It is written
/// once per process, so that no test rewrites it while another runs it.
fn stub() -> std::path::PathBuf {
    static STUB: std::sync::OnceLock<std::path::PathBuf> = std::sync::OnceLock::new();
    STUB.get_or_init(|| {
        use std::os::unix::fs::PermissionsExt;
        let path = scratch().join("claude-stub");
        std::fs::write(
            &path,
            "#!/bin/sh\nread -r line\nprintf 'stub[%s] in %s got[%s]\\n' \"$*\" \"$(pwd)\" \"$line\"\nexit 7\n",
        )
        .unwrap();
        std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o755)).unwrap();
        path
    })
    .clone()
}

/// A running `brood serve` on a port the system picked, with its token.
struct Served {
    address: std::net::SocketAddr,
    token: String,
    /// The export of this `brood serve`.
    telemetry: Arc<brood_api::telemetry::Telemetry>,
}

impl Served {
    async fn start(fake: Fake) -> Self {
        Self::start_with(fake, &stub().display().to_string()).await
    }

    /// `start`, with no daemon: no source gives forwards.
    async fn start_without_daemon(fake: Fake) -> Self {
        Self::start_from(fake, &stub().display().to_string(), false).await
    }

    /// `start`, with `claude` as the program of Claude Code.
    async fn start_with(fake: Fake, claude: &str) -> Self {
        Self::start_from(fake, claude, true).await
    }

    /// `start_with`; where `daemon` asks for it, the forwards come from a `Holder` over the fake,
    /// as the daemon holds them, and `serve` shows them.
    async fn start_from(fake: Fake, claude: &str, daemon: bool) -> Self {
        // A home of the tests' own, where the shared logins' folders are made.
        Self::start_at(fake, claude, daemon, None, &scratch().join("home")).await
    }

    /// `start_from` without a daemon, sending to the collector `otlp` as `--otlp` does. A home of
    /// its own holds the setting `telemetry.metricInterval`, by which the metrics go out each
    /// second.
    async fn start_exporting(fake: Fake, claude: &str, otlp: &str) -> Self {
        static HOMES: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
        let n = HOMES.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        let home = scratch().join(format!("home-exporting-{n}"));
        std::fs::create_dir_all(home.join(".config/brood")).unwrap();
        std::fs::write(
            home.join(".config/brood/settings.json"),
            r#"{ "telemetry.metricInterval": 1000 }"#,
        )
        .unwrap();
        Self::start_at(fake, claude, false, Some(otlp), &home).await
    }

    /// `start_from`, with `home` as the home of the host's user, which holds the settings, and the
    /// collector `otlp` where it names one, as `--otlp` does.
    async fn start_at(
        fake: Fake,
        claude: &str,
        daemon: bool,
        otlp: Option<&str>,
        home: &std::path::Path,
    ) -> Self {
        // `open_tunnel` reads a server binary before it execs; the fake's exec ignores it.
        let dir = std::env::temp_dir().join(format!("brood-api-server-{}", std::process::id()));
        std::fs::create_dir_all(dir.join("x86_64-unknown-linux-musl")).unwrap();
        std::fs::write(
            dir.join("x86_64-unknown-linux-musl/brood-server"),
            b"binary",
        )
        .unwrap();
        let listener = brood_api::bind(0).await.unwrap();
        let address = listener.local_addr().unwrap();
        let token = brood_api::new_token().unwrap();
        let mut settings =
            brood_api::Settings::new(brood_core::Servers::in_dir(&dir), token.clone());
        let home = home.display().to_string();
        settings.env = {
            let home = home.clone();
            Arc::new(move |name| (name == "HOME").then(|| home.clone()))
        };
        settings.claude = claude.to_string();
        // The tests' Brood Server runs as this process does, whose own conversations no test reads.
        settings.claude_folder = Some(format!("{home}/.claude"));
        // As `--otlp` names one, so that the settings of the home do not name the collector.
        settings.otlp = otlp.map(String::from);
        let telemetry = Arc::new(brood_api::telemetry::Telemetry::default());
        let env = settings.env.clone();
        let kept = brood_core::settings::Kept::read(&|name| env(name)).unwrap_or_default();
        let collector = brood_api::telemetry::collector(&kept, otlp, &|name| env(name)).unwrap();
        telemetry.turn(collector).unwrap();
        settings.telemetry = telemetry.clone();
        // No test opens a browser: the URLs are kept.
        settings.opener = {
            let opened = fake.opened.clone();
            Arc::new(move |url| {
                opened.lock().unwrap().push(url.to_string());
                Ok(())
            })
        };
        let source: brood_api::ForwardSource = if daemon {
            let holder = brood_api::Holder::new(fake.clone(), brood_core::Servers::in_dir(&dir));
            tokio::spawn(std::sync::Arc::clone(&holder).hold());
            Box::new(move || {
                let forwards = holder.forwards_now();
                Box::pin(async move { Some(forwards) })
            })
        } else {
            Box::new(|| Box::pin(async { None }))
        };
        tokio::spawn(brood_api::serve(listener, fake, settings, source));
        Self {
            address,
            token,
            telemetry,
        }
    }

    /// Sends a POST of `json` with the token, and returns the status and the body.
    async fn post(&self, path: &str, json: &str) -> (u16, Vec<u8>) {
        self.send_json("POST", path, json).await
    }

    /// `post`, with another method.
    async fn send_json(&self, method: &str, path: &str, json: &str) -> (u16, Vec<u8>) {
        let mut stream = tokio::net::TcpStream::connect(self.address).await.unwrap();
        let request = format!(
            "{method} {path} HTTP/1.1\r\nHost: {}\r\nConnection: close\r\nAuthorization: {}\r\n\
             Content-Type: application/json\r\nContent-Length: {}\r\n\r\n{json}",
            self.address,
            self.bearer(),
            json.len()
        );
        stream.write_all(request.as_bytes()).await.unwrap();
        let mut raw = Vec::new();
        stream.read_to_end(&mut raw).await.unwrap();
        let split = raw
            .windows(4)
            .position(|w| w == b"\r\n\r\n")
            .expect("a head");
        let head = String::from_utf8_lossy(&raw[..split]).into_owned();
        let status = head.split(' ').nth(1).unwrap().parse().unwrap();
        (status, raw[split + 4..].to_vec())
    }

    /// Sends a DELETE with the token, and returns the status and the body.
    async fn delete(&self, path: &str) -> (u16, Vec<u8>) {
        self.send("DELETE", path).await
    }

    /// Sends a request of `method` without a body, with the token, and returns the status and
    /// the body.
    async fn send(&self, method: &str, path: &str) -> (u16, Vec<u8>) {
        let mut stream = tokio::net::TcpStream::connect(self.address).await.unwrap();
        let request = format!(
            "{method} {path} HTTP/1.1\r\nHost: {}\r\nConnection: close\r\nContent-Length: 0\r\nAuthorization: {}\r\n\r\n",
            self.address,
            self.bearer()
        );
        stream.write_all(request.as_bytes()).await.unwrap();
        let mut raw = Vec::new();
        stream.read_to_end(&mut raw).await.unwrap();
        let split = raw
            .windows(4)
            .position(|w| w == b"\r\n\r\n")
            .expect("a head");
        let head = String::from_utf8_lossy(&raw[..split]).into_owned();
        let status = head.split(' ').nth(1).unwrap().parse().unwrap();
        (status, raw[split + 4..].to_vec())
    }

    fn origin(&self) -> String {
        format!("http://{}", self.address)
    }

    /// Sends a GET with `headers`, and returns the status, the head, and the body.
    async fn get(&self, path: &str, headers: &[(&str, &str)]) -> (u16, String, Vec<u8>) {
        let mut stream = tokio::net::TcpStream::connect(self.address).await.unwrap();
        let mut request = format!(
            "GET {path} HTTP/1.1\r\nHost: {}\r\nConnection: close\r\n",
            self.address
        );
        for (name, value) in headers {
            request.push_str(&format!("{name}: {value}\r\n"));
        }
        request.push_str("\r\n");
        stream.write_all(request.as_bytes()).await.unwrap();
        let mut raw = Vec::new();
        stream.read_to_end(&mut raw).await.unwrap();
        let split = raw
            .windows(4)
            .position(|w| w == b"\r\n\r\n")
            .expect("a head");
        let head = String::from_utf8_lossy(&raw[..split]).into_owned();
        let status = head.split(' ').nth(1).unwrap().parse().unwrap();
        (status, head, raw[split + 4..].to_vec())
    }

    fn bearer(&self) -> String {
        format!("Bearer {}", self.token)
    }

    /// Opens a WebSocket at `path` with the token as a cookie and the server's own origin.
    async fn socket(
        &self,
        path: &str,
    ) -> Result<
        tokio_tungstenite::WebSocketStream<
            tokio_tungstenite::MaybeTlsStream<tokio::net::TcpStream>,
        >,
        WsError,
    > {
        let mut request = format!("ws://{}{path}", self.address).into_client_request()?;
        let headers = request.headers_mut();
        headers.insert(
            "Cookie",
            format!("brood_token_{}={}", self.address.port(), self.token)
                .parse()
                .unwrap(),
        );
        headers.insert("Origin", self.origin().parse().unwrap());
        Ok(tokio_tungstenite::connect_async(request).await?.0)
    }
}

const TWO: &[(&str, &str, &str)] = &[
    ("alpha", "/src/alpha", "running"),
    ("beta", "https://example.com/beta.git", "exited"),
];

#[tokio::test(flavor = "multi_thread")]
async fn the_list_answers_any_client_with_the_token() {
    let served = Served::start(Fake::with(TWO)).await;
    let (status, head, body) = served
        .get("/api/v1/workspaces", &[("Authorization", &served.bearer())])
        .await;
    assert_eq!(status, 200, "{head}");
    let list: serde_json::Value = serde_json::from_slice(&body).unwrap();
    assert_eq!(
        list,
        serde_json::json!([
            { "name": "alpha", "source": "/src/alpha", "state": "running", "container": "id-alpha",
              "display": false, "logins": null, "git": null, "claudeData": null,
              "again": {}, "forwards": [] },
            { "name": "beta", "source": "https://example.com/beta.git", "state": "exited", "container": "id-beta",
              "display": false, "logins": null, "git": null, "claudeData": null,
              "again": {}, "forwards": [] }
        ])
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn a_client_learns_whether_a_workspace_and_the_host_have_a_display() {
    //! Verifies: SEC-host-display-only-where-asked G-28
    let fake = Fake::with(TWO);
    for (label, value) in [
        ("brood.display", "1"),
        ("brood.logins", "host:claude"),
        ("brood.git", "work"),
        // It says where its source came from, so its display is the user's.
        ("brood.from-url", "false"),
    ] {
        fake.containers.lock().unwrap()[0]
            .labels
            .insert(label.into(), value.into());
    }
    let served = Served::start(fake).await;
    let get = async |path: &str| -> serde_json::Value {
        let (status, _, body) = served
            .get(path, &[("Authorization", &served.bearer())])
            .await;
        assert_eq!(status, 200, "{path}");
        serde_json::from_slice(&body).unwrap()
    };
    let list = get("/api/v1/workspaces").await;
    assert_eq!(list[0]["display"], true);
    assert_eq!(list[0]["logins"], "host:claude");
    // Verifies: SEC-git-config-in-a-volume
    assert_eq!(list[0]["git"], "work");
    assert_eq!(list[1]["git"], serde_json::Value::Null);
    assert_eq!(list[1]["display"], false);
    // Verifies: API-workspace-rebuilt-from-its-definition
    // A start that makes the container anew is named each choice it kept.
    let again = serde_json::json!({ "logins": "host:claude", "git": "work", "display": true });
    assert_eq!(list[0]["again"], again);
    assert_eq!(list[1]["again"], serde_json::json!({}));
    // The test's environment names no display.
    let host = get("/api/v1/host/display").await;
    assert_eq!(host["available"], false);
    assert!(
        host["reason"].as_str().unwrap().contains("display"),
        "{host}"
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn a_request_without_the_token_or_from_a_foreign_origin_is_refused() {
    let served = Served::start(Fake::with(TWO)).await;
    let own = served.origin();
    let wrong = "Bearer 00000000000000000000000000000000".to_string();
    let bearer = served.bearer();
    for (path, headers) in [
        ("/api/v1/workspaces", vec![]),
        (
            "/api/v1/workspaces",
            vec![("Authorization", wrong.as_str())],
        ),
        (
            "/api/v1/workspaces",
            vec![
                ("Authorization", bearer.as_str()),
                ("Origin", "http://evil.example"),
            ],
        ),
        ("/", vec![]),
        ("/app.js", vec![]),
        ("/vendor/xterm.mjs", vec![]),
        ("/api/v1/events", vec![]),
        ("/api/v1/workspaces/alpha/terminal", vec![]),
        ("/api/v1/workspaces/alpha/sessions", vec![]),
        ("/api/v1/settings", vec![]),
        ("/api/v1/version", vec![]),
        ("/api/v1/usual-logins", vec![]),
        ("/api/v1/workspaces/alpha/process?session=1", vec![]),
        (
            "/api/v1/workspaces/alpha/sessions",
            vec![
                ("Authorization", bearer.as_str()),
                ("Origin", "http://evil.example"),
            ],
        ),
    ] {
        let (status, head, _) = served.get(path, &headers).await;
        assert_eq!(status, 401, "{path} {headers:?}: {head}");
    }
    // A removal without the token, or from a foreign origin, removes nothing (G-16).
    for headers in [
        String::new(),
        format!("Authorization: {bearer}\r\nOrigin: http://evil.example\r\n"),
    ] {
        let mut stream = tokio::net::TcpStream::connect(served.address)
            .await
            .unwrap();
        let request = format!(
            "DELETE /api/v1/workspaces/alpha HTTP/1.1\r\nHost: {}\r\nConnection: close\r\n{headers}\r\n",
            served.address
        );
        stream.write_all(request.as_bytes()).await.unwrap();
        let mut raw = Vec::new();
        stream.read_to_end(&mut raw).await.unwrap();
        let head = String::from_utf8_lossy(&raw);
        assert!(head.starts_with("HTTP/1.1 401"), "{head}");
    }
    let (status, _, _) = served
        .get(
            "/api/v1/workspaces",
            &[("Authorization", &bearer), ("Origin", &own)],
        )
        .await;
    assert_eq!(status, 200);
    // A WebSocket from a foreign origin is refused before its upgrade.
    let mut request = format!("ws://{}/api/v1/events", served.address)
        .into_client_request()
        .unwrap();
    request.headers_mut().insert(
        "Cookie",
        format!("brood_token_{}={}", served.address.port(), served.token)
            .parse()
            .unwrap(),
    );
    request
        .headers_mut()
        .insert("Origin", "http://evil.example".parse().unwrap());
    match tokio_tungstenite::connect_async(request).await {
        Err(WsError::Http(response)) => assert_eq!(response.status(), 401),
        other => panic!("a foreign origin got a WebSocket: {other:?}"),
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn the_server_listens_on_the_loopback_address_alone() {
    let served = Served::start(Fake::default()).await;
    assert!(served.address.ip().is_loopback(), "{}", served.address);
    let listener = brood_api::bind(0).await.unwrap();
    let url = brood_api::url(&listener, "t0k").unwrap();
    assert!(
        url.starts_with("http://127.0.0.1:") && url.ends_with("/?token=t0k"),
        "{url}"
    );
    let token = brood_api::new_token().unwrap();
    assert_eq!(token.len(), 32);
    assert_ne!(token, brood_api::new_token().unwrap());
}

#[tokio::test(flavor = "multi_thread")]
async fn the_first_page_sets_the_cookie_the_pages_own_requests_carry() {
    let served = Served::start(Fake::with(TWO)).await;
    let (status, head, body) = served.get(&format!("/?token={}", served.token), &[]).await;
    assert_eq!(status, 200);
    assert!(
        head.to_ascii_lowercase().contains(&format!(
            "set-cookie: brood_token_{}=",
            served.address.port()
        )),
        "{head}"
    );
    assert!(
        head.contains("HttpOnly") && head.contains("SameSite=Strict"),
        "{head}"
    );
    let page = String::from_utf8(body).unwrap();
    assert!(page.contains(r#"src="/app.js""#), "{page}");
    let cookie = format!("brood_token_{}={}", served.address.port(), served.token);
    for asset in [
        "/app.js",
        "/markdown.js",
        "/claude.js",
        "/conversations.js",
        "/tools.js",
        "/settings.js",
        "/style.css",
        "/icon.svg",
        "/vendor/xterm.mjs",
        "/vendor/xterm.css",
        "/vendor/addon-fit.mjs",
    ] {
        let (status, head, _) = served.get(asset, &[("Cookie", &cookie)]).await;
        assert_eq!(status, 200, "{asset}: {head}");
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn the_events_show_a_state_change_within_five_seconds() {
    let fake = Fake::with(TWO);
    let served = Served::start(fake.clone()).await;
    let mut socket = served.socket("/api/v1/events").await.unwrap();
    let first = next_text(&mut socket).await;
    assert_eq!(first["workspaces"][0]["state"], "running", "{first}");
    let stopped = Instant::now();
    fake.set_state("alpha", "exited");
    let second = next_text(&mut socket).await;
    assert_eq!(second["workspaces"][0]["state"], "exited", "{second}");
    assert!(stopped.elapsed() < Duration::from_secs(5));
}

#[tokio::test(flavor = "multi_thread")]
async fn a_terminal_of_a_running_workspace_takes_input_and_follows_its_size() {
    let served = Served::start(Fake::with(TWO)).await;
    let mut socket = served
        .socket("/api/v1/workspaces/alpha/terminal?rows=30&cols=100")
        .await
        .unwrap();
    socket
        .send(Message::Binary(
            b"stty size; echo \"in [$(pwd)] [$((6*7))]\"\n"
                .to_vec()
                .into(),
        ))
        .await
        .unwrap();
    let seen = read_until(&mut socket, "[42]").await;
    assert!(seen.contains("30 100"), "{seen:?}");
    // The shell starts in the Workspace's folder, not in the home.
    let folder = scratch().join("work").display().to_string();
    assert!(seen.contains(&format!("in [{folder}]")), "{seen:?}");
    socket
        .send(Message::Text(r#"{"resize":{"rows":40,"cols":120}}"#.into()))
        .await
        .unwrap();
    socket
        .send(Message::Binary(b"stty size; exit 3\n".to_vec().into()))
        .await
        .unwrap();
    let seen = read_until(&mut socket, "40 120").await;
    assert!(seen.contains("40 120"), "{seen:?}");
    let exit = loop {
        match next_message(&mut socket).await {
            Message::Text(text) => break serde_json::from_str::<serde_json::Value>(&text).unwrap(),
            Message::Binary(_) => continue,
            other => panic!("expected the exit, got {other:?}"),
        }
    };
    assert_eq!(
        exit,
        serde_json::json!({ "exit": { "code": 3, "signal": 0 } })
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn a_terminal_of_a_stopped_or_unknown_workspace_is_refused() {
    let served = Served::start(Fake::with(TWO)).await;
    for (path, status) in [
        ("/api/v1/workspaces/beta/terminal", 409),
        ("/api/v1/workspaces/gamma/terminal", 404),
    ] {
        match served.socket(path).await {
            Err(WsError::Http(response)) => assert_eq!(response.status(), status, "{path}"),
            other => panic!("{path} opened: {other:?}"),
        }
    }
}

#[test]
fn the_vendored_files_match_their_recorded_checksums() {
    //! Verifies: ARC-web-ui-controls-from-facet
    // facet's bundle comes with its own `SHA256SUMS`, of every file in it.
    for (folder, files) in [("web/vendor", 3), ("web/vendor/facet", 130)] {
        let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join(folder);
        let sums = std::fs::read_to_string(dir.join("SHA256SUMS")).unwrap();
        let mut checked = 0;
        for line in sums.lines() {
            let (sum, file) = line.split_once("  ").expect("a line of sha256sum");
            let output = std::process::Command::new("sha256sum")
                .arg(dir.join(file))
                .output()
                .expect("run sha256sum");
            let actual = String::from_utf8_lossy(&output.stdout);
            assert_eq!(actual.split(' ').next(), Some(sum), "{file}");
            checked += 1;
        }
        assert_eq!(checked, files, "{folder}");
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn a_foreign_host_is_refused_and_localhost_is_an_own_origin() {
    let served = Served::start(Fake::with(TWO)).await;
    let bearer = served.bearer();
    // A name rebound to the loopback address sends its own name as the host.
    let mut stream = tokio::net::TcpStream::connect(served.address)
        .await
        .unwrap();
    let request = format!(
        "GET /api/v1/workspaces HTTP/1.1\r\nHost: evil.example:{}\r\nAuthorization: {bearer}\r\n\
         Connection: close\r\n\r\n",
        served.address.port()
    );
    stream.write_all(request.as_bytes()).await.unwrap();
    let mut raw = String::new();
    stream.read_to_string(&mut raw).await.unwrap();
    assert!(raw.starts_with("HTTP/1.1 401"), "{raw}");
    let localhost = format!("http://localhost:{}", served.address.port());
    let (status, head, _) = served
        .get(
            "/api/v1/workspaces",
            &[("Authorization", &bearer), ("Origin", &localhost)],
        )
        .await;
    assert_eq!(status, 200, "{head}");
}

#[tokio::test(flavor = "multi_thread")]
async fn every_response_refuses_framing_and_referrers_and_a_refusal_is_json() {
    let served = Served::start(Fake::with(TWO)).await;
    let (status, head, body) = served.get("/api/v1/workspaces", &[]).await;
    assert_eq!(status, 401);
    let error: serde_json::Value = serde_json::from_slice(&body).unwrap();
    assert!(error["error"].is_string(), "{error}");
    let (_, page, _) = served.get(&format!("/?token={}", served.token), &[]).await;
    for head in [head, page] {
        let lower = head.to_ascii_lowercase();
        assert!(
            lower.contains("content-security-policy: frame-ancestors 'none'"),
            "{head}"
        );
        assert!(lower.contains("x-frame-options: deny"), "{head}");
        assert!(lower.contains("referrer-policy: no-referrer"), "{head}");
    }
}

// Verifies: API-workspace-usage G-37
#[tokio::test(flavor = "multi_thread")]
async fn the_usage_of_each_running_workspace_and_the_peaks_of_one_are_answered() {
    let served = Served::start(Fake::with(TWO)).await;
    let auth = [("Authorization", served.bearer())];
    let auth: Vec<(&str, &str)> = auth.iter().map(|(k, v)| (*k, v.as_str())).collect();
    let (status, _, body) = served.get("/api/v1/usage", &auth).await;
    assert_eq!(status, 200);
    let all: serde_json::Value = serde_json::from_slice(&body).unwrap();
    // Only the running Workspace is counted.
    assert_eq!(all.as_array().unwrap().len(), 1, "{all}");
    assert_eq!(all[0]["name"], "alpha");
    assert_eq!(all[0]["cpuPercent"], 12.5);
    assert_eq!(all[0]["memory"], 256 << 20);
    assert!(all[0].get("memoryPeak").is_none(), "{all}");

    let (status, _, body) = served.get("/api/v1/workspaces/alpha/usage", &auth).await;
    assert_eq!(status, 200);
    let one: serde_json::Value = serde_json::from_slice(&body).unwrap();
    assert_eq!(one["name"], "alpha");
    assert_eq!(one["pids"], 9);
    // The peaks are read in the container's cgroup; here, outside a container, each key is there.
    for key in ["memoryPeak", "pidsPeak", "cpuSeconds", "cpuLimit"] {
        assert!(one.get(key).is_some(), "{key} missing: {one}");
    }
    // The Brood Server's own process is read from /proc by the pid of its Handshake.
    assert!(
        one["server"]["pid"].as_u64().is_some_and(|pid| pid > 0),
        "{one}"
    );
    assert!(
        one["server"]["memory"].as_u64().is_some_and(|m| m > 0),
        "{one}"
    );
    assert!(one["server"]["cpuSeconds"].is_number(), "{one}");
    let (status, _, _) = served.get("/api/v1/workspaces/beta/usage", &auth).await;
    assert_eq!(status, 409);
}

#[tokio::test(flavor = "multi_thread")]
async fn an_engine_that_fails_is_a_bad_gateway_not_a_missing_workspace() {
    let fake = Fake::with(TWO);
    fake.down.store(true, std::sync::atomic::Ordering::SeqCst);
    let served = Served::start(fake).await;
    let (status, _, _) = served
        .get("/api/v1/workspaces", &[("Authorization", &served.bearer())])
        .await;
    assert_eq!(status, 502);
    match served.socket("/api/v1/workspaces/alpha/terminal").await {
        Err(WsError::Http(response)) => assert_eq!(response.status(), 502),
        other => panic!("the terminal opened: {other:?}"),
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn closing_the_terminal_detaches_and_its_shell_runs_on() {
    let served = Served::start(Fake::with(TWO)).await;
    let mut socket = served
        .socket("/api/v1/workspaces/alpha/terminal")
        .await
        .unwrap();
    socket
        .send(Message::Binary(b"echo \"pid=[$$]\"\n".to_vec().into()))
        .await
        .unwrap();
    let seen = read_until(&mut socket, "]\r\n").await;
    // The echo of the typed line shows `$$`; the output shows the number.
    let pid: i32 = seen
        .split("pid=[")
        .filter_map(|rest| rest.split(']').next()?.parse().ok())
        .next()
        .unwrap_or_else(|| panic!("no pid in {seen:?}"));
    socket.close(None).await.unwrap();
    // A closed view detaches; the Session runs on (API-sessions-resume-where-stopped §10).
    let detached = |s: &serde_json::Value| s["kind"] == "terminal" && s["attached"] == false;
    let row = listed_once(&served, detached).await;
    assert!(row["exit"].is_null(), "{row}");
    // Outlasts: the hang-up a close would send the shell, which ends it at once.
    tokio::time::sleep(Duration::from_millis(500)).await;
    let stat = std::fs::read_to_string(format!("/proc/{pid}/stat")).unwrap_or_default();
    assert!(
        !stat.is_empty() && !stat.contains(") Z "),
        "the shell {pid} ended after the socket closed"
    );
    let _ = std::process::Command::new("kill")
        .args(["-KILL", &pid.to_string()])
        .status();
}

#[tokio::test(flavor = "multi_thread")]
async fn the_served_files_are_the_vendored_releases() {
    //! Verifies: ARC-web-ui-controls-from-facet
    let served = Served::start(Fake::default()).await;
    let cookie = format!("brood_token_{}={}", served.address.port(), served.token);
    let vendor = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("web/vendor");
    let sums = std::fs::read_to_string(vendor.join("SHA256SUMS")).unwrap();
    // Of facet's bundle, what a page loads: its scripts, its style sheets, and its typeface.
    let facet = std::fs::read_to_string(vendor.join("facet/SHA256SUMS")).unwrap();
    let facet = facet
        .lines()
        .filter(|line| {
            [".js", ".css", ".woff2"]
                .iter()
                .any(|ext| line.ends_with(ext))
        })
        .map(|line| line.replacen("  ", "  facet/", 1));
    for line in sums.lines().map(str::to_string).chain(facet) {
        let (sum, file) = line.split_once("  ").expect("a line of sha256sum");
        let (status, _, body) = served
            .get(&format!("/vendor/{file}"), &[("Cookie", &cookie)])
            .await;
        assert_eq!(status, 200, "{file}");
        let mut hasher = std::process::Command::new("sha256sum")
            .stdin(std::process::Stdio::piped())
            .stdout(std::process::Stdio::piped())
            .spawn()
            .expect("run sha256sum");
        use std::io::Write;
        hasher.stdin.take().unwrap().write_all(&body).unwrap();
        let output = hasher.wait_with_output().unwrap();
        let actual = String::from_utf8_lossy(&output.stdout);
        assert_eq!(actual.split(' ').next(), Some(sum), "{file} as served");
    }
}

// Verifies: G-5
#[tokio::test(flavor = "multi_thread")]
async fn a_start_reports_its_phases_and_ends_with_the_workspace() {
    let source = scratch().join("src").join("gamma");
    std::fs::create_dir_all(source.join(".devcontainer")).unwrap();
    std::fs::write(
        source.join(".devcontainer/devcontainer.json"),
        r#"{ "image": "debian" }"#,
    )
    .unwrap();
    let fake = Fake::default();
    let served = Served::start(fake.clone()).await;
    let mut socket = served.socket("/api/v1/start").await.unwrap();
    let request = serde_json::json!({ "source": source.display().to_string(), "claude": false });
    socket
        .send(Message::Text(request.to_string().into()))
        .await
        .unwrap();
    let mut phases = Vec::new();
    let done = loop {
        let message = next_text(&mut socket).await;
        if let Some(phase) = message["phase"].as_str() {
            phases.push(phase.to_string());
        } else {
            break message;
        }
    };
    // The test's home holds no login of the host (SEC-logins-host-or-none-chosen §9).
    assert_eq!(
        phases,
        [
            "logins-by-remote",
            "claude-data",
            "pulling",
            "creating",
            "starting",
            "logins-missing",
            "placing"
        ],
        "{done}"
    );
    assert_eq!(done["done"]["name"], "gamma", "{done}");
    assert_eq!(done["done"]["outcome"], "created", "{done}");
    // Asked for none, the start leaves Claude Code alone.
    assert_eq!(done["done"]["claude"]["state"], "skipped", "{done}");
    assert_eq!(fake.containers.lock().unwrap().len(), 1);

    // A refused Definition ends with its reason, and starts nothing.
    let refused = scratch().join("src").join("delta");
    std::fs::create_dir_all(refused.join(".devcontainer")).unwrap();
    std::fs::write(
        refused.join(".devcontainer/devcontainer.json"),
        r#"{ "image": "debian", "postAttachCommand": "x" }"#,
    )
    .unwrap();
    let mut socket = served.socket("/api/v1/start").await.unwrap();
    let request = serde_json::json!({ "source": refused.display().to_string(), "claude": false });
    socket
        .send(Message::Text(request.to_string().into()))
        .await
        .unwrap();
    let message = next_text(&mut socket).await;
    assert!(
        message["error"]
            .as_str()
            .unwrap()
            .contains("postAttachCommand"),
        "{message}"
    );
    assert_eq!(fake.containers.lock().unwrap().len(), 1);

    // The same folder again runs already: only the placing of the server is reported.
    let again = serde_json::json!({ "source": source.display().to_string(), "claude": false });
    let (phases, last) = start_over(&served, again).await;
    assert_eq!(phases, ["placing"], "{last}");
    assert_eq!(last["done"]["outcome"], "running", "{last}");

    // A relative folder, or a first message that is no request, is refused.
    let (phases, last) = start_over(
        &served,
        serde_json::json!({ "source": "src/gamma", "claude": false }),
    )
    .await;
    assert!(phases.is_empty());
    assert!(
        last["error"].as_str().unwrap().contains("no relative path"),
        "{last}"
    );
    let mut socket = served.socket("/api/v1/start").await.unwrap();
    socket
        .send(Message::Binary(b"x".to_vec().into()))
        .await
        .unwrap();
    let message = next_text(&mut socket).await;
    assert!(
        message["error"].as_str().unwrap().contains("start request"),
        "{message}"
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn a_git_url_that_does_not_clone_shows_gits_reason() {
    let fake = Fake::default();
    *fake.helper.lock().unwrap() = (
        128,
        "fatal: repository 'https://example.com/team/nope.git/' not found\n".into(),
    );
    let served = Served::start(fake.clone()).await;
    let url = serde_json::json!({ "source": "https://example.com/team/nope.git", "claude": false });
    let (phases, last) = start_over(&served, url).await;
    assert_eq!(phases, ["cloning"], "{last}");
    let reason = last["error"].as_str().unwrap();
    assert!(
        reason.contains("git could not clone") && reason.contains("not found"),
        "{reason}"
    );
    let containers = fake.containers.lock().unwrap();
    assert!(
        containers
            .iter()
            .all(|c| !c.labels.contains_key("brood.workspace"))
    );
}

// Verifies: SEC-logins-host-or-none-chosen
#[tokio::test(flavor = "multi_thread")]
async fn share_logins_reaches_the_start_of_a_git_url() {
    // A clone made before into a host folder, whose Definition reads a login's variable of the
    // host: refused without shareLogins, started with it.
    let url = "https://example.com/team/shared.git";
    let into = scratch().join("into-logins");
    let clone = into.join("shared");
    std::fs::create_dir_all(clone.join(".git")).unwrap();
    std::fs::write(
        clone.join(".git/config"),
        format!("[remote \"origin\"]\n\turl = {url}\n"),
    )
    .unwrap();
    let definition = clone.join(".devcontainer.json");
    let claude = r#"{ "image": "debian", "remoteEnv": { "K": "${localEnv:ANTHROPIC_API_KEY}" } }"#;
    let gh = r#"{ "image": "debian", "remoteEnv": { "T": "${localEnv:GH_TOKEN}" } }"#;
    let served = Served::start(Fake::default()).await;
    let request = |share: bool| {
        serde_json::json!({
            "source": url, "into": into.display().to_string(), "claude": false,
            "shareLogins": share,
        })
    };
    for (reaches, programs) in [(gh, ["gh"]), (claude, ["claude"])] {
        std::fs::write(&definition, reaches).unwrap();
        let (_, refused) = start_over(&served, request(false)).await;
        let error = refused["error"].as_str().unwrap_or_default();
        assert!(error.contains("--logins host"), "{refused}");
        // By this field the web UI knows the refusal, and leads to where the login is given.
        assert_eq!(refused["logins"], serde_json::json!(programs), "{refused}");
    }
    // With the login, the variable takes its own permission, and the start goes through.
    let mut shared = request(true);
    let (_, refused) = start_over(&served, shared.clone()).await;
    if let Some(env) = refused["hostAccess"]["env"].as_array() {
        shared["allowHostEnv"] = serde_json::json!(env);
    }
    let (phases, done) = start_over(&served, shared).await;
    assert_eq!(done["done"]["name"], "shared", "{done}");
    assert!(!phases.iter().any(|p| p == "logins-withheld"), "{phases:?}");
}

// Verifies: SEC-git-config-in-a-volume
#[tokio::test(flavor = "multi_thread")]
async fn the_field_git_chooses_the_git_configuration_of_a_start() {
    let folder = scratch().join("src").join("git-field");
    std::fs::create_dir_all(&folder).unwrap();
    std::fs::write(
        folder.join(".devcontainer.json"),
        r#"{ "image": "debian" }"#,
    )
    .unwrap();
    let fake = Fake::default();
    let served = Served::start(fake.clone()).await;
    let source = folder.display().to_string();
    let (_, refused) = start_over(
        &served,
        serde_json::json!({ "source": source, "claude": false, "git": "work" }),
    )
    .await;
    let error = refused["error"].as_str().unwrap_or_default();
    assert!(
        error.contains("no git profile is named 'work'"),
        "{refused}"
    );
    for (git, label, system) in [(None, "host", true), (Some("none"), "none", false)] {
        fake.containers.lock().unwrap().clear();
        let mut request = serde_json::json!({ "source": source, "claude": false });
        if let Some(git) = git {
            request["git"] = git.into();
        }
        let (_, done) = start_over(&served, request).await;
        assert!(done["done"].is_object(), "{done}");
        let labels = fake.containers.lock().unwrap()[0].labels.clone();
        assert_eq!(labels["brood.git"], label);
        let env = fake.created.lock().unwrap().last().unwrap().clone();
        let has = env.contains(&"GIT_CONFIG_SYSTEM=/brood/git/host/system".to_string());
        assert_eq!(has, system, "{env:?}");
    }
}

// Verifies: SEC-git-config-in-a-volume API-settings-file-with-program-keys
#[tokio::test(flavor = "multi_thread")]
async fn git_profiles_are_patched_whole_and_one_in_use_is_answered_with_409() {
    let home = scratch().join("home-of-git-profiles");
    let _ = std::fs::remove_dir_all(&home);
    std::fs::create_dir_all(&home).unwrap();
    let brood = home.join(".config/brood/git");
    let fake = Fake::default();
    let claude = "claude".to_string();
    let served = Served::start_at(fake.clone(), &claude, false, None, &home).await;
    let patch = async |json: &str| {
        let (status, body) = served.send_json("PATCH", "/api/v1/settings", json).await;
        (status, String::from_utf8_lossy(&body).into_owned())
    };
    let both = r#"{ "work": { "name": "Me", "email": "me@work" }, "play": { "name": "Me", "email": "me@play" } }"#;
    let (status, body) = patch(&format!(r#"{{ "git.profiles": {both} }}"#)).await;
    assert_eq!(status, 200, "{body}");
    // A change writes no git profile's file: a Workspace reads it from its volume at its next
    // start (SEC-git-config-in-a-volume §12).
    assert!(!brood.exists());
    // The folder of a git profile that a container from before the volume binds (§17).
    std::fs::create_dir_all(brood.join("play")).unwrap();
    std::fs::write(brood.join("play/config"), "bound").unwrap();
    // What breaks the rules is answered with 400, the private key unnamed.
    for (wrong, says) in [
        (
            r#"{ "git.profiles": { "Work": { "name": "Me", "email": "me@x" } } }"#,
            "a-z",
        ),
        (
            r#"{ "git.profiles": { "work": { "name": "", "email": "me@x" } } }"#,
            "needs a name",
        ),
        (
            r#"{ "git.profiles": { "work": { "name": "Me", "email": "me@x", "signingKey": "-----BEGIN OPENSSH PRIVATE KEY-----\nabc" } } }"#,
            "private key",
        ),
        (r#"{ "git.default": "home" }"#, "git.profiles"),
        (r#"{ "git.default": "gh" }"#, "'gh'"),
    ] {
        let (status, body) = patch(wrong).await;
        assert_eq!(status, 400, "{wrong}: {body}");
        assert!(
            body.contains(says) && !body.contains("abc"),
            "{wrong}: {body}"
        );
    }
    // A git profile git.default names, or a container's label, running or not, stays with 409.
    let work = r#"{ "git.profiles": { "work": { "name": "Me", "email": "me@work" } } }"#;
    let (status, _) = patch(r#"{ "git.default": "play" }"#).await;
    assert_eq!(status, 200);
    let (status, body) = patch(work).await;
    assert_eq!(status, 409, "{body}");
    assert!(
        body.contains("'play'") && body.contains("git.default"),
        "{body}"
    );
    let (status, _) = patch(r#"{ "git.default": null }"#).await;
    assert_eq!(status, 200);
    fake.containers.lock().unwrap().push(ContainerSummary {
        id: "c-play".into(),
        labels: HashMap::from([
            ("brood.workspace".to_string(), "alpha".to_string()),
            ("brood.git".to_string(), "play".to_string()),
        ]),
        state: "exited".into(),
    });
    let (status, body) = patch(work).await;
    assert_eq!(status, 409, "{body}");
    assert!(
        body.contains("'play'") && body.contains("'alpha'"),
        "{body}"
    );
    assert!(brood.join("play/config").is_file());
    // Where the engine cannot say, the removal is answered with 502.
    fake.down.store(true, std::sync::atomic::Ordering::SeqCst);
    let (status, body) = patch(work).await;
    assert_eq!(status, 502, "{body}");
    fake.down.store(false, std::sync::atomic::Ordering::SeqCst);
    fake.containers.lock().unwrap().clear();
    let (status, body) = patch(work).await;
    assert_eq!(status, 200, "{body}");
    assert!(!brood.join("play").exists());

    // The field git chooses a git profile; without it, git.default does.
    let folder = scratch().join("src").join("git-profile-field");
    std::fs::create_dir_all(&folder).unwrap();
    std::fs::write(
        folder.join(".devcontainer.json"),
        r#"{ "image": "debian" }"#,
    )
    .unwrap();
    let source = folder.display().to_string();
    let (status, _) = patch(r#"{ "git.default": "work" }"#).await;
    assert_eq!(status, 200);
    for (git, label) in [(None, "work"), (Some("host"), "host")] {
        fake.containers.lock().unwrap().clear();
        let mut request = serde_json::json!({ "source": source, "claude": false });
        if let Some(git) = git {
            request["git"] = git.into();
        }
        let (_, done) = start_over(&served, request).await;
        assert!(done["done"].is_object(), "{done}");
        let labels = fake.containers.lock().unwrap()[0].labels.clone();
        assert_eq!(labels["brood.git"], label);
    }
    let (_, refused) = start_over(
        &served,
        serde_json::json!({ "source": source, "claude": false, "git": "home" }),
    )
    .await;
    let error = refused["error"].as_str().unwrap_or_default();
    assert!(
        error.contains("no git profile is named 'home'"),
        "{refused}"
    );
    // A wrong value of another key keeps no container's git profile from being asked for.
    let file = home.join(".config/brood/settings.json");
    std::fs::write(
        &file,
        r#"{ "start.claude": "maybe", "git.profiles": {
             "work": { "name": "Me", "email": "me@work" }, "play": { "name": "Me", "email": "me@play" } } }"#,
    )
    .unwrap();
    fake.containers.lock().unwrap().push(ContainerSummary {
        id: "c-play".into(),
        labels: HashMap::from([
            ("brood.workspace".to_string(), "alpha".to_string()),
            ("brood.git".to_string(), "play".to_string()),
        ]),
        state: "running".into(),
    });
    let (status, body) = patch(work).await;
    assert_eq!(status, 409, "{body}");
    assert!(std::fs::read_to_string(&file).unwrap().contains("me@play"));
}

// Verifies: SEC-home-via-workspace-and-logins
#[tokio::test(flavor = "multi_thread")]
async fn a_git_urls_mount_of_a_login_is_refused_as_one_of_the_home_also_with_share_logins() {
    let url = "https://example.com/team/home-shared.git";
    let into = scratch().join("into-home-logins");
    let clone = into.join("home-shared");
    std::fs::create_dir_all(clone.join(".git")).unwrap();
    std::fs::write(
        clone.join(".git/config"),
        format!("[remote \"origin\"]\n\turl = {url}\n"),
    )
    .unwrap();
    std::fs::write(
        clone.join(".devcontainer.json"),
        r#"{ "image": "debian", "mounts": [ "source=${localEnv:HOME}/.claude/x,target=/c,type=bind" ] }"#,
    )
    .unwrap();
    let served = Served::start(Fake::default()).await;
    // No choice of logins or path lifts it, so the answer names neither.
    for share in [false, true] {
        let request = serde_json::json!({
            "source": url, "into": into.display().to_string(), "claude": false,
            "shareLogins": share,
            "allowHostPaths": [scratch().join("home").join(".claude/x")],
        });
        let (_, refused) = start_over(&served, request).await;
        let error = refused["error"].as_str().unwrap_or_default();
        assert!(error.contains("lies in the home"), "{refused}");
        assert!(refused.get("logins").is_none(), "{refused}");
        assert!(refused.get("hostAccess").is_none(), "{refused}");
    }
}

// Verifies: SEC-logins-host-or-none-chosen
#[tokio::test(flavor = "multi_thread")]
async fn a_start_refused_for_the_logins_names_their_programs_in_a_field_of_its_own() {
    let served = Served::start(Fake::default()).await;
    let folder = scratch().join("refused-logins").join("logins");
    std::fs::create_dir_all(&folder).unwrap();
    let env = |names: &[&str]| {
        let env = names
            .iter()
            .map(|n| (n.to_string(), format!("${{localEnv:{n}}}")));
        let env: serde_json::Map<_, _> = env.map(|(k, v)| (k, v.into())).collect();
        serde_json::json!({ "image": "debian", "containerEnv": env }).to_string()
    };
    let cases = [
        // A variable of a login the Definition reads from the host.
        (env(&["GH_TOKEN"]), "host:claude", vec!["gh"]),
        (env(&["ANTHROPIC_API_KEY"]), "host:gh", vec!["claude"]),
        (
            env(&["GH_TOKEN", "CLAUDE_CODE_OAUTH_TOKEN"]),
            "none",
            vec!["claude", "gh"],
        ),
    ];
    for (definition, logins, programs) in cases {
        std::fs::write(folder.join(".devcontainer.json"), &definition).unwrap();
        let request = serde_json::json!({
            "source": folder.display().to_string(), "claude": false, "logins": logins,
        });
        let (_, refused) = start_over(&served, request).await;
        assert!(refused["error"].is_string(), "{definition}: {refused}");
        assert_eq!(
            refused["logins"],
            serde_json::json!(programs),
            "{definition}: {refused}"
        );
    }
    // A refusal of another kind names no logins: a mount of a login is one of the home, which no
    // choice of logins lifts (SEC-home-via-workspace-and-logins §8).
    let mount = r#"{ "image": "debian", "mounts": [ "source=${localEnv:HOME}/.claude/x,target=/c,type=bind" ] }"#;
    std::fs::write(folder.join(".devcontainer.json"), mount).unwrap();
    let request = serde_json::json!({
        "source": folder.display().to_string(), "claude": false, "logins": "none",
    });
    let (_, refused) = start_over(&served, request).await;
    assert!(
        refused["error"]
            .as_str()
            .unwrap_or_default()
            .contains("lies in the home"),
        "{refused}"
    );
    assert!(refused.get("logins").is_none(), "{refused}");
    let request = serde_json::json!({ "source": "relative/folder" });
    let (_, refused) = start_over(&served, request).await;
    assert!(refused["error"].is_string(), "{refused}");
    assert!(refused.get("logins").is_none(), "{refused}");
}

// Verifies: SEC-home-via-workspace-and-logins
#[tokio::test(flavor = "multi_thread")]
async fn a_start_refused_for_a_mount_of_the_home_says_why_and_names_no_logins() {
    let served = Served::start(Fake::default()).await;
    let folder = scratch().join("refused-home").join("home-mount");
    std::fs::create_dir_all(&folder).unwrap();
    let definition = r#"{ "image": "debian",
        "mounts": [ "source=${localEnv:HOME}/.ssh,target=/s,type=bind,readonly" ] }"#;
    std::fs::write(folder.join(".devcontainer.json"), definition).unwrap();
    // No choice of logins lifts it, so the answer names none.
    for logins in ["host", "none"] {
        let request = serde_json::json!({
            "source": folder.display().to_string(), "claude": false, "logins": logins,
        });
        let (_, refused) = start_over(&served, request).await;
        let error = refused["error"].as_str().unwrap_or_default();
        assert!(error.contains("lies in the home"), "{logins}: {refused}");
        assert!(error.contains("→ /s"), "{logins}: {refused}");
        assert!(refused.get("logins").is_none(), "{logins}: {refused}");
    }
}

// Verifies: SEC-logins-host-or-none-chosen
#[tokio::test(flavor = "multi_thread")]
async fn a_git_url_that_mounts_the_login_folder_starts_without_it() {
    let url = "https://example.com/team/mounts.git";
    let into = scratch().join("into-mounts");
    let clone = into.join("mounts");
    std::fs::create_dir_all(clone.join(".git")).unwrap();
    std::fs::write(
        clone.join(".git/config"),
        format!("[remote \"origin\"]\n\turl = {url}\n"),
    )
    .unwrap();
    std::fs::write(
        clone.join(".devcontainer.json"),
        r#"{ "image": "debian", "mounts": [ "source=${localEnv:HOME}/.claude,target=/c,type=bind" ] }"#,
    )
    .unwrap();
    let served = Served::start(Fake::default()).await;
    let request = serde_json::json!({
        "source": url, "into": into.display().to_string(), "claude": false,
    });
    let (phases, done) = start_over(&served, request).await;
    assert_eq!(done["done"]["name"], "mounts", "{done}");
    for phase in ["logins-replaced", "logins-withheld"] {
        assert!(phases.iter().any(|p| p == phase), "{phase}: {phases:?}");
    }
}

/// A clone of `url` in a host folder `case`, made before, with the Definition `text`; the folder to
/// clone into.
fn clone_with(case: &str, url: &str, text: &str) -> std::path::PathBuf {
    let into = scratch().join(case);
    let name = url.rsplit('/').next().unwrap().trim_end_matches(".git");
    let clone = into.join(name);
    std::fs::create_dir_all(clone.join(".git")).unwrap();
    let origin = format!("[remote \"origin\"]\n\turl = {url}\n");
    std::fs::write(clone.join(".git/config"), origin).unwrap();
    std::fs::write(clone.join(".devcontainer.json"), text).unwrap();
    into
}

// Verifies: SEC-host-access-asked-each-start
#[tokio::test(flavor = "multi_thread")]
async fn a_git_url_starts_with_exactly_the_hosts_paths_and_variables_allowed_at_that_start() {
    let url = "https://example.com/team/reaches.git";
    let into = clone_with(
        "into-reaches",
        url,
        r#"{ "image": "debian", "containerEnv": { "T": "${localEnv:EDITOR}" },
             "mounts": [ "source=/brood-none/cache,target=/c,type=bind,readonly" ] }"#,
    );
    let served = Served::start(Fake::default()).await;
    // A trusted source gives a login, and none of this.
    let trusted = r#"{ "logins.trusted": { "example.com/team/*": "host" } }"#;
    let (status, _) = served.send_json("PATCH", "/api/v1/settings", trusted).await;
    assert_eq!(status, 200);
    let request = |paths: &[&str], env: &[&str]| {
        serde_json::json!({
            "source": url, "into": into.display().to_string(), "claude": false,
            "allowHostPaths": paths, "allowHostEnv": env,
        })
    };
    let (phases, refused) = start_over(&served, request(&[], &[])).await;
    assert_eq!(phases, ["cloning"], "{refused}");
    assert_eq!(
        refused["hostAccess"],
        serde_json::json!({
            "paths": [{ "path": "/brood-none/cache", "writable": false }],
            "env": ["EDITOR"],
        })
    );
    let error = refused["error"].as_str().unwrap();
    assert!(
        error.contains("--allow-host-path /brood-none/cache"),
        "{error}"
    );
    // What is allowed is named no more, and the rest still is.
    let (_, refused) = start_over(&served, request(&["/brood-none/cache"], &[])).await;
    assert_eq!(refused["hostAccess"]["paths"], serde_json::json!([]));
    assert_eq!(refused["hostAccess"]["env"], serde_json::json!(["EDITOR"]));
    // Both were allowed once, in two starts, and neither start told the other.
    let (_, refused) = start_over(&served, request(&[], &["EDITOR"])).await;
    assert_eq!(refused["hostAccess"]["env"], serde_json::json!([]));

    let all = request(&["/brood-none/cache"], &["EDITOR"]);
    let (_, done) = start_over(&served, all).await;
    assert_eq!(done["done"]["name"], "reaches", "{done}");
    // The container that exists keeps its mounts, and asks for nothing.
    let (_, done) = start_over(&served, request(&[], &[])).await;
    assert_eq!(done["done"]["name"], "reaches", "{done}");
}

// Verifies: API-app-ports-one-tab-each G-26
#[tokio::test(flavor = "multi_thread")]
async fn a_git_urls_container_that_exposes_is_refused_with_its_addresses_until_allowed() {
    let url = "https://example.com/team/exposes.git";
    let into = clone_with(
        "into-exposes",
        url,
        r#"{ "image": "debian", "appPort": "0.0.0.0:4320:4320" }"#,
    );
    // The fake's containers answer with the label of one created with the permission.
    let fake = Fake::default();
    fake.labels
        .lock()
        .unwrap()
        .insert("brood.exposed".into(), "0.0.0.0:4320".into());
    let served = Served::start(fake.clone()).await;
    let request = |allow: bool| {
        serde_json::json!({
            "source": url, "into": into.display().to_string(), "claude": false,
            "allowExposure": allow,
        })
    };
    let (_, done) = start_over(&served, request(true)).await;
    assert_eq!(done["done"]["name"], "exposes", "{done}");
    // The container exists and exposes: a start without the permission names its addresses.
    let (_, refused) = start_over(&served, request(false)).await;
    assert_eq!(
        refused["exposure"],
        serde_json::json!(["0.0.0.0:4320"]),
        "{refused}"
    );
    let error = refused["error"].as_str().unwrap();
    assert!(error.contains("--allow-exposure"), "{error}");
    let (_, done) = start_over(&served, request(true)).await;
    assert_eq!(done["done"]["name"], "exposes", "{done}");
}

// Verifies: SEC-host-ports-allowed-per-start G-27
#[tokio::test(flavor = "multi_thread")]
async fn a_git_urls_host_ports_are_refused_with_their_numbers_until_allowed_at_each_start() {
    let url = "https://example.com/team/ports.git";
    let into = clone_with(
        "into-ports",
        url,
        r#"{ "image": "debian", "customizations": { "brood": { "hostPorts": [9222] } } }"#,
    );
    // The fake's containers answer with the label of one created with the permission.
    let fake = Fake::default();
    fake.labels
        .lock()
        .unwrap()
        .insert("brood.host-ports".into(), "9222".into());
    let served = Served::start(fake.clone()).await;
    let request = |allow: bool| {
        serde_json::json!({
            "source": url, "into": into.display().to_string(), "claude": false,
            "allowHostPorts": allow,
        })
    };
    // A new container: refused before it is made, with the ports named.
    let (phases, refused) = start_over(&served, request(false)).await;
    assert_eq!(phases, ["cloning"], "{refused}");
    assert_eq!(refused["hostPorts"], serde_json::json!([9222]), "{refused}");
    let error = refused["error"].as_str().unwrap();
    assert!(error.contains("--allow-host-ports"), "{error}");
    let (_, done) = start_over(&served, request(true)).await;
    assert_eq!(done["done"]["name"], "ports", "{done}");
    // The container exists and reaches the port: its start asks again.
    let (_, refused) = start_over(&served, request(false)).await;
    assert_eq!(refused["hostPorts"], serde_json::json!([9222]), "{refused}");
    let (_, done) = start_over(&served, request(true)).await;
    assert_eq!(done["done"]["name"], "ports", "{done}");
}

// Verifies: SEC-host-access-asked-each-start
#[tokio::test(flavor = "multi_thread")]
async fn a_start_by_folder_asks_as_the_git_url_did_that_made_its_container() {
    let url = "https://example.com/team/again.git";
    let into = clone_with("into-again", url, r#"{ "image": "debian" }"#);
    let clone = std::fs::canonicalize(into.join("again")).unwrap();
    let served = Served::start(Fake::default()).await;
    let by_url = serde_json::json!({
        "source": url, "into": into.display().to_string(), "claude": false,
    });
    let (_, done) = start_over(&served, by_url).await;
    assert_eq!(done["done"]["name"], "again", "{done}");
    let (status, _) = served.post("/api/v1/workspaces/again/stop", "").await;
    assert!((200..300).contains(&status), "{status}");
    // Whoever works in the Workspace adds a command for the host.
    std::fs::write(
        clone.join(".devcontainer.json"),
        r#"{ "image": "debian", "initializeCommand": "touch RAN" }"#,
    )
    .unwrap();
    // As *Start* in the web UI asks.
    let by_folder = serde_json::json!({ "source": clone.display().to_string(), "claude": false });
    let (_, refused) = start_over(&served, by_folder).await;
    assert_eq!(refused["hostCommand"], r#""touch RAN""#, "{refused}");
    assert!(!clone.join("RAN").exists());
}

// Verifies: OPS-one-collector-shown-per-signal API-settings-file-with-program-keys G-42
#[tokio::test(flavor = "multi_thread")]
async fn the_next_container_gets_the_telemetrys_variables_once_it_is_on() {
    let home = scratch().join("home-of-telemetry");
    let source = home.join("sends");
    std::fs::create_dir_all(source.join(".devcontainer")).unwrap();
    std::fs::write(
        source.join(".devcontainer/devcontainer.json"),
        r#"{ "image": "debian" }"#,
    )
    .unwrap();
    let fake = Fake::default();
    let claude = "claude".to_string();
    let served = Served::start_at(fake.clone(), &claude, false, None, &home).await;
    let patch = async |json: &str| {
        let (status, body) = served.send_json("PATCH", "/api/v1/settings", json).await;
        let body: serde_json::Value = serde_json::from_slice(&body).unwrap();
        assert_eq!(status, 200, "{body}");
        body["telemetryIsOn"].as_bool().unwrap()
    };
    let start = async || {
        fake.containers.lock().unwrap().clear();
        let request =
            serde_json::json!({ "source": source.display().to_string(), "claude": false });
        let (_, done) = start_over(&served, request).await;
        assert!(done["done"].is_object(), "{done}");
        let created = fake.created.lock().unwrap().last().unwrap().clone();
        let own = created.into_iter().filter(|e| e.contains("TEL"));
        let labels = fake.containers.lock().unwrap()[0].labels.clone();
        let port = labels.get("brood.collector-port").cloned();
        (own.collect::<Vec<_>>(), port)
    };
    assert!(!patch(r#"{ "telemetry.protocol": "grpc" }"#).await);
    assert_eq!(start().await, (Vec::<String>::new(), None));
    assert!(patch(r#"{ "telemetry.otlp": "http://127.0.0.1" }"#).await);
    let (given, port) = start().await;
    assert_eq!(given.len(), 10, "{given:?}");
    // The collector of the host's loopback is reached at the container's own, through a port
    // the brood daemon holds.
    let endpoint = "OTEL_EXPORTER_OTLP_ENDPOINT=http://localhost:4317";
    assert!(given.iter().any(|e| e == endpoint), "{given:?}");
    assert!(
        given
            .iter()
            .any(|e| e == "OTEL_EXPORTER_OTLP_PROTOCOL=grpc")
    );
    assert_eq!(port.as_deref(), Some("4317"));
    assert!(!patch(r#"{ "telemetry.otlp": null }"#).await);
    assert_eq!(start().await, (Vec::<String>::new(), None));
}

// Verifies: SEC-logins-host-or-none-chosen
#[tokio::test(flavor = "multi_thread")]
async fn the_file_of_a_login_is_not_sent() {
    // A login's file at a mount point, as a Definition may place it; every Linux host mounts this
    // one.
    struct Gone(&'static str);
    impl Drop for Gone {
        fn drop(&mut self) {
            let _ = std::fs::remove_file(self.0);
        }
    }
    // The path is fixed, since the Brood Server compares the files of that name at each mount
    // point, so two runs at once, such as the gates of two worktrees, take turns by a lock beside
    // it: one would write over the other's file and remove it while the other asks for it.
    let lock = std::fs::File::create("/dev/shm/brood-test-hosts.yml.lock").unwrap();
    lock.lock().unwrap();
    // Removed also where the test fails, and one that a killed run left is written over.
    let file = Gone("/dev/shm/hosts.yml");
    std::fs::write(file.0, "secret").unwrap();
    let served = Served::start(Fake::with(TWO)).await;
    let path = format!("/api/v1/workspaces/alpha/file?path={}", file.0);
    let (status, body) = served.send("GET", &path).await;
    let body = String::from_utf8(body).unwrap();
    assert_eq!(status, 403, "{body}");
    assert!(!body.contains("secret"), "{body}");
    // The file was there to refuse while the API was asked for it.
    assert_eq!(std::fs::read_to_string(file.0).unwrap(), "secret");
}

// Verifies: API-settings-file-with-program-keys G-40
#[tokio::test(flavor = "multi_thread")]
async fn the_settings_are_read_changed_and_hold_for_the_next_start() {
    let home = scratch().join("home-of-settings");
    std::fs::create_dir_all(&home).unwrap();
    let file = home.join(".config/brood/settings.json");
    let claude = "claude".to_string();
    let served = Served::start_at(Fake::default(), &claude, false, None, &home).await;
    let value = |body: &[u8], key: &str| {
        let body: serde_json::Value = serde_json::from_slice(body).unwrap();
        let settings = body["settings"].as_array().unwrap().clone();
        settings.into_iter().find(|s| s["key"] == key).unwrap()
    };
    let patch = async |json: &str| served.send_json("PATCH", "/api/v1/settings", json).await;
    let (status, body) = served.send("GET", "/api/v1/settings").await;
    assert_eq!(status, 200);
    assert_eq!(
        value(&body, "start.claude"),
        serde_json::json!({
            "key": "start.claude", "value": true, "from": "built-in", "topic": "claude"
        })
    );
    let (status, body) = patch(r#"{ "start.claude": false, "start.cloneInto": "/src" }"#).await;
    assert_eq!(status, 200, "{}", String::from_utf8_lossy(&body));
    assert_eq!(value(&body, "start.claude")["value"], false);
    assert_eq!(value(&body, "start.cloneInto")["from"], "file");
    // Each login of a local folder is its own key, and a change of one leaves the other.
    assert_eq!(value(&body, "logins.claude")["value"], "on");
    assert_eq!(value(&body, "logins.gh")["value"], "auto");
    let (status, body) = patch(r#"{ "logins.gh": "off" }"#).await;
    assert_eq!(status, 200, "{}", String::from_utf8_lossy(&body));
    assert_eq!(value(&body, "logins.gh")["from"], "file");
    assert_eq!(value(&body, "logins.claude")["from"], "built-in");
    let kept = std::fs::read_to_string(&file).unwrap();

    // A change not allowed is refused whole.
    for (wrong, says) in [
        (r#"{ "logins.default": "host" }"#, "'logins.default'"),
        (r#"{ "logins.gh": "host" }"#, "logins.gh"),
        (
            r#"{ "start.cloneInto": "/other", "start.claude": 1 }"#,
            "start.claude",
        ),
        (r#"{ "start.cloneInto": "/other", "nope": true }"#, "'nope'"),
        (
            r#"{ "start.cloneInto": "/other", "logins.trusted": { "github.com/*": "host" } }"#,
            "logins.trusted",
        ),
        ("[]", "JSON object"),
    ] {
        let (status, body) = patch(wrong).await;
        let body = String::from_utf8_lossy(&body).into_owned();
        assert_eq!(status, 400, "{wrong}: {body}");
        assert!(body.contains(says), "{wrong}: {body}");
        assert_eq!(std::fs::read_to_string(&file).unwrap(), kept, "{wrong}");
    }

    // The next start holds to the file.
    let source = scratch().join("src").join("settings");
    std::fs::create_dir_all(&source).unwrap();
    std::fs::write(
        source.join(".devcontainer.json"),
        r#"{ "image": "debian" }"#,
    )
    .unwrap();
    let source = source.display().to_string();
    let (_, done) = start_over(&served, serde_json::json!({ "source": source })).await;
    assert_eq!(done["done"]["claude"]["state"], "skipped", "{done}");

    let (status, body) = patch(r#"{ "start.claude": null }"#).await;
    assert_eq!(status, 200);
    assert_eq!(value(&body, "start.claude")["from"], "built-in");

    // A fault of the file is told by its name, and starts nothing.
    std::fs::write(&file, "{").unwrap();
    let (status, body) = served.send("GET", "/api/v1/settings").await;
    let body = String::from_utf8_lossy(&body).into_owned();
    assert_eq!(status, 500, "{body}");
    assert!(body.contains("settings.json"), "{body}");
    let (_, failed) = start_over(&served, serde_json::json!({ "source": source })).await;
    let error = failed["error"].as_str().unwrap_or_default();
    assert!(error.contains("settings.json"), "{failed}");
}

// Verifies: SEC-logins-host-or-none-chosen
#[tokio::test(flavor = "multi_thread")]
async fn the_logins_a_start_gives_without_a_choice_are_told_for_a_folder_and_a_url() {
    let home = scratch().join("home-of-usual-logins");
    std::fs::create_dir_all(home.join(".config/brood")).unwrap();
    std::fs::write(
        home.join(".config/brood/settings.json"),
        r#"{ "logins.trusted": { "example.com/me/*": "host" } }"#,
    )
    .unwrap();
    // A folder whose repository has a GitHub remote, and one whose has none.
    let repository = |name: &str, url: &str| {
        let folder = scratch().join("src").join(name);
        std::fs::create_dir_all(folder.join(".git")).unwrap();
        let config = format!("[remote \"origin\"]\n\turl = {url}\n");
        std::fs::write(folder.join(".git/config"), config).unwrap();
        format!("?folder={}", folder.display())
    };
    let on_github = repository("usual-github", "git@github.com:me/app.git");
    let elsewhere = repository("usual-elsewhere", "https://example.com/me/app.git");
    let served = Served::start_at(Fake::default(), "claude", false, None, &home).await;
    let found = "the GitHub remote origin (git@github.com:me/app.git)";
    for (query, logins, trusted, by_remote) in [
        (on_github.as_str(), "host", None, Some(found)),
        (
            elsewhere.as_str(),
            "host:claude",
            None,
            Some("no GitHub remote"),
        ),
        // No folder named, no remote asked.
        ("", "host:claude", None, None),
        ("?folder=src/relative", "host:claude", None, None),
        (
            "?url=https://example.com/me/app.git",
            "host",
            Some("example.com/me/*"),
            None,
        ),
        ("?url=https://example.com/other/app.git", "none", None, None),
        (
            "?url=https://example.com.evil.test/me/app",
            "none",
            None,
            None,
        ),
        ("?url=https://github.com/me/app.git", "none", None, None),
    ] {
        let (status, body) = served
            .send("GET", &format!("/api/v1/usual-logins{query}"))
            .await;
        let answer: serde_json::Value = serde_json::from_slice(&body).unwrap();
        assert_eq!(status, 200, "{query}");
        assert_eq!(answer["logins"], logins, "{query}");
        assert_eq!(answer["trusted"].as_str(), trusted, "{query}");
        let told = answer["byRemote"].as_str();
        match by_remote {
            Some(says) => assert!(told.is_some_and(|t| t.contains(says)), "{query}: {answer}"),
            None => assert_eq!(told, None, "{query}"),
        }
    }
}

// Verifies: API-ui-through-local-http-api ARC-workspace-paths-and-clone-targets
#[tokio::test(flavor = "multi_thread")]
async fn a_preview_of_a_start_tells_a_git_url_from_a_folder_and_where_the_setting_clones_it() {
    let json = |body: &[u8]| serde_json::from_slice::<serde_json::Value>(body).unwrap();
    let escaped = |text: &str| {
        text.replace('@', "%40")
            .replace(':', "%3A")
            .replace('/', "%2F")
    };
    let preview = |source: &str, into: Option<&str>| {
        let into = into.map_or(String::new(), |i| format!("&into={}", escaped(i)));
        format!("/api/v1/start/preview?source={}{into}", escaped(source))
    };
    let url = "https://example.com/me/app.git";
    let scp = "git@example.com:me/app.git";
    // Without the setting, a Git URL clones into the volume.
    let served = Served::start(Fake::default()).await;
    let (status, body) = served.send("GET", &preview(url, None)).await;
    assert_eq!(
        (status, json(&body)),
        (
            200,
            serde_json::json!({
                "gitUrl": true, "into": null, "intoFromSetting": false, "name": "app",
                "clonesTo": null, "folder": null,
            })
        )
    );

    let home = scratch().join("home-of-preview");
    std::fs::create_dir_all(home.join(".config/brood")).unwrap();
    std::fs::write(
        home.join(".config/brood/settings.json"),
        r#"{ "start.cloneInto": "/src" }"#,
    )
    .unwrap();
    let served = Served::start_at(Fake::default(), "claude", false, None, &home).await;
    // `foo` is a folder to `brood up`, as are a path and a home's; the setting fills in no folder.
    for (folder, name) in [
        ("foo", "foo"),
        ("/home/me/app", "app"),
        ("~/app", "app"),
        ("./app", "app"),
    ] {
        let (status, body) = served.send("GET", &preview(folder, None)).await;
        assert_eq!(
            (status, json(&body)),
            (
                200,
                serde_json::json!({
                    "gitUrl": false, "into": null, "intoFromSetting": false, "name": name,
                    "clonesTo": null, "folder": null,
                })
            ),
            "{folder}"
        );
    }
    // The setting's folder holds where the start names none; one the start names wins, and an
    // empty one is the volume. A folder is named as the start records it, without a trailing
    // slash.
    let named = scratch().join("named/src");
    let (named, typed) = (named.display().to_string(), format!("{}/", named.display()));
    let named_app = format!("{named}/app");
    for (source, into, answer) in [
        (url, None, ("/src", true, "/src/app")),
        (scp, None, ("/src", true, "/src/app")),
        (
            url,
            Some(typed.as_str()),
            (named.as_str(), false, named_app.as_str()),
        ),
    ] {
        let (status, body) = served.send("GET", &preview(source, into)).await;
        let (into, from_setting, clones_to) = answer;
        assert_eq!(
            (status, json(&body)),
            (
                200,
                serde_json::json!({
                    "gitUrl": true, "into": into, "intoFromSetting": from_setting, "name": "app",
                    "clonesTo": clones_to, "folder": null,
                })
            ),
            "{source}"
        );
    }
    let (status, body) = served.send("GET", &preview(url, Some(""))).await;
    let answer = json(&body);
    assert_eq!(
        (
            status,
            &answer["into"],
            &answer["intoFromSetting"],
            &answer["clonesTo"]
        ),
        (
            200,
            &serde_json::Value::Null,
            &serde_json::json!(false),
            &serde_json::Value::Null
        )
    );
    // A URL whose path names no repository gives no name, as the start refuses it.
    let (status, body) = served
        .send("GET", &preview("https://example.com/", None))
        .await;
    let answer = json(&body);
    assert_eq!(
        (status, &answer["name"], &answer["clonesTo"]),
        (200, &serde_json::Value::Null, &serde_json::Value::Null)
    );
    let (status, body) = served.send("GET", "/api/v1/start/preview").await;
    assert_eq!(status, 400);
    assert!(
        json(&body)["error"].as_str().unwrap().contains("source"),
        "{body:?}"
    );
}

// Verifies: API-ui-through-local-http-api ARC-workspace-paths-and-clone-targets G-6
#[tokio::test(flavor = "multi_thread")]
async fn a_preview_names_the_folder_a_start_records_where_into_lies_through_a_link() {
    // A stand-in for a host whose `/home` is a link to `/var/home`: `home` leads to `var-home`,
    // which holds a clone made before.
    let url = "https://example.com/me/linked-app.git";
    let root = scratch().join("preview-through-a-link");
    let real = root.join("var-home");
    let clone = real.join("linked-app");
    std::fs::create_dir_all(clone.join(".git")).unwrap();
    std::fs::write(
        clone.join(".git/config"),
        format!("[remote \"origin\"]\n\turl = {url}\n"),
    )
    .unwrap();
    std::fs::write(clone.join(".devcontainer.json"), r#"{ "image": "debian" }"#).unwrap();
    let linked = root.join("home");
    std::os::unix::fs::symlink(&real, &linked).unwrap();
    let fake = Fake::default();
    let served = Served::start(fake.clone()).await;
    let preview = |into: &std::path::Path| {
        format!(
            "/api/v1/start/preview?source={}&into={}",
            url.replace(':', "%3A").replace('/', "%2F"),
            into.display().to_string().replace('/', "%2F")
        )
    };
    let (status, body) = served.send("GET", &preview(&linked)).await;
    let answer: serde_json::Value = serde_json::from_slice(&body).unwrap();
    assert_eq!(status, 200, "{answer}");
    assert_eq!(answer["into"], real.display().to_string(), "{answer}");
    assert_eq!(answer["clonesTo"], clone.display().to_string(), "{answer}");
    // A start with the same `into` records that folder for its Workspace.
    let (_, done) = start_over(
        &served,
        serde_json::json!({
            "source": url, "into": linked.display().to_string(), "claude": false,
        }),
    )
    .await;
    assert_eq!(done["done"]["name"], "linked-app", "{done}");
    let recorded = fake
        .containers
        .lock()
        .unwrap()
        .iter()
        .find_map(|c| c.labels.get("brood.source").cloned());
    assert_eq!(recorded.as_deref(), answer["clonesTo"].as_str(), "{done}");
    // A folder that does not exist yet lies below the link's target too, where the start makes it.
    let (status, body) = served.send("GET", &preview(&linked.join("new/src"))).await;
    let answer: serde_json::Value = serde_json::from_slice(&body).unwrap();
    assert_eq!(status, 200, "{answer}");
    let new = real.join("new/src");
    assert_eq!(answer["into"], new.display().to_string(), "{answer}");
    assert_eq!(
        answer["clonesTo"],
        new.join("linked-app").display().to_string(),
        "{answer}"
    );
}

// Verifies: API-ui-through-local-http-api ARC-workspace-paths-and-clone-targets
#[tokio::test(flavor = "multi_thread")]
async fn a_preview_names_the_folder_where_dots_after_a_link_lead() {
    // `x` links to `data/x`, and `data/new` does not exist yet.
    let url = "https://example.com/me/dotted-app.git";
    let root = scratch().join("preview-dots-after-a-link");
    std::fs::create_dir_all(root.join("data/x")).unwrap();
    std::os::unix::fs::symlink(root.join("data/x"), root.join("x")).unwrap();
    let into = root.join("x/../new");
    let new = root.join("data/new");
    let fake = Fake::default();
    let served = Served::start(fake.clone()).await;
    let preview = format!(
        "/api/v1/start/preview?source={}&into={}",
        url.replace(':', "%3A").replace('/', "%2F"),
        into.display().to_string().replace('/', "%2F")
    );
    let (status, body) = served.send("GET", &preview).await;
    let answer: serde_json::Value = serde_json::from_slice(&body).unwrap();
    assert_eq!(status, 200, "{answer}");
    assert_eq!(answer["into"], new.display().to_string(), "{answer}");
    let clone = new.join("dotted-app");
    assert_eq!(answer["clonesTo"], clone.display().to_string(), "{answer}");
    assert!(!new.exists());

    // Once the clone lies there, the preview names it again, and a start records it.
    std::fs::create_dir_all(clone.join(".git")).unwrap();
    std::fs::write(
        clone.join(".git/config"),
        format!("[remote \"origin\"]\n\turl = {url}\n"),
    )
    .unwrap();
    std::fs::write(clone.join(".devcontainer.json"), r#"{ "image": "debian" }"#).unwrap();
    let (_, body) = served.send("GET", &preview).await;
    let again: serde_json::Value = serde_json::from_slice(&body).unwrap();
    assert_eq!(again["clonesTo"], answer["clonesTo"], "{again}");
    let (_, done) = start_over(
        &served,
        serde_json::json!({
            "source": url, "into": into.display().to_string(), "claude": false,
        }),
    )
    .await;
    assert_eq!(done["done"]["name"], "dotted-app", "{done}");
    let recorded = fake
        .containers
        .lock()
        .unwrap()
        .iter()
        .find_map(|c| c.labels.get("brood.source").cloned());
    assert_eq!(recorded.as_deref(), answer["clonesTo"].as_str(), "{done}");
}

// Verifies: API-ui-through-local-http-api ARC-workspace-paths-and-clone-targets
#[tokio::test(flavor = "multi_thread")]
async fn a_preview_names_the_folder_a_start_of_a_local_folder_records_through_a_link() {
    // A stand-in for a host whose `/home` is a link to `/var/home`.
    let root = scratch().join("preview-of-a-folder-through-a-link");
    let real = root.join("var-home/linked-folder");
    std::fs::create_dir_all(&real).unwrap();
    std::fs::write(real.join(".devcontainer.json"), r#"{ "image": "debian" }"#).unwrap();
    std::os::unix::fs::symlink(root.join("var-home"), root.join("home")).unwrap();
    // As typed: through the link, with a trailing slash.
    let typed = format!("{}/home/linked-folder/", root.display());
    let fake = Fake::default();
    let served = Served::start(fake.clone()).await;
    let preview = |source: &str| {
        format!(
            "/api/v1/start/preview?source={}",
            source.replace('/', "%2F")
        )
    };
    let (status, body) = served.send("GET", &preview(&typed)).await;
    let answer: serde_json::Value = serde_json::from_slice(&body).unwrap();
    assert_eq!(status, 200, "{answer}");
    assert_eq!(answer["folder"], real.display().to_string(), "{answer}");
    assert_eq!(answer["into"], serde_json::Value::Null, "{answer}");
    // A start of the folder as typed records that folder for its Workspace.
    let (_, done) = start_over(
        &served,
        serde_json::json!({ "source": typed, "claude": false }),
    )
    .await;
    assert_eq!(done["done"]["name"], "linked-folder", "{done}");
    let recorded = fake
        .containers
        .lock()
        .unwrap()
        .iter()
        .find_map(|c| c.labels.get("brood.source").cloned());
    assert_eq!(recorded.as_deref(), answer["folder"].as_str(), "{done}");
    // A link to the folder itself names the Workspace by the folder it leads to, as the start does.
    let alias = root.join("alias");
    std::os::unix::fs::symlink(&real, &alias).unwrap();
    let (status, body) = served
        .send("GET", &preview(&alias.display().to_string()))
        .await;
    let answer: serde_json::Value = serde_json::from_slice(&body).unwrap();
    assert_eq!(status, 200, "{answer}");
    assert_eq!(answer["folder"], real.display().to_string(), "{answer}");
    assert_eq!(answer["name"], "linked-folder", "{answer}");
    // A folder a start refuses has none: one that is not there, and a relative one, though the
    // test's working folder holds `src`.
    assert!(std::path::Path::new("src").is_dir());
    for refused in [root.join("home/none").display().to_string(), "src".into()] {
        let (status, body) = served.send("GET", &preview(&refused)).await;
        let answer: serde_json::Value = serde_json::from_slice(&body).unwrap();
        assert_eq!(status, 200, "{answer}");
        assert_eq!(
            answer["folder"],
            serde_json::Value::Null,
            "{refused}: {answer}"
        );
    }
}

// Verifies: API-host-folder-reads-bounded ARC-workspace-paths-and-clone-targets
#[tokio::test(flavor = "multi_thread")]
async fn a_preview_names_a_relative_folder_by_its_text_without_a_read() {
    let root = scratch().join("preview-of-a-relative-folder");
    let real = root.join("real-folder");
    std::fs::create_dir_all(&real).unwrap();
    let link = root.join("link-to-it");
    let _ = std::fs::remove_file(&link);
    std::os::unix::fs::symlink(&real, &link).unwrap();
    // The link as a relative path from the working folder of `brood serve`, which is the test's.
    let up = std::env::current_dir().unwrap().components().count() - 1;
    let relative = format!(
        "{}{}",
        "../".repeat(up),
        link.display().to_string().trim_start_matches('/')
    );
    assert!(std::path::Path::new(&relative).is_dir(), "{relative}");
    let served = Served::start(Fake::default()).await;
    let (status, body) = served
        .send(
            "GET",
            &format!(
                "/api/v1/start/preview?source={}",
                relative.replace('/', "%2F")
            ),
        )
        .await;
    let answer: serde_json::Value = serde_json::from_slice(&body).unwrap();
    assert_eq!(status, 200, "{answer}");
    // A read would follow the link and give the name of the folder it leads to.
    assert_eq!(answer["name"], "link-to-it", "{answer}");
    assert_eq!(answer["folder"], serde_json::Value::Null, "{answer}");
}

/// The bound a test gives a folder it holds, and what a start, a clone, or the start preview may
/// take beyond it: far below the bound of 10 seconds that holds for every other folder.
const HELD_FOR: Duration = Duration::from_millis(20);
const MARGIN: Duration = Duration::from_secs(3);

// Verifies: API-host-folder-reads-bounded ARC-workspace-paths-and-clone-targets Q-6
#[tokio::test(flavor = "multi_thread")]
async fn a_start_of_a_folder_that_does_not_answer_fails_within_the_bound() {
    let source = scratch().join("src").join("does-not-answer");
    std::fs::create_dir_all(&source).unwrap();
    std::fs::write(
        source.join(".devcontainer.json"),
        r#"{ "image": "debian" }"#,
    )
    .unwrap();
    let served = Served::start(Fake::default()).await;
    let held = brood_core::bounded::hold(&source, HELD_FOR);
    let began = Instant::now();
    let (_, failed) = start_over(
        &served,
        serde_json::json!({ "source": source.display().to_string(), "claude": false }),
    )
    .await;
    let took = began.elapsed();
    assert!(held.reads() > 0, "{failed}");
    drop(held);
    let error = failed["error"].as_str().unwrap_or_default();
    assert!(
        error.contains(&brood_core::bounded::late(&source, HELD_FOR)),
        "{failed}"
    );
    assert!(took < HELD_FOR + MARGIN, "{took:?}");
}

// Verifies: API-host-folder-reads-bounded ARC-workspace-paths-and-clone-targets Q-6
#[tokio::test(flavor = "multi_thread")]
async fn a_clone_into_a_host_folder_that_does_not_answer_fails_within_the_bound() {
    let into = scratch().join("clones-that-do-not-answer");
    std::fs::create_dir_all(&into).unwrap();
    let fake = Fake::default();
    let served = Served::start(fake.clone()).await;
    let held = brood_core::bounded::hold(&into, HELD_FOR);
    let began = Instant::now();
    let (_, failed) = start_over(
        &served,
        serde_json::json!({
            "source": "https://example.com/me/held-app.git",
            "into": into.display().to_string(),
            "claude": false,
        }),
    )
    .await;
    let took = began.elapsed();
    assert!(held.reads() > 0, "{failed}");
    drop(held);
    let error = failed["error"].as_str().unwrap_or_default();
    assert!(
        error.contains(&brood_core::bounded::late(&into, HELD_FOR)),
        "{failed}"
    );
    assert!(took < HELD_FOR + MARGIN, "{took:?}");
    // Nothing is cloned there.
    assert!(!into.join("held-app").exists(), "{failed}");
}

// Verifies: API-host-folder-reads-bounded ARC-workspace-paths-and-clone-targets Q-6
#[tokio::test(flavor = "multi_thread")]
async fn a_preview_of_a_folder_that_does_not_answer_is_answered_with_504() {
    let root = scratch().join("preview-that-does-not-answer");
    let (folder, into) = (root.join("folder"), root.join("into"));
    for made in [&folder, &into] {
        std::fs::create_dir_all(made).unwrap();
    }
    let served = Served::start(Fake::default()).await;
    let held = brood_core::bounded::hold(&root, HELD_FOR);
    let escaped = |text: &str| text.replace(':', "%3A").replace('/', "%2F");
    let url = "https://example.com/me/app.git";
    for (query, late) in [
        (
            format!("source={}", escaped(&folder.display().to_string())),
            &folder,
        ),
        (
            format!(
                "source={}&into={}",
                escaped(url),
                escaped(&into.display().to_string())
            ),
            &into,
        ),
    ] {
        let began = Instant::now();
        let (status, body) = served
            .send("GET", &format!("/api/v1/start/preview?{query}"))
            .await;
        let took = began.elapsed();
        let answer: serde_json::Value = serde_json::from_slice(&body).unwrap();
        assert_eq!(status, 504, "{query}: {answer}");
        assert_eq!(
            answer["error"],
            brood_core::bounded::late(late, HELD_FOR),
            "{query}"
        );
        assert!(took < HELD_FOR + MARGIN, "{query}: {took:?}");
    }
    assert_eq!(held.reads(), 2);
    drop(held);
    // Let go, the folder is previewed as before.
    let (status, _) = served
        .send(
            "GET",
            &format!(
                "/api/v1/start/preview?source={}",
                escaped(&folder.display().to_string())
            ),
        )
        .await;
    assert_eq!(status, 200);
}

// Verifies: SEC-logins-host-or-none-chosen
#[tokio::test(flavor = "multi_thread")]
async fn brood_keeps_no_profiles_and_leaves_those_of_an_older_brood_alone() {
    let home = scratch().join("home-of-logins");
    // The profile of an older brood, which no endpoint lists or removes.
    let older = home.join(".config/brood/logins/work/claude");
    std::fs::create_dir_all(&older).unwrap();
    std::fs::write(older.join("settings.json"), "{}").unwrap();
    let fake = Fake::default();
    let served = Served::start_at(fake.clone(), "claude", false, None, &home).await;
    for (method, path) in [
        ("GET", "/api/v1/logins"),
        ("POST", "/api/v1/logins"),
        ("DELETE", "/api/v1/logins/work"),
    ] {
        let (status, _) = served
            .send_json(method, path, r#"{ "name": "work" }"#)
            .await;
        assert!(status == 404 || status == 405, "{method} {path}: {status}");
    }
    let source = scratch().join("src").join("no-profiles");
    std::fs::create_dir_all(&source).unwrap();
    std::fs::write(
        source.join(".devcontainer.json"),
        r#"{ "image": "debian" }"#,
    )
    .unwrap();
    let start = |logins: &str| {
        serde_json::json!({
            "source": source.display().to_string(), "claude": false, "logins": logins,
        })
    };
    for logins in ["work", "host:claude,work:gh"] {
        let (_, refused) = start_over(&served, start(logins)).await;
        let error = refused["error"].as_str().unwrap_or_default();
        assert!(
            error.contains("keeps no profiles") && error.contains("host or none"),
            "{refused}"
        );
    }
    let (_, done) = start_over(&served, start("host")).await;
    assert!(done["done"].is_object(), "{done}");
    assert_eq!(
        std::fs::read_to_string(older.join("settings.json")).unwrap(),
        "{}"
    );
}

// Verifies: SEC-home-via-workspace-and-logins
#[tokio::test(flavor = "multi_thread")]
async fn a_container_that_binds_the_home_is_refused_by_the_api_until_rebuilt() {
    let home = scratch().join("home-of-held");
    std::fs::create_dir_all(&home).unwrap();
    let fake = Fake::default();
    let served = Served::start_at(fake.clone(), "claude", false, None, &home).await;
    let source = scratch().join("src").join("held");
    std::fs::create_dir_all(&source).unwrap();
    std::fs::write(
        source.join(".devcontainer.json"),
        r#"{ "image": "debian" }"#,
    )
    .unwrap();
    let start = serde_json::json!({
        "source": source.display().to_string(), "claude": false, "logins": "none",
    });
    let (_, done) = start_over(&served, start.clone()).await;
    assert!(done["done"].is_object(), "{done}");
    // Made by hand, or by a brood before the home's rule, and stopped.
    let ssh = std::fs::canonicalize(&home).unwrap().join(".ssh");
    let ssh = ssh.display().to_string();
    *fake.binds.lock().unwrap() = vec![(ssh.clone(), "/root/.ssh".into())];
    fake.set_state("held", "exited");
    let starts = |fake: &Fake| {
        let changes = fake.changes.lock().unwrap();
        changes.iter().filter(|c| c.starts_with("start ")).count()
    };
    let before = starts(&fake);
    let (_, refused) = start_over(&served, start).await;
    let error = refused["error"].as_str().unwrap_or_default();
    for named in [format!("{ssh} → /root/.ssh"), "`brood rebuild held`".into()] {
        assert!(error.contains(&named), "{named}: {refused}");
    }
    assert_eq!(starts(&fake), before, "{refused}");
}

/// Sends a start request, and returns the phases reported and the last message.
async fn start_over(
    served: &Served,
    request: serde_json::Value,
) -> (Vec<String>, serde_json::Value) {
    let mut socket = served.socket("/api/v1/start").await.unwrap();
    socket
        .send(Message::Text(request.to_string().into()))
        .await
        .unwrap();
    let mut phases = Vec::new();
    loop {
        let message = next_text(&mut socket).await;
        match message["phase"].as_str() {
            Some(phase) => phases.push(phase.to_string()),
            None => return (phases, message),
        }
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn claude_runs_headless_with_a_prompt_and_reports_its_status() {
    //! Verifies: API-chat-holds-one-restartable-claude G-33
    let served = Served::start(Fake::with(TWO)).await;
    let (status, body) = served
        .post(
            "/api/v1/workspaces/alpha/claude",
            r#"{ "prompt": "say hi", "args": ["--verbose"] }"#,
        )
        .await;
    assert_eq!(status, 200, "{}", String::from_utf8_lossy(&body));
    let answer: serde_json::Value = serde_json::from_slice(&body).unwrap();
    let folder = scratch().join("work").display().to_string();
    assert_eq!(
        answer["stdout"],
        format!("stub[-p say hi --verbose] in {folder} got[]\n"),
        "{answer}"
    );
    assert_eq!(answer["truncated"], false);
    assert_eq!(
        answer["exit"],
        serde_json::json!({ "code": 7, "signal": 0 })
    );
    let (status, _) = served
        .post("/api/v1/workspaces/beta/claude", r#"{ "prompt": "x" }"#)
        .await;
    assert_eq!(status, 409);
}

/// Starts a detached prompt of `claude`, a script in place of Claude Code, and returns the server
/// and the Session's id.
async fn detached(fake: Fake, name: &str, claude: &str) -> (Served, u64) {
    use std::os::unix::fs::PermissionsExt;
    let path = scratch().join(name);
    std::fs::write(&path, format!("#!/bin/sh\n{claude}")).unwrap();
    std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o755)).unwrap();
    let served = Served::start_with(fake, &path.display().to_string()).await;
    let asked = served.post(
        "/api/v1/workspaces/alpha/claude",
        r#"{ "prompt": "say hi", "args": ["--verbose"], "detach": true }"#,
    );
    // The bound only fails a run that waits for Claude Code to end.
    let (status, body) = tokio::time::timeout(Duration::from_secs(20), asked)
        .await
        .expect("an answer while Claude Code runs");
    assert_eq!(status, 200, "{}", String::from_utf8_lossy(&body));
    let answer: serde_json::Value = serde_json::from_slice(&body).unwrap();
    let id = answer["session"].as_u64().expect("a Session id");
    assert_eq!(answer, serde_json::json!({ "session": id }));
    (served, id)
}

#[tokio::test(flavor = "multi_thread")]
async fn a_detached_prompt_is_read_while_claude_code_runs() {
    //! Verifies: API-chat-holds-one-restartable-claude G-33
    // It ends only once the test saw its first line, and finds its input at the end at once.
    let seen = scratch().join("detached-seen");
    let _ = std::fs::remove_file(&seen);
    let script = format!(
        "read -r line\necho \"first [$*] got[$line]\"\n\
         until [ -e {} ]; do sleep 0.05; done\necho last\nexit 3\n",
        seen.display()
    );
    let (served, id) = detached(Fake::with(TWO), "claude-detached", &script).await;
    let mut socket = served
        .socket(&format!("/api/v1/workspaces/alpha/process?session={id}"))
        .await
        .unwrap();
    let first = next_text(&mut socket).await;
    assert_eq!(
        first["stdout"], "first [-p say hi --verbose] got[]\n",
        "{first}"
    );
    std::fs::write(&seen, "").unwrap();
    assert_eq!(next_text(&mut socket).await["stdout"], "last\n");
    assert_eq!(next_text(&mut socket).await["exit"]["code"], 3);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_detached_prompt_keeps_its_last_line_past_every_limit() {
    //! Verifies: API-chat-holds-one-restartable-claude
    // 6 MiB before anybody reads, more than the waiting endpoint and the Session keep.
    let printed = scratch().join("long-printed");
    let _ = std::fs::remove_file(&printed);
    let script = format!(
        "head -c 6291456 /dev/zero | tr '\\0' x\necho\necho the-result\ntouch {}\n",
        printed.display()
    );
    let (served, id) = detached(Fake::with(TWO), "claude-long", &script).await;
    wait::until("the script did not end", async || printed.exists()).await;
    let mut socket = served
        .socket(&format!("/api/v1/workspaces/alpha/process?session={id}"))
        .await
        .unwrap();
    let mut tail = String::new();
    loop {
        let message = next_text(&mut socket).await;
        if message.get("exit").is_some() {
            break;
        }
        tail.push_str(message["stdout"].as_str().unwrap_or_default());
    }
    assert!(tail.ends_with("x\nthe-result\n"), "{} bytes", tail.len());
}

#[tokio::test(flavor = "multi_thread")]
async fn claude_held_open_answers_line_by_line_and_outlives_its_client() {
    //! Verifies: API-chat-holds-one-restartable-claude G-33 G-34
    use std::os::unix::fs::PermissionsExt;
    let path = scratch().join("claude-held");
    let script = "#!/bin/sh\necho \"held [$*]\"\n\
                  while read -r line; do echo \"got $line\"; done\necho closed\n";
    std::fs::write(&path, script).unwrap();
    std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o755)).unwrap();
    let served = Served::start_with(Fake::with(TWO), &path.display().to_string()).await;
    let at = "/api/v1/workspaces/alpha/claude";
    for refused in [
        r#"{ "open": true, "prompt": "x" }"#,
        r#"{ "args": ["--verbose"] }"#,
    ] {
        let (status, body) = served.post(at, refused).await;
        assert_eq!(status, 400, "{refused}: {}", String::from_utf8_lossy(&body));
    }
    let (status, body) = served
        .post(at, r#"{ "open": true, "args": ["--verbose"] }"#)
        .await;
    assert_eq!(status, 200, "{}", String::from_utf8_lossy(&body));
    let answer: serde_json::Value = serde_json::from_slice(&body).unwrap();
    let id = answer["session"].as_u64().expect("a Session id");
    let process = format!("/api/v1/workspaces/alpha/process?session={id}");

    // What the client reads up to a line, since the output may come in parts.
    async fn up_to(socket: &mut Socket, line: &str) -> String {
        let mut seen = String::new();
        while !seen.ends_with(line) {
            let message = next_text(socket).await;
            assert!(message.get("exit").is_none(), "{seen:?} {message}");
            seen.push_str(message["stdout"].as_str().unwrap_or_default());
        }
        seen
    }
    let mut first = served.socket(&process).await.unwrap();
    assert_eq!(
        up_to(&mut first, "]\n").await,
        "held [-p --verbose]\n",
        "no prompt among the arguments"
    );
    for line in ["one", "two"] {
        let sent = Message::Binary(format!("{line}\n").into_bytes().into());
        first.send(sent).await.unwrap();
        up_to(&mut first, &format!("got {line}\n")).await;
    }
    drop(first);
    // It runs on, and the next client finds what was said and goes on.
    let mut next = served.socket(&process).await.unwrap();
    let kept = up_to(&mut next, "got two\n").await;
    assert!(kept.contains("got one\n"), "{kept:?}");
    next.send(Message::Binary(b"three\n".to_vec().into()))
        .await
        .unwrap();
    up_to(&mut next, "got three\n").await;
    let (status, _) = served
        .post(
            &format!("/api/v1/workspaces/alpha/sessions/{id}/kill"),
            r#"{ "signal": "TERM" }"#,
        )
        .await;
    assert_eq!(status, 200);
    loop {
        let message = next_text(&mut next).await;
        if let Some(exit) = message.get("exit") {
            assert_eq!(exit["signal"], 15, "{message}");
            break;
        }
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn claude_opens_interactively_in_the_terminal() {
    let served = Served::start(Fake::with(TWO)).await;
    let mut socket = served
        .socket("/api/v1/workspaces/alpha/terminal?claude=true")
        .await
        .unwrap();
    // Claude Code takes what the user types.
    socket
        .send(Message::Binary(b"typed\n".to_vec().into()))
        .await
        .unwrap();
    let folder = scratch().join("work").display().to_string();
    let seen = read_until(&mut socket, &format!("stub[] in {folder} got[typed]")).await;
    assert!(seen.contains("got[typed]"), "{seen:?}");
    let exit = loop {
        match next_message(&mut socket).await {
            Message::Text(text) => break serde_json::from_str::<serde_json::Value>(&text).unwrap(),
            Message::Binary(_) => continue,
            other => panic!("expected the exit, got {other:?}"),
        }
    };
    assert_eq!(exit["exit"]["code"], 7);
}

// Verifies: API-chat-holds-one-restartable-claude
#[tokio::test(flavor = "multi_thread")]
async fn claude_in_the_terminal_takes_remote_control_a_conversation_and_a_model() {
    let served = Served::start(Fake::with(TWO)).await;
    let mut socket = served
        .socket(
            "/api/v1/workspaces/alpha/terminal?claude=true&remoteControl=true\
             &resume=0b6c-41&model=sonnet&effort=high&permissionMode=plan",
        )
        .await
        .unwrap();
    socket
        .send(Message::Binary(b"typed\n".to_vec().into()))
        .await
        .unwrap();
    let seen = read_until(&mut socket, "got[typed]").await;
    assert!(
        seen.contains(
            "stub[--remote-control --fork-session --resume 0b6c-41 --model sonnet --effort high \
             --permission-mode plan]"
        ),
        "{seen:?}"
    );
    // Only a client that says nobody else writes the conversation goes on with it itself.
    let mut socket = served
        .socket(
            "/api/v1/workspaces/alpha/terminal?claude=true&remoteControl=true&resume=0b6c-41\
             &fork=false",
        )
        .await
        .unwrap();
    socket
        .send(Message::Binary(b"typed\n".to_vec().into()))
        .await
        .unwrap();
    let seen = read_until(&mut socket, "got[typed]").await;
    assert!(
        seen.contains("stub[--remote-control --resume 0b6c-41]"),
        "{seen:?}"
    );
    // A value that would read as a flag is refused before the upgrade.
    for path in [
        "/api/v1/workspaces/alpha/terminal?claude=true&resume=--dangerously-skip-permissions",
        "/api/v1/workspaces/alpha/terminal?claude=true&model=",
        "/api/v1/workspaces/alpha/terminal?claude=true&effort=-x",
        "/api/v1/workspaces/alpha/terminal?claude=true&permissionMode=",
    ] {
        match served.socket(path).await {
            Err(WsError::Http(response)) => assert_eq!(response.status(), 400, "{path}"),
            other => panic!("{path}: expected 400, got {:?}", other.map(|_| ())),
        }
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn claude_not_installed_ends_with_127_and_a_bad_request_is_json() {
    let served = Served::start_with(Fake::with(TWO), "brood-no-such-claude").await;
    let (status, body) = served
        .post("/api/v1/workspaces/alpha/claude", r#"{ "prompt": "x" }"#)
        .await;
    assert_eq!(status, 200);
    let answer: serde_json::Value = serde_json::from_slice(&body).unwrap();
    assert_eq!(answer["exit"]["code"], 127, "{answer}");
    for body in ["not json", r#"{ "args": [] }"#] {
        let (status, answer) = served.post("/api/v1/workspaces/alpha/claude", body).await;
        assert_eq!(status, 400, "{body}");
        let answer: serde_json::Value = serde_json::from_slice(&answer).unwrap();
        assert!(
            answer["error"]
                .as_str()
                .unwrap()
                .contains("not a prompt request"),
            "{answer}"
        );
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn the_files_of_a_workspace_list_and_open_read_only() {
    let work = scratch().join("work");
    std::fs::create_dir_all(work.join("docs")).unwrap();
    std::fs::write(work.join("README.md"), "# hello\n").unwrap();
    std::fs::write(work.join("big.bin"), vec![0u8; brood_api::MAX_FILE + 1]).unwrap();
    let served = Served::start(Fake::with(TWO)).await;
    let bearer = served.bearer();
    let auth = [("Authorization", bearer.as_str())];

    let (status, _, body) = served.get("/api/v1/workspaces/alpha/files", &auth).await;
    assert_eq!(status, 200);
    let listing: serde_json::Value = serde_json::from_slice(&body).unwrap();
    assert_eq!(listing["path"], work.display().to_string());
    let entry = |name: &str| {
        listing["entries"]
            .as_array()
            .unwrap()
            .iter()
            .find(|e| e["name"] == name)
            .cloned()
            .unwrap_or_else(|| panic!("{name} missing from {listing}"))
    };
    assert_eq!(entry("docs")["kind"], "directory");
    assert_eq!(entry("README.md")["kind"], "file");
    assert_eq!(entry("README.md")["size"], 8);

    let readme = format!(
        "/api/v1/workspaces/alpha/file?path={}/README.md",
        work.display()
    );
    let (status, _, body) = served.get(&readme, &auth).await;
    assert_eq!(status, 200);
    assert_eq!(body, b"# hello\n");
    let big = format!(
        "/api/v1/workspaces/alpha/file?path={}/big.bin",
        work.display()
    );
    let (status, _, _) = served.get(&big, &auth).await;
    assert_eq!(status, 413);
    // A link to the large file, and a device without end, are cut off at the limit too.
    let _ = std::fs::remove_file(work.join("to-big"));
    std::os::unix::fs::symlink(work.join("big.bin"), work.join("to-big")).unwrap();
    for path in [
        format!("{}/to-big", work.display()),
        "/dev/zero".to_string(),
    ] {
        let (status, head, _) = served
            .get(&format!("/api/v1/workspaces/alpha/file?path={path}"), &auth)
            .await;
        assert_eq!(status, 413, "{path}: {head}");
    }
    for (path, wanted) in [
        ("/api/v1/workspaces/alpha/file", 400),
        ("/api/v1/workspaces/alpha/file?path=etc/hostname", 400),
        ("/api/v1/workspaces/alpha/file?path=/no/such/file", 404),
        ("/api/v1/workspaces/alpha/files?path=/no/such", 404),
    ] {
        let (status, head, _) = served.get(path, &auth).await;
        assert_eq!(status, wanted, "{path}: {head}");
    }
}

// Verifies: API-uploads-written-into-workspace
#[tokio::test(flavor = "multi_thread")]
async fn an_upload_lands_under_the_uploads_folder_by_a_name_of_its_own() {
    let served = Served::start(Fake::with(TWO)).await;
    let uploads = scratch().join("work").join(brood_api::UPLOADS);
    let (status, body) = served
        .post(
            "/api/v1/workspaces/alpha/uploads?name=..%2F..%2F.bashrc%20copy.png",
            "picture",
        )
        .await;
    assert_eq!(status, 201, "{}", String::from_utf8_lossy(&body));
    let answer: serde_json::Value = serde_json::from_slice(&body).unwrap();
    let path = std::path::PathBuf::from(answer["path"].as_str().unwrap());
    assert_eq!(path.parent().unwrap(), uploads, "{answer}");
    let name = path.file_name().unwrap().to_str().unwrap();
    assert!(name.ends_with("-bashrc_copy.png"), "{name}");
    assert_eq!(std::fs::read(&path).unwrap(), b"picture");
    assert_eq!(answer["size"], 7);
    // The folder keeps itself out of git.
    assert_eq!(std::fs::read(uploads.join(".gitignore")).unwrap(), b"*\n");

    let (status, body) = served.post("/api/v1/workspaces/alpha/uploads", "").await;
    assert_eq!(status, 201);
    let answer: serde_json::Value = serde_json::from_slice(&body).unwrap();
    assert!(
        answer["path"].as_str().unwrap().ends_with("-upload"),
        "{answer}"
    );

    let large = "x".repeat(brood_api::MAX_UPLOAD + 1);
    let (status, body) = served
        .post("/api/v1/workspaces/alpha/uploads?name=big", &large)
        .await;
    assert_eq!(status, 413);
    let answer: serde_json::Value = serde_json::from_slice(&body).unwrap();
    assert!(answer["error"].is_string(), "{answer}");
    let (status, _) = served
        .post("/api/v1/workspaces/beta/uploads?name=x", "x")
        .await;
    assert_eq!(status, 409);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_body_past_the_limit_is_refused_in_json() {
    let served = Served::start(Fake::with(TWO)).await;
    // One byte past axum's limit of 2 MiB. The server reads it all before it refuses; of a larger
    // one it closes the connection while the rest is still sent.
    let large = "x".repeat(2 * 1024 * 1024 + 1);
    for (method, path) in [
        ("POST", "/api/v1/workspaces/alpha/claude"),
        ("POST", "/api/v1/workspaces/alpha/run"),
        ("POST", "/api/v1/workspaces/alpha/sessions/1/kill"),
        ("PATCH", "/api/v1/settings"),
    ] {
        let (status, body) = served.send_json(method, path, &large).await;
        assert_eq!(status, 413, "{path}");
        let answer: serde_json::Value = serde_json::from_slice(&body).unwrap();
        assert!(answer["error"].is_string(), "{path}: {answer}");
    }
}

type Socket =
    tokio_tungstenite::WebSocketStream<tokio_tungstenite::MaybeTlsStream<tokio::net::TcpStream>>;

async fn next_message(socket: &mut Socket) -> Message {
    tokio::time::timeout(Duration::from_secs(10), socket.next())
        .await
        .expect("a message within 10 s")
        .expect("the socket is open")
        .expect("a message")
}

/// Whether a text message is the Session id a terminal names first.
fn names_the_session(text: &str) -> bool {
    serde_json::from_str::<serde_json::Value>(text)
        .ok()
        .and_then(|v| {
            v.as_object()
                .map(|o| o.len() == 1 && o.contains_key("session"))
        })
        .unwrap_or(false)
}

/// The next text message, past the Session id a terminal names first.
async fn next_text(socket: &mut Socket) -> serde_json::Value {
    loop {
        match next_message(socket).await {
            Message::Text(text) if names_the_session(&text) => continue,
            Message::Text(text) => return serde_json::from_str(&text).unwrap(),
            other => panic!("expected text, got {other:?}"),
        }
    }
}

/// Reads the terminal's bytes until they contain `needle`, and returns them.
async fn read_until(socket: &mut Socket, needle: &str) -> String {
    let mut seen = String::new();
    while !seen.contains(needle) {
        match next_message(socket).await {
            Message::Binary(data) => seen.push_str(&String::from_utf8_lossy(&data)),
            Message::Text(text) if names_the_session(&text) => {}
            Message::Text(text) => panic!("{text} before {needle:?}; seen {seen:?}"),
            other => panic!("{other:?} before {needle:?}; seen {seen:?}"),
        }
    }
    seen
}

#[tokio::test(flavor = "multi_thread")]
async fn the_holder_holds_a_running_workspaces_forwards_serve_shows_them_and_frees_them_on_stop() {
    //! Verifies: API-app-ports-one-tab-each
    let fake = Fake::with(&[("alpha", "/src/alpha", "running")]);
    let port = free_port();
    *fake.ports.lock().unwrap() = vec![port];
    let served = Served::start(fake.clone()).await;
    let forwards = || async {
        let (_, _, body) = served
            .get("/api/v1/workspaces", &[("Authorization", &served.bearer())])
            .await;
        let list: serde_json::Value = serde_json::from_slice(&body).unwrap();
        list[0]["forwards"].clone()
    };
    let open = serde_json::json!([served_at(port)]);
    wait::until("the forward never opened", async || {
        forwards().await == open
    })
    .await;
    assert!(
        std::net::TcpListener::bind(("127.0.0.1", port)).is_err(),
        "the host port is not held"
    );

    // The Workspace stops: its forward closes, and the host port is free again.
    fake.set_state("alpha", "exited");
    let free = || std::net::TcpListener::bind(("127.0.0.1", port)).is_ok();
    wait::until("the host port stayed held", async || free()).await;
    // `serve` lists a copy it takes once per poll, so the list follows the port.
    let none = serde_json::json!([]);
    wait::until("the closed forward stayed listed", async || {
        forwards().await == none
    })
    .await;
}

/// The Session of `alpha` that the API lists once `holds` is true of it.
async fn listed_once(
    served: &Served,
    holds: impl Fn(&serde_json::Value) -> bool,
) -> serde_json::Value {
    let mut listed = serde_json::Value::Null;
    let row = wait::within(wait::HANG, async || {
        let auth = [("Authorization", served.bearer())];
        let auth: Vec<(&str, &str)> = auth.iter().map(|(k, v)| (*k, v.as_str())).collect();
        let (status, _, body) = served.get("/api/v1/workspaces/alpha/sessions", &auth).await;
        assert_eq!(status, 200, "{}", String::from_utf8_lossy(&body));
        listed = serde_json::from_slice(&body).unwrap();
        listed.as_array()?.iter().find(|s| holds(s)).cloned()
    })
    .await;
    row.unwrap_or_else(|| panic!("no Session as asked in {listed}"))
}

/// The `forwards` of the first Workspace that `served` lists.
async fn forwards_of(served: &Served) -> serde_json::Value {
    let (_, _, body) = served
        .get("/api/v1/workspaces", &[("Authorization", &served.bearer())])
        .await;
    let list: serde_json::Value = serde_json::from_slice(&body).unwrap();
    list[0]["forwards"].clone()
}

/// A named port as the list shows it, served at the same port.
fn served_at(port: u16) -> serde_json::Value {
    serde_json::json!({
        "port": port, "host_port": port, "label": null, "protocol": null, "found": false,
        "error": null
    })
}

/// The attributes that forward `port` where it is found, and ignore every other port the test
/// process listens on.
fn only_found(port: u16) -> brood_core::PortsAttributes {
    brood_core::PortsAttributes {
        entries: vec![((port, port), brood_core::PortAttributes::default())],
        other: Some(brood_core::PortAttributes {
            on_auto_forward: brood_core::OnAutoForward::Ignore,
            ..Default::default()
        }),
    }
}

/// Waits until `check` holds for the forwards.
async fn until(served: &Served, check: impl Fn(&serde_json::Value) -> bool, what: &str) {
    let mut forwards = serde_json::Value::Null;
    let seen = wait::within(wait::HANG, async || {
        forwards = forwards_of(served).await;
        check(&forwards).then_some(())
    })
    .await;
    assert!(seen.is_some(), "{what}: {forwards}");
}

#[tokio::test(flavor = "multi_thread")]
async fn serve_shows_a_failed_tunnel_per_port_and_tries_it_again() {
    //! Verifies: API-app-ports-one-tab-each
    let fake = Fake::with(&[("alpha", "/src/alpha", "running")]);
    let port = free_port();
    *fake.ports.lock().unwrap() = vec![port];
    fake.tunnel_failures
        .store(1, std::sync::atomic::Ordering::SeqCst);
    let served = Served::start(fake.clone()).await;
    until(
        &served,
        |f| f[0]["port"] == port && f[0]["error"].as_str().unwrap_or("").contains("exec failed"),
        "the failed tunnel was never shown",
    )
    .await;
    until(
        &served,
        |f| *f == serde_json::json!([served_at(port)]),
        "the tunnel was never tried again",
    )
    .await;
}

#[tokio::test(flavor = "multi_thread")]
async fn serve_serves_a_taken_port_at_the_next_free_one_and_names_both() {
    //! Verifies: API-app-ports-one-tab-each G-24
    let fake = Fake::with(&[("alpha", "/src/alpha", "running")]);
    let taken = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let busy = taken.local_addr().unwrap().port();
    let open = free_port();
    *fake.ports.lock().unwrap() = vec![busy, open];
    let served = Served::start(fake.clone()).await;
    until(
        &served,
        |f| {
            let of = |port: u16| {
                f.as_array()
                    .and_then(|list| list.iter().find(|v| v["port"] == port))
                    .cloned()
                    .unwrap_or_default()
            };
            of(busy)["host_port"]
                .as_u64()
                .is_some_and(|h| h > u64::from(busy))
                && of(busy)["error"].is_null()
                && of(open) == served_at(open)
        },
        "the forwards never showed the moved and the open port",
    )
    .await;
    assert!(
        std::net::TcpListener::bind(("127.0.0.1", open)).is_err(),
        "the free port is not held"
    );
    drop(taken);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_closed_terminal_is_listed_and_a_socket_attaches_to_it_with_its_output() {
    //! Verifies: API-sessions-resume-where-stopped G-36 G-19
    let fake = Fake::with(TWO);
    let served = Served::start(fake.clone()).await;
    let mut socket = served
        .socket("/api/v1/workspaces/alpha/terminal")
        .await
        .unwrap();
    let id = match next_message(&mut socket).await {
        Message::Text(text) => serde_json::from_str::<serde_json::Value>(&text).unwrap()["session"]
            .as_u64()
            .unwrap_or_else(|| panic!("no Session id first: {text}")),
        other => panic!("expected the Session id first, got {other:?}"),
    };
    socket
        .send(Message::Binary(
            b"echo mark''ed; echo \"pid=[$$]\"\n".to_vec().into(),
        ))
        .await
        .unwrap();
    let seen = read_until(&mut socket, "]\r\n").await;
    let pid: i32 = seen
        .split("pid=[")
        .filter_map(|rest| rest.split(']').next()?.parse().ok())
        .next()
        .unwrap_or_else(|| panic!("no pid in {seen:?}"));
    socket.close(None).await.unwrap();
    // Listed once the close detached it.
    let row = listed_once(&served, |s| s["id"] == id && s["attached"] == false).await;
    assert_eq!(row["kind"], "terminal");
    assert!(row["exit"].is_null(), "{row}");

    // So does a page of the next `brood serve`, since the Brood Server kept the Session.
    let next = Served::start(fake).await;
    let mut again = next
        .socket(&format!("/api/v1/workspaces/alpha/terminal?session={id}"))
        .await
        .unwrap();
    read_until(&mut again, "marked").await;
    again.close(None).await.unwrap();
    let _ = std::process::Command::new("kill")
        .args(["-KILL", &pid.to_string()])
        .status();
}

#[tokio::test(flavor = "multi_thread")]
async fn claude_with_a_prompt_is_a_process_session_that_is_gone_once_its_exit_arrived() {
    //! Verifies: API-sessions-resume-where-stopped G-19
    let served = Served::start(Fake::with(TWO)).await;
    // A Session that the request outlives: its kept output stays until a client took its exit.
    let (status, body) = served
        .post("/api/v1/workspaces/alpha/claude", r#"{ "prompt": "hi" }"#)
        .await;
    assert_eq!(status, 200, "{}", String::from_utf8_lossy(&body));
    let answer: serde_json::Value = serde_json::from_slice(&body).unwrap();
    let id = answer["session"].as_u64().expect("a Session id");
    // The answer's client confirmed the exit, so the Session is gone.
    let (_, _, body) = served
        .get(
            "/api/v1/workspaces/alpha/sessions",
            &[("Authorization", &served.bearer())],
        )
        .await;
    let listed: serde_json::Value = serde_json::from_slice(&body).unwrap();
    assert!(
        !listed.as_array().unwrap().iter().any(|s| s["id"] == id),
        "{listed}"
    );
    // An unknown Session is named.
    let mut socket = served
        .socket(&format!("/api/v1/workspaces/alpha/process?session={id}"))
        .await
        .unwrap();
    let message = next_text(&mut socket).await;
    assert!(
        message["error"]
            .as_str()
            .unwrap_or_default()
            .contains(&id.to_string()),
        "{message}"
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn a_stop_refuses_while_sessions_run_or_cannot_be_listed_and_keeps_the_container() {
    //! Verifies: API-workspace-stop-keeps-container G-14 ARC-start-removal-steps-shared
    let fake = Fake::with(TWO);
    let served = Served::start(fake.clone()).await;
    let state = |name: &str| {
        let containers = fake.containers.lock().unwrap();
        let id = format!("id-{name}");
        containers
            .iter()
            .find(|c| c.id == id)
            .map(|c| c.state.clone())
    };
    let stop = async |name: &str, query: &str| {
        let path = format!("/api/v1/workspaces/{name}/stop{query}");
        let (status, body) = served.send("POST", &path).await;
        let answer: serde_json::Value = serde_json::from_slice(&body).unwrap();
        (status, answer)
    };
    // A shell runs in alpha once its terminal opened.
    let mut socket = served
        .socket("/api/v1/workspaces/alpha/terminal")
        .await
        .unwrap();
    socket
        .send(Message::Binary(b"echo ready-$((40+2))\n".to_vec().into()))
        .await
        .unwrap();
    read_until(&mut socket, "ready-42").await;

    let (status, answer) = stop("alpha", "").await;
    assert_eq!(status, 409, "{answer}");
    assert_eq!(answer["sessions"][0]["kind"], "terminal", "{answer}");
    assert_eq!(state("alpha").unwrap(), "running");

    // Nobody can ask a paused one for its Sessions, so it is neither stopped nor removed unasked.
    fake.set_state("alpha", "paused");
    let (status, answer) = stop("alpha", "").await;
    assert_eq!(status, 409, "{answer}");
    assert_eq!(answer["sessions"], serde_json::json!([]), "{answer}");
    assert!(answer["error"].as_str().unwrap().contains("paused"));
    let (status, _) = served.delete("/api/v1/workspaces/alpha").await;
    assert_eq!(status, 409);
    assert_eq!(state("alpha").unwrap(), "paused");
    // A stop, a rebuild, and a removal answer with the guard's reason and their own option
    // (ARC-start-removal-steps-shared §4).
    for (method, path, does) in [
        ("POST", "/api/v1/workspaces/alpha/stop", "stops"),
        ("POST", "/api/v1/workspaces/alpha/rebuild", "rebuilds"),
        ("DELETE", "/api/v1/workspaces/alpha", "removes"),
    ] {
        let (status, body) = served.send(method, path).await;
        let answer: serde_json::Value = serde_json::from_slice(&body).unwrap();
        assert_eq!(status, 409, "{path}: {answer}");
        let reason = format!(
            "cannot list the Sessions of 'alpha': it is paused; force=true {does} it anyway"
        );
        assert_eq!(answer["error"], reason, "{path}");
    }
    assert_eq!(state("alpha").unwrap(), "paused");
    fake.set_state("alpha", "running");

    // Nor one whose Brood Server cannot be reached. Every tunnel fails meanwhile, since the server
    // opens one for the forwards at a time of its own, which would take a single failure.
    let failures = &fake.tunnel_failures;
    failures.store(u32::MAX, std::sync::atomic::Ordering::SeqCst);
    let (status, answer) = stop("alpha", "").await;
    assert_eq!(status, 409, "{answer}");
    assert_eq!(answer["sessions"], serde_json::json!([]), "{answer}");
    let why = answer["error"].as_str().unwrap();
    assert!(why.contains("the exec failed"), "{why}");
    let (removal, _) = served.delete("/api/v1/workspaces/alpha").await;
    failures.store(0, std::sync::atomic::Ordering::SeqCst);
    assert_eq!(removal, 409);
    assert_eq!(state("alpha").unwrap(), "running");

    // Nor one whose Brood Server takes the connection and stays silent.
    fake.hangs.store(true, std::sync::atomic::Ordering::SeqCst);
    let removed = served.delete("/api/v1/workspaces/alpha");
    let ((status, answer), (removal, _)) = tokio::join!(stop("alpha", ""), removed);
    assert_eq!(status, 409, "{answer}");
    assert_eq!(answer["sessions"], serde_json::json!([]), "{answer}");
    let why = answer["error"].as_str().unwrap();
    let within = format!(
        "did not answer within {} ",
        brood_client::LIST_WAIT.as_secs()
    );
    assert!(why.contains(&within), "{why}");
    assert_eq!(removal, 409);
    assert_eq!(state("alpha").unwrap(), "running");
    fake.hangs.store(false, std::sync::atomic::Ordering::SeqCst);

    let (status, answer) = stop("alpha", "?force=true").await;
    assert_eq!(status, 200, "{answer}");
    assert_eq!(answer["stopped"], "alpha");
    assert_eq!(answer["ran"], true);
    assert_eq!(state("alpha").unwrap(), "exited");
    // One that does not run stays as it is, and says so; an unknown one is named.
    let (status, answer) = stop("beta", "").await;
    assert_eq!(status, 200, "{answer}");
    assert_eq!(answer["ran"], false);
    assert_eq!(stop("gamma", "").await.0, 404);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_rebuild_refuses_while_sessions_run_and_streams_its_steps() {
    //! Verifies: API-workspace-rebuilt-from-its-definition G-15
    let source = scratch().join("rebuilt").join("alpha");
    let file = source.join(".devcontainer/devcontainer.json");
    std::fs::create_dir_all(file.parent().unwrap()).unwrap();
    std::fs::write(&file, r#"{ "image": "debian", "postAttachCommand": "x" }"#).unwrap();
    let fake = Fake::with(&[("alpha", source.to_str().unwrap(), "running")]);
    let served = Served::start(fake.clone()).await;
    let ids = || {
        let containers = fake.containers.lock().unwrap();
        let ids = containers.iter().map(|c| c.id.clone());
        ids.collect::<Vec<_>>()
    };
    let mut socket = served
        .socket("/api/v1/workspaces/alpha/terminal")
        .await
        .unwrap();
    socket
        .send(Message::Binary(b"echo ready-$((40+2))\n".to_vec().into()))
        .await
        .unwrap();
    read_until(&mut socket, "ready-42").await;
    let path = "/api/v1/workspaces/alpha/rebuild";
    let (status, body) = served.send("POST", path).await;
    let answer: serde_json::Value = serde_json::from_slice(&body).unwrap();
    assert_eq!(status, 409, "{answer}");
    assert_eq!(answer["sessions"][0]["kind"], "terminal", "{answer}");
    assert_eq!(ids(), ["id-alpha"]);

    // A refused Definition leaves the container.
    let forced = format!("{path}?force=true");
    let body = r#"{ "claude": false, "noCache": true }"#;
    let (status, answer) = served.post(&forced, body).await;
    let answer = String::from_utf8(answer).unwrap();
    assert_eq!(status, 200, "{answer}");
    assert!(answer.contains("postAttachCommand"), "{answer}");
    assert_eq!(ids(), ["id-alpha"]);

    std::fs::write(&file, r#"{ "image": "debian" }"#).unwrap();
    let (_, answer) = served.post(&forced, body).await;
    let answer = String::from_utf8(answer).unwrap();
    for message in [
        r#""phase":"pulling""#,
        r#""phase":"creating""#,
        r#""outcome":"created""#,
    ] {
        assert!(answer.contains(message), "{answer}");
    }
    assert_eq!(ids(), ["new0"]);
    let changes = fake.changes.lock().unwrap().clone();
    assert!(changes.contains(&"pull anew debian".into()), "{changes:?}");

    let (status, _) = served.send("POST", "/api/v1/workspaces/gone/rebuild").await;
    assert_eq!(status, 404);
    let (status, _) = served.post(path, "[]").await;
    assert_eq!(status, 400);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_removal_refuses_while_sessions_run_and_goes_on_with_force() {
    //! Verifies: G-16
    let fake = Fake::with(TWO);
    let served = Served::start(fake.clone()).await;
    // A shell runs in alpha once its terminal opened.
    let mut socket = served
        .socket("/api/v1/workspaces/alpha/terminal")
        .await
        .unwrap();
    socket
        .send(Message::Binary(b"echo \"pid=[$$]\"\n".to_vec().into()))
        .await
        .unwrap();
    let seen = read_until(&mut socket, "]\r\n").await;
    let pid: i32 = seen
        .split("pid=[")
        .filter_map(|rest| rest.split(']').next()?.parse().ok())
        .next()
        .unwrap_or_else(|| panic!("no pid in {seen:?}"));
    socket.close(None).await.unwrap();

    let (status, body) = served.delete("/api/v1/workspaces/alpha").await;
    assert_eq!(status, 409, "{}", String::from_utf8_lossy(&body));
    let answer: serde_json::Value = serde_json::from_slice(&body).unwrap();
    assert_eq!(answer["sessions"][0]["kind"], "terminal", "{answer}");
    assert!(
        fake.containers
            .lock()
            .unwrap()
            .iter()
            .any(|c| c.id == "id-alpha")
    );

    let (status, body) = served.delete("/api/v1/workspaces/alpha?force=true").await;
    assert_eq!(status, 200, "{}", String::from_utf8_lossy(&body));
    let answer: serde_json::Value = serde_json::from_slice(&body).unwrap();
    assert_eq!(answer["removed"], "alpha");
    assert_eq!(answer["source"], "/src/alpha");
    assert!(
        !fake
            .containers
            .lock()
            .unwrap()
            .iter()
            .any(|c| c.id == "id-alpha")
    );

    // A Workspace that is not running has no Session to ask about; an unknown one is named.
    let (status, _) = served.delete("/api/v1/workspaces/beta").await;
    assert_eq!(status, 200);
    let (status, body) = served.delete("/api/v1/workspaces/gamma").await;
    assert_eq!(status, 404);
    assert!(String::from_utf8_lossy(&body).contains("gamma"));
    let _ = std::process::Command::new("kill")
        .args(["-KILL", &pid.to_string()])
        .status();
}

#[tokio::test(flavor = "multi_thread")]
async fn a_process_sessions_socket_brings_its_kept_output_takes_input_and_ends_with_its_exit() {
    //! Verifies: API-sessions-resume-where-stopped G-36 G-19
    let fake = Fake::with(TWO);
    let served = Served::start(fake.clone()).await;
    // A tunnel makes the one server of the fake; a client of its own starts Sessions in it.
    let (status, _, _) = served
        .get(
            "/api/v1/workspaces/alpha/sessions",
            &[("Authorization", &served.bearer())],
        )
        .await;
    assert_eq!(status, 200);
    let server = Arc::clone(fake.server.get().expect("the fake's server"));
    let (client_end, server_end) = tokio::io::duplex(64 * 1024);
    tokio::spawn(brood_server::serve_shared(server_end, server));
    let mut own = brood_client::Connection::connect(client_end).await.unwrap();
    let argv = |script: &str| ["sh".to_string(), "-c".to_string(), script.to_string()];
    let running = own
        .run_session(
            &argv("echo out; echo err >&2; read l; echo got=$l; exit 4"),
            &[],
            "",
            false,
        )
        .await
        .unwrap();
    let id = running.id().unwrap();
    running.detach().await;
    let ended = own
        .run_session(&argv("echo bye; exit 3"), &[], "", false)
        .await
        .unwrap();
    let gone = ended.id().unwrap();
    ended.detach().await;
    listed_once(&served, |s| s["id"] == gone && s["exit"]["code"] == 3).await;

    // A running command: its kept output, then what the page types reaches it, then its exit.
    let mut socket = served
        .socket(&format!("/api/v1/workspaces/alpha/process?session={id}"))
        .await
        .unwrap();
    let mut seen = Vec::new();
    loop {
        let message = match next_message(&mut socket).await {
            Message::Text(text) => serde_json::from_str::<serde_json::Value>(&text).unwrap(),
            other => panic!("expected text, got {other:?}"),
        };
        if message["stderr"] == "err\n" {
            socket
                .send(Message::Binary(b"typed\n".to_vec().into()))
                .await
                .unwrap();
        }
        let last = message.get("exit").is_some();
        seen.push(message);
        if last {
            break;
        }
    }
    let text = serde_json::Value::Array(seen.clone()).to_string();
    assert_eq!(seen[0]["session"], id, "{text}");
    assert!(text.contains(r#"{"stdout":"out\n"}"#), "{text}");
    assert!(text.contains(r#"{"stdout":"got=typed\n"}"#), "{text}");
    assert_eq!(seen.last().unwrap()["exit"]["code"], 4, "{text}");

    // An exited command, as the column of Sessions opens it: its output, its exit, then gone.
    let mut socket = served
        .socket(&format!("/api/v1/workspaces/alpha/process?session={gone}"))
        .await
        .unwrap();
    // `next_text` passes the first message, the Session's id, as for a terminal.
    assert_eq!(next_text(&mut socket).await["stdout"], "bye\n");
    assert_eq!(next_text(&mut socket).await["exit"]["code"], 3);
    let mut listed = Vec::new();
    let let_go = wait::within(wait::HANG, async || {
        listed = own.sessions().await.unwrap();
        (!listed.iter().any(|s| s.id == gone || s.id == id)).then_some(())
    })
    .await;
    assert!(let_go.is_some(), "{listed:?}");
}

#[tokio::test(flavor = "multi_thread")]
async fn a_session_ends_through_the_api_by_its_id() {
    //! Verifies: G-22
    let fake = Fake::with(TWO);
    let served = Served::start(fake.clone()).await;
    let (status, _, _) = served
        .get(
            "/api/v1/workspaces/alpha/sessions",
            &[("Authorization", &served.bearer())],
        )
        .await;
    assert_eq!(status, 200);
    let server = Arc::clone(fake.server.get().expect("the fake's server"));
    let (client_end, server_end) = tokio::io::duplex(64 * 1024);
    tokio::spawn(brood_server::serve_shared(server_end, server));
    let mut own = brood_client::Connection::connect(client_end).await.unwrap();
    let argv = [
        "sh".to_string(),
        "-c".to_string(),
        "trap 'exit 7' TERM; while :; do sleep 0.1; done".to_string(),
    ];
    let running = own.run_session(&argv, &[], "", false).await.unwrap();
    let id = running.id().unwrap();
    running.detach().await;
    listed_once(&served, |s| s["id"] == id && s["attached"] == false).await;

    let (status, body) = served
        .post(&format!("/api/v1/workspaces/alpha/sessions/{id}/kill"), "")
        .await;
    assert_eq!(status, 200, "{}", String::from_utf8_lossy(&body));
    listed_once(&served, |s| s["id"] == id && !s["exit"].is_null()).await;
    let (status, body) = served
        .post(
            &format!("/api/v1/workspaces/alpha/sessions/{id}/kill"),
            r#"{ "signal": "NOPE" }"#,
        )
        .await;
    assert_eq!(status, 400);
    assert!(String::from_utf8_lossy(&body).contains("NOPE"));
}

#[tokio::test(flavor = "multi_thread")]
async fn serve_holds_no_forward_of_its_own_where_no_daemon_answers() {
    //! Verifies: API-app-ports-one-tab-each G-25
    let fake = Fake::with(&[("alpha", "/src/alpha", "running")]);
    let port = free_port();
    *fake.ports.lock().unwrap() = vec![port];
    let served = Served::start_without_daemon(fake.clone()).await;
    // Several rounds of finding Workspaces pass: no forward is shown, and the port stays free.
    // Outlasts: a look for running Workspaces, which a holder makes every 3 seconds.
    tokio::time::sleep(Duration::from_secs(4)).await;
    assert_eq!(forwards_of(&served).await, serde_json::json!([]));
    assert!(
        std::net::TcpListener::bind(("127.0.0.1", port)).is_ok(),
        "serve held the port itself"
    );
}

/// The bodies a collector received, each with its path.
type Received = Arc<std::sync::Mutex<Vec<(String, Vec<u8>)>>>;

/// A collector of the test's own: it keeps the body of each export it receives, by its path.
async fn collector() -> (String, Received) {
    let received: Received = Arc::default();
    let kept = received.clone();
    let app = axum::Router::new().fallback(move |uri: axum::http::Uri, body: axum::body::Bytes| {
        let kept = kept.clone();
        async move {
            kept.lock()
                .unwrap()
                .push((uri.path().to_string(), body.to_vec()));
            (
                [(axum::http::header::CONTENT_TYPE, "application/x-protobuf")],
                Vec::<u8>::new(),
            )
        }
    });
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let url = format!("http://{}", listener.local_addr().unwrap());
    tokio::spawn(async move { axum::serve(listener, app).await });
    (url, received)
}

/// Whether some body received at `path` holds `needle`; OTLP's protobuf keeps strings as they are.
fn holds(received: &std::sync::Mutex<Vec<(String, Vec<u8>)>>, path: &str, needle: &str) -> bool {
    received
        .lock()
        .unwrap()
        .iter()
        .any(|(p, body)| p == path && body.windows(needle.len()).any(|w| w == needle.as_bytes()))
}

#[tokio::test(flavor = "multi_thread")]
async fn serve_sends_its_spans_the_metrics_and_the_logs_of_its_workspaces_to_the_collector() {
    //! Verifies: OPS-one-collector-shown-per-signal API-chat-holds-one-restartable-claude G-41
    let (url, received) = collector().await;
    let fake = Fake::with(TWO);
    let served = Served::start_exporting(fake.clone(), &stub().display().to_string(), &url).await;
    let telemetry = served.telemetry.clone();
    let auth = [("Authorization", served.bearer())];
    let auth: Vec<(&str, &str)> = auth.iter().map(|(k, v)| (*k, v.as_str())).collect();
    let (status, _, _) = served.get("/api/v1/workspaces", &auth).await;
    assert_eq!(status, 200);
    // A process Session another client starts, as `brood exec` does, is watched and sent.
    let (status, _, _) = served.get("/api/v1/workspaces/alpha/sessions", &auth).await;
    assert_eq!(status, 200);
    let server = Arc::clone(fake.server.get().expect("the fake's server"));
    let (client_end, server_end) = tokio::io::duplex(64 * 1024);
    tokio::spawn(brood_server::serve_shared(server_end, server));
    let mut own = brood_client::Connection::connect(client_end).await.unwrap();
    // It runs until the look for Sessions watches it, which reads its kept output from the start.
    let watched = scratch().join("watched-by-serve");
    let _ = std::fs::remove_file(&watched);
    let script = format!(
        "echo watched-by-serve; until [ -e '{}' ]; do sleep 0.05; done",
        watched.display()
    );
    let argv = ["sh".to_string(), "-c".to_string(), script];
    let running = own.run_session(&argv, &[], "", false).await.unwrap();
    let watched_id = running.id().expect("the Session's id");
    running.detach().await;
    // A process Session's output through the API: the stub of Claude Code names its arguments.
    let (status, _) = served
        .post(
            "/api/v1/workspaces/alpha/claude",
            r#"{"prompt":"sent-to-the-collector"}"#,
        )
        .await;
    assert_eq!(status, 200);
    // A detached one ends long before the next look for Sessions, so only its own watcher sends it.
    let (status, body) = served
        .post(
            "/api/v1/workspaces/alpha/claude",
            r#"{"prompt":"sent-detached","detach":true}"#,
        )
        .await;
    assert_eq!(status, 200);
    let answer: serde_json::Value = serde_json::from_slice(&body).unwrap();
    let detached = format!("Session {} ended with 7", answer["session"]);
    let wanted = [
        ("/v1/traces", "GET /api/v1/workspaces"),
        ("/v1/traces", "http.route"),
        ("/v1/metrics", "container.memory.usage"),
        ("/v1/metrics", "process.memory.usage"),
        ("/v1/logs", "hello from the container"),
        ("/v1/logs", "sent-to-the-collector"),
        ("/v1/logs", "sent-detached"),
        ("/v1/logs", detached.as_str()),
        ("/v1/logs", "watched-by-serve"),
    ];
    listed_once(&served, |s| s["id"] == watched_id && s["watchers"] != 0).await;
    std::fs::write(&watched, "").unwrap();
    let mut missing = Vec::new();
    let all = wait::within(wait::HANG, async || {
        let flushed = telemetry.clone();
        tokio::task::spawn_blocking(move || flushed.flush())
            .await
            .unwrap();
        missing = wanted
            .iter()
            .filter(|(path, needle)| !holds(&received, path, needle))
            .collect();
        missing.is_empty().then_some(())
    })
    .await;
    assert!(all.is_some(), "the collector did not receive {missing:?}");
    // The watcher that sent the detached one left its output and its exit to the client.
    let path = format!(
        "/api/v1/workspaces/alpha/process?session={}",
        answer["session"]
    );
    let mut socket = served.socket(&path).await.unwrap();
    let printed = next_text(&mut socket).await;
    assert!(printed.to_string().contains("sent-detached"), "{printed}");
    assert_eq!(next_text(&mut socket).await["exit"]["code"], 7);
    // The token of the API never reaches the collector.
    assert!(
        !["/v1/traces", "/v1/metrics", "/v1/logs"]
            .iter()
            .any(|path| holds(&received, path, &served.token)),
        "the token reached the collector"
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn a_session_watched_for_the_export_keeps_its_exit_for_its_client() {
    //! Verifies: API-sessions-resume-where-stopped OPS-one-collector-shown-per-signal G-41
    let (url, received) = collector().await;
    let fake = Fake::with(TWO);
    let served = Served::start_exporting(fake.clone(), &stub().display().to_string(), &url).await;
    let auth = [("Authorization", served.bearer())];
    let auth: Vec<(&str, &str)> = auth.iter().map(|(k, v)| (*k, v.as_str())).collect();
    let (status, _, _) = served.get("/api/v1/workspaces/alpha/sessions", &auth).await;
    assert_eq!(status, 200);
    let server = Arc::clone(fake.server.get().expect("the fake's server"));
    let (client_end, server_end) = tokio::io::duplex(64 * 1024);
    tokio::spawn(brood_server::serve_shared(server_end, server));
    let mut own = brood_client::Connection::connect(client_end).await.unwrap();
    // It ends only once the look for Sessions watches it, while its client is gone.
    let watched = scratch().join("watched-for-the-export");
    let _ = std::fs::remove_file(&watched);
    let script = format!(
        "until [ -e '{}' ]; do sleep 0.05; done; echo left-by-its-client; exit 5",
        watched.display()
    );
    let argv = ["sh".to_string(), "-c".to_string(), script];
    let running = own.run_session(&argv, &[], "", false).await.unwrap();
    let id = running.id().expect("the Session's id");
    running.detach().await;
    wait::until("no watcher of the export came", async || {
        let sessions = own.sessions().await.unwrap();
        let session = sessions.iter().find(|s| s.id == id).expect("the Session");
        session.watchers > 0
    })
    .await;
    std::fs::write(&watched, "").unwrap();
    let ended = format!("Session {id} ended with 5");
    logged(&served, &received, &[&ended]).await;
    // The client that comes back after the exit still finds the Session, its output, and its exit.
    let path = format!("/api/v1/workspaces/alpha/process?session={id}");
    let mut socket = served.socket(&path).await.unwrap();
    let printed = next_text(&mut socket).await;
    assert!(
        printed.to_string().contains("left-by-its-client"),
        "{printed}"
    );
    assert_eq!(next_text(&mut socket).await["exit"]["code"], 5);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_headless_prompt_whose_client_left_is_sent_on() {
    //! Verifies: OPS-one-collector-shown-per-signal API-chat-holds-one-restartable-claude G-41
    use std::os::unix::fs::PermissionsExt;
    let (url, received) = collector().await;
    let fake = Fake::with(TWO);
    // It writes on only once its client is gone, while the export still watches it.
    let go = scratch().join("headless-left-go");
    let _ = std::fs::remove_file(&go);
    let path = scratch().join("claude-headless-left");
    let script = format!(
        "#!/bin/sh\necho before-the-client-left\n\
         until [ -e '{}' ]; do sleep 0.05; done\necho after-the-client-left\nexit 4\n",
        go.display()
    );
    std::fs::write(&path, script).unwrap();
    std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o755)).unwrap();
    let served = Served::start_exporting(fake.clone(), &path.display().to_string(), &url).await;
    let auth = [("Authorization", served.bearer())];
    let auth: Vec<(&str, &str)> = auth.iter().map(|(k, v)| (*k, v.as_str())).collect();
    let (status, _, _) = served.get("/api/v1/workspaces/alpha/sessions", &auth).await;
    assert_eq!(status, 200);
    let server = Arc::clone(fake.server.get().expect("the fake's server"));
    let (client_end, server_end) = tokio::io::duplex(64 * 1024);
    tokio::spawn(brood_server::serve_shared(server_end, server));
    let mut own = brood_client::Connection::connect(client_end).await.unwrap();
    // A client that asks without `detach`, and goes once the endpoint read the first line.
    let json = r#"{ "prompt": "say hi" }"#;
    let mut client = tokio::net::TcpStream::connect(served.address)
        .await
        .unwrap();
    let request = format!(
        "POST /api/v1/workspaces/alpha/claude HTTP/1.1\r\nHost: {}\r\nConnection: close\r\n\
         Authorization: {}\r\nContent-Type: application/json\r\nContent-Length: {}\r\n\r\n{json}",
        served.address,
        served.bearer(),
        json.len()
    );
    client.write_all(request.as_bytes()).await.unwrap();
    logged(&served, &received, &["before-the-client-left"]).await;
    drop(client);
    let what = "no watcher of the export follows the Session its client left";
    wait::until(what, async || {
        let sessions = own.sessions().await.unwrap();
        let running = sessions
            .iter()
            .find(|s| s.kind == "process" && s.exit.is_none())
            .expect("the Session runs on without its client");
        running.watchers > 0
    })
    .await;
    std::fs::write(&go, "").unwrap();
    logged(&served, &received, &["after-the-client-left"]).await;
    // Each line reaches the collector once, whether it was written before the client left or
    // after.
    assert_eq!(times_logged(&received, "before-the-client-left"), 1);
    assert_eq!(times_logged(&received, "after-the-client-left"), 1);
}

/// The answer of `GET /api/v1/telemetry` once `holds` is true of it, within 20 seconds.
async fn telemetry_once(
    served: &Served,
    holds: impl Fn(&serde_json::Value) -> bool,
) -> serde_json::Value {
    telemetry_within(served, Duration::from_secs(20), holds).await
}

/// How long `brood serve` may take to take up a change of the settings `telemetry.*`
/// (OPS-one-collector-shown-per-signal §3, G-41).
const TAKEN_UP: Duration = Duration::from_secs(10);

/// The answer of `GET /api/v1/telemetry` once a change of the settings that `holds` tells is
/// taken up, within `TAKEN_UP` of the change. Whether anything arrives under it is the export's,
/// which the bound does not cover.
async fn telemetry_taken_up(
    served: &Served,
    holds: impl Fn(&serde_json::Value) -> bool,
) -> serde_json::Value {
    telemetry_within(served, TAKEN_UP, holds).await
}

/// The answer of `GET /api/v1/telemetry` once `holds` is true of it, within `bound`.
async fn telemetry_within(
    served: &Served,
    bound: Duration,
    holds: impl Fn(&serde_json::Value) -> bool,
) -> serde_json::Value {
    let mut answer = serde_json::Value::Null;
    let held = wait::within(bound, async || {
        // Each request is a span, and a line of the log goes out beside it.
        let (status, body) = served.send("GET", "/api/v1/telemetry").await;
        assert_eq!(status, 200);
        answer = serde_json::from_slice(&body).unwrap();
        holds(&answer).then(|| answer.clone())
    })
    .await;
    held.unwrap_or_else(|| panic!("{answer}"))
}

const SIGNALS: [&str; 3] = ["metrics", "logs", "traces"];

/// Whether every signal of `answer` is in `state`.
fn all_are(answer: &serde_json::Value, state: &str) -> bool {
    SIGNALS
        .iter()
        .all(|signal| answer["signals"][signal]["state"] == state)
}

#[tokio::test(flavor = "multi_thread")]
async fn the_api_tells_whether_each_signal_reaches_the_collector() {
    //! Verifies: OPS-one-collector-shown-per-signal G-41
    let off = Served::start(Fake::with(TWO)).await;
    let answer = telemetry_once(&off, |_| true).await;
    assert!(all_are(&answer, "off"), "{answer}");
    assert_eq!(
        (&answer["isOn"], &answer["from"]),
        (&serde_json::json!(false), &serde_json::Value::Null)
    );

    // One that takes it, one that refuses it, and one nobody listens for, with a password each.
    let (takes, _) = collector().await;
    let refusing = axum::Router::new().fallback(|| async { axum::http::StatusCode::FORBIDDEN });
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let refuses = format!("http://{}", listener.local_addr().unwrap());
    tokio::spawn(async move { axum::serve(listener, refusing).await });
    let absent = format!("http://127.0.0.1:{}", free_port());
    for (url, state) in [(takes, "arrives"), (refuses, "fails"), (absent, "fails")] {
        let named = url.replace("http://", "http://me:hidden@");
        let served =
            Served::start_exporting(Fake::with(TWO), &stub().display().to_string(), &named).await;
        let answer = telemetry_once(&served, |a| all_are(a, state)).await;
        assert_eq!(answer["from"], "--otlp");
        for signal in SIGNALS {
            let one = &answer["signals"][signal];
            assert_eq!(one["url"], format!("{url}/v1/{signal}"), "{one}");
            let (fails, arrives) = (one["failed"].is_object(), one["arrived"].is_u64());
            assert_eq!((fails, arrives), (state == "fails", state == "arrives"));
            let reason = one["failed"]["reason"].as_str();
            assert!(reason.is_none_or(|why| !why.is_empty()), "{one}");
        }
        assert!(!answer.to_string().contains("hidden"), "{answer}");
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn a_change_of_the_collector_holds_while_serve_runs() {
    //! Verifies: API-settings-file-with-program-keys OPS-one-collector-shown-per-signal G-41
    let home = scratch().join("home-of-a-changed-collector");
    let _ = std::fs::remove_dir_all(&home);
    std::fs::create_dir_all(home.join(".config/brood")).unwrap();
    let program = stub().display().to_string();
    let fake = Fake::with(TWO);
    let served = Served::start_at(fake.clone(), &program, false, None, &home).await;
    let ((first, at_first), (second, at_second)) = (collector().await, collector().await);
    let patch = async |url: serde_json::Value| {
        let change = serde_json::json!({ "telemetry.otlp": url }).to_string();
        let (status, body) = served.send_json("PATCH", "/api/v1/settings", &change).await;
        assert_eq!(status, 200);
        assert!(!String::from_utf8_lossy(&body).contains("waitsForServe"));
    };
    let goes_to = |url: &str| {
        let url = format!("{url}/v1/logs");
        move |a: &serde_json::Value| a["signals"]["logs"]["url"] == url
    };
    let arrives = |signal: &'static str| {
        move |a: &serde_json::Value| a["signals"][signal]["state"] == "arrives"
    };
    // Changed by the API: the log of the container from the start on.
    patch(first.clone().into()).await;
    telemetry_taken_up(&served, goes_to(&first)).await;
    let answer = telemetry_once(&served, arrives("logs")).await;
    assert_eq!(answer["from"], "file");
    assert!(holds(&at_first, "/v1/logs", "hello from the container"));

    // Changed beside it, as by the CLI or an editor.
    let file = home.join(".config/brood/settings.json");
    let text = serde_json::json!({ "telemetry.otlp": second }).to_string();
    std::fs::write(&file, text).unwrap();
    let moved = format!("{second}/v1/traces");
    telemetry_taken_up(&served, |a| a["signals"]["traces"]["url"] == moved).await;
    telemetry_once(&served, arrives("traces")).await;
    assert!(holds(&at_second, "/v1/traces", "/api/v1/telemetry"));
    // The old one gets what was queued, and then nothing more.
    // Outlasts: the end of the old export, which sends what was queued within 2 seconds.
    tokio::time::sleep(Duration::from_secs(3)).await;
    let before = at_first.lock().unwrap().len();

    // A file with a fault leaves the export as it is, for longer than a look at it takes.
    std::fs::write(&file, "{").unwrap();
    // Outlasts: two looks at the settings file, which `brood serve` takes every 2 seconds.
    tokio::time::sleep(Duration::from_secs(5)).await;
    let answer = telemetry_once(&served, |_| true).await;
    assert_eq!(answer["signals"]["traces"]["url"], moved);
    assert_eq!(at_first.lock().unwrap().len(), before);

    std::fs::write(&file, "{}").unwrap();
    telemetry_taken_up(&served, |a| all_are(a, "off")).await;
    let off = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_secs();
    // Once it is on again, the log goes on from when it went off.
    // The start of the log then tells when it went off from when it went on again.
    // Outlasts: the second of slack that the comparison of the two below allows.
    tokio::time::sleep(Duration::from_secs(4)).await;
    let read = fake.followed_since.lock().unwrap().len();
    let text = serde_json::json!({ "telemetry.otlp": second }).to_string();
    std::fs::write(&file, text).unwrap();
    telemetry_taken_up(&served, goes_to(&second)).await;
    telemetry_once(&served, arrives("logs")).await;
    let since = fake.followed_since.lock().unwrap()[read];
    assert!(since.abs_diff(off as i64) <= 1, "{since} for {off}");

    // `--otlp` wins, whatever the file says.
    let text = serde_json::json!({ "telemetry.otlp": second }).to_string();
    std::fs::write(&file, text).unwrap();
    let served = Served::start_at(Fake::with(TWO), &program, false, Some(&first), &home).await;
    // Outlasts: two looks at the settings file, which `brood serve` takes every 2 seconds.
    tokio::time::sleep(Duration::from_secs(5)).await;
    let answer = telemetry_once(&served, |_| true).await;
    assert_eq!(answer["signals"]["logs"]["url"], format!("{first}/v1/logs"));
}

/// How often `needle` arrived at the collector's logs, over every body.
fn times_logged(received: &std::sync::Mutex<Vec<(String, Vec<u8>)>>, needle: &str) -> usize {
    let received = received.lock().unwrap();
    let bodies = received.iter().filter(|(path, _)| path == "/v1/logs");
    bodies
        .map(|(_, body)| {
            body.windows(needle.len())
                .filter(|w| *w == needle.as_bytes())
                .count()
        })
        .sum()
}

/// Waits until the collector has received each of `needles` in its logs.
async fn logged(served: &Served, received: &Received, needles: &[&str]) {
    let mut missing = Vec::new();
    let all = wait::within(wait::HANG, async || {
        let flushed = served.telemetry.clone();
        tokio::task::spawn_blocking(move || flushed.flush())
            .await
            .unwrap();
        missing = needles
            .iter()
            .filter(|needle| times_logged(received, needle) == 0)
            .collect();
        missing.is_empty().then_some(())
    })
    .await;
    assert!(all.is_some(), "the collector lacks {missing:?}");
}

/// A `brood serve` over `fake` that sends to a collector of the test's own, as `--otlp` names it,
/// with what the collector received, and the export to turn on again after a pause.
async fn exporting_logs(
    fake: Fake,
    case: &str,
) -> (Served, Received, Option<brood_api::telemetry::Collector>) {
    let home = scratch().join(format!("home-of-{case}"));
    let _ = std::fs::remove_dir_all(&home);
    std::fs::create_dir_all(&home).unwrap();
    let (url, received) = collector().await;
    let program = stub().display().to_string();
    // Open before `brood serve` follows it, so that no read of it ends before the first line.
    fake.log.open();
    let log = fake.log.clone();
    let served = Served::start_at(fake, &program, false, Some(&url), &home).await;
    // `brood serve` sends what was written from its start on, which it takes in a task of its own;
    // once it reads the log, that start is taken, and every line written from then on is sent.
    log.opened(1).await;
    let home = home.display().to_string();
    let env = move |name: &str| (name == "HOME").then(|| home.clone());
    let kept = brood_core::settings::Kept::read(&env).unwrap_or_default();
    let on = brood_api::telemetry::collector(&kept, Some(&url), &env).unwrap();
    (served, received, on)
}

#[tokio::test(flavor = "multi_thread")]
async fn a_line_written_in_each_of_two_pauses_within_seconds_arrives_once() {
    //! Verifies: API-settings-file-with-program-keys OPS-one-collector-shown-per-signal G-41
    let fake = Fake::with(TWO);
    let (served, received, on) = exporting_logs(fake.clone(), "two-pauses").await;
    fake.log.write("before-the-pauses");
    logged(&served, &received, &["before-the-pauses"]).await;

    served.telemetry.turn(None).unwrap();
    let (first, second) = fake.log.write("in-the-first-pause");
    fake.log.handled(first).await;
    served.telemetry.turn(on.clone()).unwrap();
    // The second pause begins in a later second, by which the engine's log is read anew.
    wait::until("the clock stands", async || seconds_now() > second).await;
    served.telemetry.turn(None).unwrap();
    let (then, _) = fake.log.write("in-the-second-pause");
    fake.log.handled(then).await;
    served.telemetry.turn(on).unwrap();
    fake.log.write("after-the-pauses");

    let lines = [
        "before-the-pauses",
        "in-the-first-pause",
        "in-the-second-pause",
        "after-the-pauses",
    ];
    logged(&served, &received, &lines).await;
    let times: Vec<_> = lines
        .map(|line| (line, times_logged(&received, line)))
        .to_vec();
    assert_eq!(times, lines.map(|line| (line, 1)).to_vec());
}

#[tokio::test(flavor = "multi_thread")]
async fn a_line_held_back_by_a_pause_arrives_once_a_second_pause_begins_before_it_is_read_again() {
    //! Verifies: API-settings-file-with-program-keys OPS-one-collector-shown-per-signal G-41
    let fake = Fake::with(TWO);
    let (served, received, on) =
        exporting_logs(fake.clone(), "a-pause-before-the-line-again").await;
    fake.log.write("before-the-held-pause");
    logged(&served, &received, &["before-the-held-pause"]).await;

    served.telemetry.turn(None).unwrap();
    let (held, second) = fake.log.write("held-over-two-pauses");
    fake.log.handled(held).await;
    // The log is read again once the logs are sent, but gives nothing before the second pause.
    fake.log.hold(true);
    let openings = fake.log.openings();
    served.telemetry.turn(on.clone()).unwrap();
    fake.log.opened(openings + 1).await;
    wait::until("the clock stands", async || seconds_now() > second).await;
    served.telemetry.turn(None).unwrap();
    fake.log.hold(false);
    fake.log.closed().await;
    served.telemetry.turn(on).unwrap();
    fake.log.write("after-the-held-pauses");

    let lines = [
        "before-the-held-pause",
        "held-over-two-pauses",
        "after-the-held-pauses",
    ];
    logged(&served, &received, &lines).await;
    let times: Vec<_> = lines
        .map(|line| (line, times_logged(&received, line)))
        .to_vec();
    assert_eq!(times, lines.map(|line| (line, 1)).to_vec());
}

#[tokio::test(flavor = "multi_thread")]
async fn a_line_kept_while_a_read_ended_before_its_first_line_arrives() {
    //! Verifies: OPS-one-collector-shown-per-signal G-41
    let fake = Fake::with(TWO);
    // The first read gives nothing, and the engine ends it a second after the line was kept.
    fake.log.hold(true);
    let (served, received, _) =
        exporting_logs(fake.clone(), "a-read-that-ended-before-a-line").await;
    let since = *fake.followed_since.lock().unwrap().last().unwrap();
    wait::until("the clock stands", async || seconds_now() > since).await;
    let (_, kept) = fake.log.write("kept-before-the-read-ended");
    wait::until("the clock stands", async || seconds_now() > kept).await;
    fake.log.end(true);
    fake.log.closed().await;
    fake.log.end(false);
    fake.log.hold(false);

    logged(&served, &received, &["kept-before-the-read-ended"]).await;
    assert_eq!(times_logged(&received, "kept-before-the-read-ended"), 1);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_line_of_one_stream_timed_before_one_of_the_other_kept_before_it_arrives() {
    //! Verifies: OPS-one-collector-shown-per-signal G-41
    let fake = Fake::with(TWO);
    let (served, received, _) = exporting_logs(fake.clone(), "two-streams-timed-apart").await;
    fake.log.write("before-the-two-streams");
    logged(&served, &received, &["before-the-two-streams"]).await;

    // The engine times each stream on its own, and keeps the later time first.
    let [now, ..] = fake.log.write_parts("between-the-two-streams", false)[..] else {
        unreachable!()
    };
    fake.log
        .write_at(now + 2_000_000, "stdout-timed-later", false);
    fake.log
        .write_at(now + 1_000_000, "stderr-timed-earlier", true);
    fake.log.write("after-the-two-streams");

    let lines = [
        "before-the-two-streams",
        "between-the-two-streams",
        "stdout-timed-later",
        "stderr-timed-earlier",
        "after-the-two-streams",
    ];
    logged(&served, &received, &lines).await;
    let times: Vec<_> = lines
        .map(|line| (line, times_logged(&received, line)))
        .to_vec();
    assert_eq!(times, lines.map(|line| (line, 1)).to_vec());
}

#[tokio::test(flavor = "multi_thread")]
async fn a_line_the_engine_keeps_in_parts_is_sent_in_parts_without_the_engines_times() {
    //! Verifies: OPS-one-collector-shown-per-signal G-41
    let fake = Fake::with(TWO);
    let (served, received, _) = exporting_logs(fake.clone(), "a-line-in-parts").await;
    let first = "a".repeat(ENGINE_PART);
    let rest = format!("{}-the-end-of-a-long-line", "b".repeat(100));
    let times = fake.log.write_parts(&format!("{first}{rest}"), false);
    assert_eq!(times.len(), 2);
    fake.log.write("after-a-long-line");

    logged(&served, &received, &[&first, &rest, "after-a-long-line"]).await;
    assert_eq!(times_logged(&received, &first), 1);
    assert_eq!(times_logged(&received, &rest), 1);
    for time in times {
        let time = rfc3339(time);
        assert_eq!(times_logged(&received, &time), 0, "{time} was sent");
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn a_line_the_engine_keeps_in_parts_across_a_pause_sends_each_part_once() {
    //! Verifies: API-settings-file-with-program-keys OPS-one-collector-shown-per-signal G-41
    let fake = Fake::with(TWO);
    let (served, received, on) = exporting_logs(fake.clone(), "a-line-in-parts-paused").await;
    let first = "c".repeat(ENGINE_PART);
    let rest = format!("{}-the-end-of-a-paused-long-line", "d".repeat(100));
    fake.log.write_part(&first, false);
    logged(&served, &received, &[&first]).await;

    served.telemetry.turn(None).unwrap();
    let parts = fake.log.write_part(&rest, true);
    fake.log.handled(parts).await;
    served.telemetry.turn(on).unwrap();
    fake.log.write("after-a-paused-long-line");

    logged(
        &served,
        &received,
        &[&first, &rest, "after-a-paused-long-line"],
    )
    .await;
    assert_eq!(times_logged(&received, &first), 1);
    assert_eq!(times_logged(&received, &rest), 1);
    assert_eq!(times_logged(&received, "after-a-paused-long-line"), 1);
}

#[tokio::test(flavor = "multi_thread")]
async fn no_line_written_across_a_short_pause_arrives_twice() {
    //! Verifies: API-settings-file-with-program-keys OPS-one-collector-shown-per-signal G-41
    let fake = Fake::with(TWO);
    let (served, received, on) = exporting_logs(fake.clone(), "a-short-pause").await;
    fake.log.write("before-a-short-pause");
    logged(&served, &received, &["before-a-short-pause"]).await;

    served.telemetry.turn(None).unwrap();
    let (during, _) = fake.log.write("in-a-short-pause");
    fake.log.handled(during).await;
    served.telemetry.turn(on).unwrap();
    let (after, _) = fake.log.write("after-a-short-pause");
    fake.log.handled(after).await;
    logged(&served, &received, &["in-a-short-pause"]).await;
    // Written once the pause is over and done with, so it arrives after any line sent again.
    fake.log.write("once-the-short-pause-is-over");

    let lines = [
        "before-a-short-pause",
        "in-a-short-pause",
        "after-a-short-pause",
        "once-the-short-pause-is-over",
    ];
    logged(&served, &received, &lines).await;
    let times: Vec<_> = lines
        .map(|line| (line, times_logged(&received, line)))
        .to_vec();
    assert_eq!(times, lines.map(|line| (line, 1)).to_vec());
}

#[tokio::test(flavor = "multi_thread")]
async fn a_signal_or_the_protocol_changed_in_the_file_holds_within_seconds() {
    //! Verifies: OPS-one-collector-shown-per-signal API-settings-file-with-program-keys G-41
    let home = scratch().join("home-of-switched-signals");
    let _ = std::fs::remove_dir_all(&home);
    std::fs::create_dir_all(home.join(".config/brood")).unwrap();
    let file = home.join(".config/brood/settings.json");
    let write = |json: serde_json::Value| std::fs::write(&file, json.to_string()).unwrap();
    let (url, _) = collector().await;
    write(serde_json::json!({ "telemetry.otlp": url }));
    let program = stub().display().to_string();
    let served = Served::start_at(Fake::with(TWO), &program, false, None, &home).await;
    let state = |signal: &'static str, state: &'static str| {
        move |a: &serde_json::Value| a["signals"][signal]["state"] == state
    };
    telemetry_once(&served, state("traces", "arrives")).await;
    write(serde_json::json!({ "telemetry.otlp": url, "telemetry.traces": false }));
    telemetry_taken_up(&served, |a| {
        state("traces", "off")(a) && a["signals"]["logs"]["url"] == format!("{url}/v1/logs")
    })
    .await;
    // Over gRPC, each signal goes to the base URL; the client is built within the runtime.
    write(serde_json::json!({ "telemetry.otlp": url, "telemetry.protocol": "grpc" }));
    telemetry_taken_up(&served, |a| a["signals"]["traces"]["url"] == url).await;

    // `--otlp` holds the collector, while the signals still follow the file.
    let (first, _) = collector().await;
    write(serde_json::json!({ "telemetry.otlp": url, "telemetry.logs": false }));
    let served = Served::start_at(Fake::with(TWO), &program, false, Some(&first), &home).await;
    let answer = telemetry_once(&served, state("logs", "off")).await;
    let traces = format!("{first}/v1/traces");
    assert_eq!(answer["signals"]["traces"]["url"], traces, "{answer}");
}

#[tokio::test(flavor = "multi_thread")]
async fn a_collector_out_of_reach_leaves_every_request_answered() {
    //! Verifies: OPS-one-collector-shown-per-signal G-41
    let url = format!("http://127.0.0.1:{}", free_port());
    let served =
        Served::start_exporting(Fake::with(TWO), &stub().display().to_string(), &url).await;
    let telemetry = served.telemetry.clone();
    let auth = [("Authorization", served.bearer())];
    let auth: Vec<(&str, &str)> = auth.iter().map(|(k, v)| (*k, v.as_str())).collect();
    let started = std::time::Instant::now();
    for _ in 0..20 {
        let (status, _, _) = served.get("/api/v1/workspaces", &auth).await;
        assert_eq!(status, 200);
        let (status, _, _) = served.get("/api/v1/usage", &auth).await;
        assert_eq!(status, 200);
    }
    assert!(started.elapsed() < std::time::Duration::from_secs(10));
    // A flush to no collector returns, with nothing to show for it.
    let flushed = telemetry.clone();
    tokio::time::timeout(
        std::time::Duration::from_secs(30),
        tokio::task::spawn_blocking(move || flushed.flush()),
    )
    .await
    .expect("the flush returned")
    .unwrap();
    tokio::time::timeout(std::time::Duration::from_secs(5), telemetry.shutdown())
        .await
        .expect("the shutdown returned within its bound");
}

#[tokio::test(flavor = "multi_thread")]
async fn the_holder_serves_a_pair_on_the_address_its_label_exposes_and_on_the_loopback_without() {
    //! Verifies: API-app-ports-one-tab-each G-26
    for exposed in [true, false] {
        let fake = Fake::with(&[("alpha", "/src/alpha", "running")]);
        let (inside, host) = (free_port(), free_port());
        {
            let mut labels = fake.labels.lock().unwrap();
            labels.insert("brood.app-ports".into(), format!("{host}:{inside}"));
            if exposed {
                labels.insert("brood.exposed".into(), format!("127.0.0.2:{host}"));
            }
        }
        let dir = std::env::temp_dir().join(format!("brood-api-exposed-{}", std::process::id()));
        std::fs::create_dir_all(dir.join("x86_64-unknown-linux-musl")).unwrap();
        std::fs::write(
            dir.join("x86_64-unknown-linux-musl/brood-server"),
            b"binary",
        )
        .unwrap();
        let holder = brood_api::Holder::with_opener(
            fake.clone(),
            brood_core::Servers::in_dir(dir),
            Arc::new(|_| Ok(())),
        );
        tokio::spawn(Arc::clone(&holder).hold());
        let view = wait::found("the port was never held", async || {
            let held = holder.forwards_now();
            let views = held.get("alpha").cloned().unwrap_or_default();
            views
                .into_iter()
                .find(|v| v.port == inside && v.host_port.is_some())
        })
        .await;
        assert_eq!(view.host_port, Some(host));
        let at: Option<std::net::IpAddr> = exposed.then(|| "127.0.0.2".parse().unwrap());
        assert_eq!(view.address, at);
        // The loopback's own address at that port is held only without the label.
        let free = std::net::TcpListener::bind(("127.0.0.1", host)).is_ok();
        assert_eq!(free, exposed);
        if exposed {
            assert!(std::net::TcpListener::bind(("127.0.0.2", host)).is_err());
        }
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn the_holder_opens_the_browser_once_where_a_port_asks_and_serves_an_app_port_pair_at_its_host_port()
 {
    //! Verifies: API-host-browser-opened-on-request API-app-ports-one-tab-each G-29
    let fake = Fake::with(&[("alpha", "/src/alpha", "running")]);
    let (browse, notify, inside, host) = (free_port(), free_port(), free_port(), free_port());
    *fake.ports.lock().unwrap() = vec![browse, notify];
    let attributes = |on_auto_forward| brood_core::PortAttributes {
        on_auto_forward,
        ..Default::default()
    };
    *fake.attributes.lock().unwrap() = Some(brood_core::PortsAttributes {
        entries: vec![
            (
                (browse, browse),
                attributes(brood_core::OnAutoForward::OpenBrowser),
            ),
            (
                (inside, inside),
                attributes(brood_core::OnAutoForward::OpenPreview),
            ),
            (
                (notify, notify),
                attributes(brood_core::OnAutoForward::Notify),
            ),
        ],
        other: Some(attributes(brood_core::OnAutoForward::Ignore)),
    });
    fake.labels
        .lock()
        .unwrap()
        .insert("brood.app-ports".into(), format!("{host}:{inside}"));
    let opened: Arc<Mutex<Vec<String>>> = Arc::default();
    let opener: brood_core::opener::Opener = {
        let opened = opened.clone();
        Arc::new(move |url| {
            opened.lock().unwrap().push(url.to_string());
            Ok(())
        })
    };
    let dir = std::env::temp_dir().join(format!("brood-api-server-{}", std::process::id()));
    std::fs::create_dir_all(dir.join("x86_64-unknown-linux-musl")).unwrap();
    std::fs::write(
        dir.join("x86_64-unknown-linux-musl/brood-server"),
        b"binary",
    )
    .unwrap();
    let holder =
        brood_api::Holder::with_opener(fake.clone(), brood_core::Servers::in_dir(dir), opener);
    tokio::spawn(Arc::clone(&holder).hold());
    let views = wait::found("not each port was held and opened", async || {
        let held = holder.forwards_now();
        let views = held.get("alpha").cloned().unwrap_or_default();
        (views.len() == 3 && opened.lock().unwrap().len() == 2).then_some(views)
    })
    .await;
    // The pair of appPort serves the port inside at its host port.
    let pair = views.iter().find(|v| v.port == inside).unwrap();
    assert_eq!(pair.host_port, Some(host));
    // Once each, and not for the port that only notifies.
    // Outlasts: the holder's next look for running Workspaces, every 3 seconds.
    tokio::time::sleep(Duration::from_secs(4)).await;
    let mut urls = opened.lock().unwrap().clone();
    urls.sort();
    let mut expected = vec![
        format!("http://localhost:{browse}"),
        format!("http://localhost:{host}"),
    ];
    expected.sort();
    assert_eq!(urls, expected);
}

/// The output of the process Session `id` of the fake's server, until it ends.
async fn output_of(fake: &Fake, id: u64) -> String {
    let server = Arc::clone(fake.server.get().expect("the fake's server"));
    let (client_end, server_end) = tokio::io::duplex(64 * 1024);
    tokio::spawn(brood_server::serve_shared(server_end, server));
    let mut own = brood_client::Connection::connect(client_end).await.unwrap();
    let mut process = own.watch_process(id).await.unwrap();
    let mut out = Vec::new();
    let read = async {
        while let Ok(Some(event)) = process.next().await {
            match event {
                brood_client::ProcessEvent::Stdout(data)
                | brood_client::ProcessEvent::Stderr(data) => out.extend(data),
                _ => break,
            }
        }
    };
    let _ = tokio::time::timeout(Duration::from_secs(60), read).await;
    String::from_utf8_lossy(&out).into_owned()
}

/// The process id a command wrote to `file`, once it did.
async fn pid_in(file: &std::path::Path) -> String {
    let what = format!("{} never came", file.display());
    wait::found(&what, async || {
        let pid = std::fs::read_to_string(file).ok()?;
        pid.ends_with('\n').then(|| pid.trim().to_string())
    })
    .await
}

/// Whether the process `pid` runs; one that ended and nobody waited for does not.
fn runs(pid: &str) -> bool {
    std::fs::read_to_string(format!("/proc/{pid}/stat")).is_ok_and(|stat| !stat.contains(") Z "))
}

/// Waits for the end of the process `pid`, which `what` names.
async fn ends(pid: &str, what: &str) {
    wait::until(&format!("{what} runs on"), async || !runs(pid)).await;
}

#[tokio::test(flavor = "multi_thread")]
async fn a_compound_that_does_not_get_through_leaves_no_session_unnamed() {
    //! Verifies: API-vscode-runs-with-guessed-uri G-23
    let folder = std::env::temp_dir().join(format!("brood-api-unanswered-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&folder);
    std::fs::create_dir_all(folder.join(".vscode")).unwrap();
    std::fs::write(
        folder.join(".vscode/tasks.json"),
        r#"{ "tasks": [
          { "label": "slow", "type": "shell", "command": "echo $$ > slow.pid; exec sleep 60" },
          { "label": "broken", "type": "shell", "command": "exit 3" } ] }"#,
    )
    .unwrap();
    std::fs::write(
        folder.join(".vscode/launch.json"),
        r#"{ "configurations": [
          { "name": "Server", "type": "node-terminal", "request": "launch",
            "command": "echo $$ > server.pid; exec sleep 60" },
          { "name": "Client", "type": "node-terminal", "request": "launch", "command": "true",
            "preLaunchTask": "slow" },
          { "name": "Broken", "type": "node-terminal", "request": "launch", "command": "true",
            "preLaunchTask": "broken" }
        ], "compounds": [
          { "name": "Slow", "configurations": ["Server", "Client"] },
          { "name": "Fails", "configurations": ["Server", "Broken"] } ] }"#,
    )
    .unwrap();
    let fake = Fake::with(TWO);
    *fake.folder.lock().unwrap() = Some(std::fs::canonicalize(&folder).unwrap());
    let served = Served::start(fake.clone()).await;

    // The client goes away while the second configuration is prepared: the first one ends too,
    // since nobody was told of it.
    let gone = served.post("/api/v1/workspaces/alpha/run", r#"{"compound":"Slow"}"#);
    let server = tokio::select! {
        _ = gone => panic!("the run answered before the second configuration was prepared"),
        server = async {
            pid_in(&folder.join("slow.pid")).await;
            pid_in(&folder.join("server.pid")).await
        } => server,
    };
    ends(&server, "the first configuration").await;

    // The second configuration fails: the error names the Session that runs on.
    std::fs::remove_file(folder.join("server.pid")).unwrap();
    let (status, body) = served
        .post("/api/v1/workspaces/alpha/run", r#"{"compound":"Fails"}"#)
        .await;
    let answer: serde_json::Value = serde_json::from_slice(&body).unwrap();
    assert_eq!(status, 400, "{answer}");
    let id = answer["sessions"][0].as_u64().expect("the Session's id");
    let server = pid_in(&folder.join("server.pid")).await;
    assert!(runs(&server));
    let (status, _) = served
        .send(
            "POST",
            &format!("/api/v1/workspaces/alpha/sessions/{id}/kill"),
        )
        .await;
    assert_eq!(status, 200);
    ends(&server, "the Session the error named").await;
    let _ = std::fs::remove_dir_all(&folder);
}

#[tokio::test(flavor = "multi_thread")]
async fn tasks_and_launch_configurations_run_with_their_dependencies_and_open_the_hosts_browser() {
    //! Verifies: API-vscode-runs-with-guessed-uri G-23
    let folder = std::env::temp_dir().join(format!("brood-api-run-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&folder);
    std::fs::create_dir_all(folder.join(".vscode")).unwrap();
    std::fs::create_dir_all(folder.join("tiny/src")).unwrap();
    std::fs::write(
        folder.join("tiny/Cargo.toml"),
        "[package]\nname = \"tiny\"\nversion = \"0.1.0\"\nedition = \"2021\"\n\n[workspace]\n",
    )
    .unwrap();
    std::fs::write(
        folder.join("tiny/src/main.rs"),
        "fn main() { println!(\"built-and-ran {}\", std::env::args().nth(1).unwrap_or_default()); }\n",
    )
    .unwrap();
    std::fs::write(
        folder.join(".vscode/tasks.json"),
        r#"{
          // Comments and trailing commas, as VS Code writes them.
          "version": "2.0.0",
          "tasks": [
            { "label": "prep", "type": "shell", "command": "echo prepared > prep.txt" },
            { "label": "server", "type": "shell", "isBackground": true,
        // Outlasts: the look for the begin pattern, so that the end pattern comes in a later read.
              "command": "echo starting; sleep 0.3; echo 'ready in 5 ms'; sleep 30",
              "problemMatcher": { "pattern": { "regexp": "(?!)" },
                "background": { "beginsPattern": "starting", "endsPattern": "ready in \\d+ ms" } } },
            { "label": "main", "type": "shell", "dependsOn": ["prep", "server"],
              "command": "cat prep.txt; echo main-ran-for ${input:who} in ${workspaceFolderBasename}" },
          ],
          "inputs": [ { "id": "who", "type": "promptString", "description": "Who?", "default": "me" } ]
        }"#,
    )
    .unwrap();
    std::fs::write(
        folder.join(".vscode/launch.json"),
        r#"{ "configurations": [
          { "name": "Example", "type": "node-terminal", "request": "launch",
            "command": "echo 'Local: http://localhost:4173/'; sleep 3",
            "serverReadyAction": { "pattern": "localhost:([0-9]+)", "uriFormat": "http://localhost:%s", "action": "openExternally" } },
          { "name": "Web", "type": "chrome", "request": "launch", "url": "http://localhost:5173" },
          { "name": "Java", "type": "java", "request": "launch", "mainClass": "X", "preLaunchTask": "prep" },
          { "name": "Tiny", "type": "lldb", "request": "launch", "args": ["from-launch"],
            "cargo": { "args": ["build", "--manifest-path", "${workspaceFolder}/tiny/Cargo.toml"], "filter": { "name": "tiny", "kind": "bin" } } }
        ], "compounds": [ { "name": "Both", "configurations": ["Web", "Java"] } ] }"#,
    )
    .unwrap();
    let fake = Fake::with(TWO);
    *fake.folder.lock().unwrap() = Some(std::fs::canonicalize(&folder).unwrap());
    let served = Served::start(fake.clone()).await;

    let (status, _, body) = served
        .get(
            "/api/v1/workspaces/alpha/run",
            &[("Authorization", &served.bearer())],
        )
        .await;
    assert_eq!(status, 200, "{}", String::from_utf8_lossy(&body));
    let listed: serde_json::Value = serde_json::from_slice(&body).unwrap();
    assert_eq!(listed["tasks"][2]["label"], "main");
    assert_eq!(listed["tasks"][2]["inputs"], serde_json::json!(["who"]));
    assert_eq!(listed["launches"][2]["runs"], false);
    assert_eq!(listed["inputs"][0]["default"], "me");

    // The task runs after its dependencies: one to its end, one in the background until ready.
    let (status, body) = served
        .post(
            "/api/v1/workspaces/alpha/run",
            r#"{"task":"main","inputs":{"who":"you"}}"#,
        )
        .await;
    let answer: serde_json::Value = serde_json::from_slice(&body).unwrap();
    assert_eq!(status, 200, "{answer}");
    let log = answer["log"].as_str().unwrap();
    assert!(log.contains("ready in 5 ms"), "{log}");
    let id = answer["sessions"][0].as_u64().unwrap();
    let out = output_of(&fake, id).await;
    assert!(out.contains("prepared"), "{out}");
    let base = folder.file_name().unwrap().to_string_lossy().into_owned();
    assert!(
        out.contains(&format!("main-ran-for you in {base}")),
        "{out}"
    );
    // The background task runs on, and a second run reuses it.
    let (status, body) = served
        .post("/api/v1/workspaces/alpha/run", r#"{"task":"server"}"#)
        .await;
    let again: serde_json::Value = serde_json::from_slice(&body).unwrap();
    assert_eq!(status, 200, "{again}");
    assert!(
        again["log"].as_str().unwrap().contains("runs already"),
        "{again}"
    );

    // A launch opens the host's browser once its output names the address.
    let (status, body) = served
        .post("/api/v1/workspaces/alpha/run", r#"{"launch":"Example"}"#)
        .await;
    assert_eq!(status, 200, "{}", String::from_utf8_lossy(&body));
    let opened = || fake.opened.lock().unwrap().clone();
    let url = "http://localhost:4173".to_string();
    wait::until("the launch opened no browser", async || {
        opened().contains(&url)
    })
    .await;

    // A compound: the URL of chrome opens, and Java runs its preLaunchTask alone.
    let (status, body) = served
        .post("/api/v1/workspaces/alpha/run", r#"{"compound":"Both"}"#)
        .await;
    let both: serde_json::Value = serde_json::from_slice(&body).unwrap();
    assert_eq!(status, 200, "{both}");
    assert_eq!(both["opened"], serde_json::json!(["http://localhost:5173"]));
    assert!(
        both["notes"][0].as_str().unwrap().contains("java"),
        "{both}"
    );

    // A cargo configuration runs the executable its build reports.
    let (status, body) = served
        .post("/api/v1/workspaces/alpha/run", r#"{"launch":"Tiny"}"#)
        .await;
    let tiny: serde_json::Value = serde_json::from_slice(&body).unwrap();
    assert_eq!(status, 200, "{tiny}");
    let out = output_of(&fake, tiny["sessions"][0].as_u64().unwrap()).await;
    assert!(out.contains("built-and-ran from-launch"), "{out}");

    // A client that goes away ends what runs before the main command, and nothing runs after it.
    std::fs::write(
        folder.join(".vscode/tasks.json"),
        r#"{ "tasks": [
          { "label": "slow", "type": "shell", "command": "echo $$ > slow.pid; exec sleep 60" },
          { "label": "after", "type": "shell", "dependsOn": ["slow"], "command": "touch after.txt" } ] }"#,
    )
    .unwrap();
    let gone = served.post("/api/v1/workspaces/alpha/run", r#"{"task":"after"}"#);
    let slow = folder.join("slow.pid");
    let pid = tokio::select! {
        _ = gone => panic!("the run answered before its dependency ended"),
        pid = pid_in(&slow) => pid,
    };
    ends(&pid, "the dependency").await;
    assert!(!folder.join("after.txt").exists());

    // An unknown variable is refused by name before anything runs.
    std::fs::remove_file(folder.join("prep.txt")).unwrap();
    std::fs::write(
        folder.join(".vscode/tasks.json"),
        r#"{ "tasks": [
          { "label": "prep", "type": "shell", "command": "echo prepared > prep.txt" },
          { "label": "bad", "type": "shell", "dependsOn": ["prep"], "command": "echo ${file}" } ] }"#,
    )
    .unwrap();
    let (status, body) = served
        .post("/api/v1/workspaces/alpha/run", r#"{"task":"bad"}"#)
        .await;
    assert_eq!(status, 400);
    assert!(String::from_utf8_lossy(&body).contains("${file}"));
    assert!(
        !folder.join("prep.txt").exists(),
        "a dependency ran before the unknown variable was refused"
    );

    // An unclosed variable is refused by name before anything runs, as an unknown one is.
    // Verifies: API-vscode-runs-with-guessed-uri
    std::fs::write(
        folder.join(".vscode/tasks.json"),
        r#"{ "tasks": [
          { "label": "prep", "type": "shell", "command": "echo prepared > prep.txt" },
          { "label": "open", "type": "shell", "dependsOn": ["prep"], "command": "echo ${workspaceFolder" } ] }"#,
    )
    .unwrap();
    let (status, body) = served
        .post("/api/v1/workspaces/alpha/run", r#"{"task":"open"}"#)
        .await;
    let refused = String::from_utf8_lossy(&body);
    assert_eq!(status, 400, "{refused}");
    assert!(refused.contains("${workspaceFolder"), "{refused}");
    assert!(refused.contains("unclosed"), "{refused}");
    assert!(
        !folder.join("prep.txt").exists(),
        "a dependency ran before the unclosed variable was refused"
    );
    let _ = std::fs::remove_dir_all(&folder);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_file_that_is_missing_holds_nothing_and_refuses_nothing() {
    //! Verifies: API-vscode-runs-with-guessed-uri
    let folder = std::env::temp_dir().join(format!("brood-api-missing-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&folder);
    std::fs::create_dir_all(folder.join(".vscode")).unwrap();
    let fake = Fake::with(TWO);
    *fake.folder.lock().unwrap() = Some(std::fs::canonicalize(&folder).unwrap());
    let served = Served::start(fake.clone()).await;
    let list = async || {
        let (status, _, body) = served
            .get(
                "/api/v1/workspaces/alpha/run",
                &[("Authorization", &served.bearer())],
            )
            .await;
        let listed: serde_json::Value = serde_json::from_slice(&body).unwrap();
        assert_eq!(status, 200, "{listed}");
        listed
    };

    // §1: "A file that is missing holds nothing." Neither file: the lists are empty.
    let listed = list().await;
    assert_eq!(listed["tasks"], serde_json::json!([]), "{listed}");
    assert_eq!(listed["launches"], serde_json::json!([]), "{listed}");

    // `.vscode/tasks.json` alone: its task is listed and runs.
    std::fs::write(
        folder.join(".vscode/tasks.json"),
        r#"{ "tasks": [ { "label": "only-task", "type": "shell", "command": "echo task-ran" } ] }"#,
    )
    .unwrap();
    assert_eq!(list().await["tasks"][0]["label"], "only-task");
    let (status, body) = served
        .post("/api/v1/workspaces/alpha/run", r#"{"task":"only-task"}"#)
        .await;
    let answer: serde_json::Value = serde_json::from_slice(&body).unwrap();
    assert_eq!(status, 200, "{answer}");
    let out = output_of(&fake, answer["sessions"][0].as_u64().unwrap()).await;
    assert!(out.contains("task-ran"), "{out}");

    // `.vscode/launch.json` alone: its configuration is listed and runs.
    std::fs::remove_file(folder.join(".vscode/tasks.json")).unwrap();
    std::fs::write(
        folder.join(".vscode/launch.json"),
        r#"{ "configurations": [ { "name": "only-launch", "type": "node-terminal",
          "request": "launch", "command": "echo launch-ran" } ] }"#,
    )
    .unwrap();
    assert_eq!(list().await["launches"][0]["name"], "only-launch");
    let (status, body) = served
        .post(
            "/api/v1/workspaces/alpha/run",
            r#"{"launch":"only-launch"}"#,
        )
        .await;
    let answer: serde_json::Value = serde_json::from_slice(&body).unwrap();
    assert_eq!(status, 200, "{answer}");
    let out = output_of(&fake, answer["sessions"][0].as_u64().unwrap()).await;
    assert!(out.contains("launch-ran"), "{out}");
    let _ = std::fs::remove_dir_all(&folder);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_compound_answers_once_its_parts_started_and_each_address_opens_after_the_answer() {
    //! Verifies: API-vscode-runs-with-guessed-uri
    let folder = std::env::temp_dir().join(format!("brood-api-compound-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&folder);
    std::fs::create_dir_all(folder.join(".vscode")).unwrap();
    std::fs::write(folder.join(".vscode/tasks.json"), r#"{ "tasks": [] }"#).unwrap();
    // Each server names its address only once the test opens the gate after the answer, so that
    // a run that waited for the addresses would never answer, and no timing decides it.
    let gate = folder.join("gate");
    let wait = format!("while [ ! -e '{}' ]; do sleep 0.05; done", gate.display());
    std::fs::write(
        folder.join(".vscode/launch.json"),
        format!(
            r#"{{ "configurations": [
          {{ "name": "One", "type": "node-terminal", "request": "launch",
            "command": "{wait}; echo 'Local: http://localhost:4181/'; sleep 30",
            "serverReadyAction": {{ "pattern": "localhost:([0-9]+)", "action": "openExternally" }} }},
          {{ "name": "Two", "type": "node-terminal", "request": "launch",
            "command": "{wait}; echo 'Local: http://localhost:4182/' >&2; sleep 30",
            "serverReadyAction": {{ "pattern": "localhost:([0-9]+)", "action": "openExternally" }} }}
        ], "compounds": [ {{ "name": "Both", "configurations": ["One", "Two"] }} ] }}"#
        ),
    )
    .unwrap();
    let fake = Fake::with(TWO);
    *fake.folder.lock().unwrap() = Some(std::fs::canonicalize(&folder).unwrap());
    let served = Served::start(fake.clone()).await;

    // `post` reads the answer to its end and closes the connection: the client goes away.
    let (status, body) = served
        .post("/api/v1/workspaces/alpha/run", r#"{"compound":"Both"}"#)
        .await;
    assert_eq!(status, 200, "{}", String::from_utf8_lossy(&body));
    let answer: serde_json::Value = serde_json::from_slice(&body).unwrap();
    assert_eq!(answer["sessions"].as_array().unwrap().len(), 2, "{answer}");
    // §7: the API answers once the parts started; `brood launch` alone waits for the addresses.
    let opened = fake.opened.lock().unwrap().clone();
    assert!(
        opened.is_empty(),
        "answered after an address opened: {opened:?}"
    );
    // Each part's watcher opens its address on its own, after the answer.
    std::fs::write(&gate, "").unwrap();
    wait::until("not each address opened", async || {
        let opened = fake.opened.lock().unwrap().clone();
        ["http://localhost:4181", "http://localhost:4182"]
            .iter()
            .all(|url| opened.contains(&url.to_string()))
    })
    .await;
    let _ = std::fs::remove_dir_all(&folder);
}

#[tokio::test(flavor = "multi_thread")]
async fn the_holder_holds_the_host_ports_its_label_names_and_shows_them_beside_the_forwards() {
    //! Verifies: SEC-host-ports-allowed-per-start G-27
    let fake = Fake::with(&[("alpha", "/src/alpha", "running")]);
    let port = free_port();
    fake.labels
        .lock()
        .unwrap()
        .insert("brood.host-ports".into(), port.to_string());
    // The port would be forwarded if `WatchPorts` found it, as the test process's others are not.
    *fake.attributes.lock().unwrap() = Some(only_found(port));
    let dir = std::env::temp_dir().join(format!("brood-api-server-{}", std::process::id()));
    std::fs::create_dir_all(dir.join("x86_64-unknown-linux-musl")).unwrap();
    std::fs::write(
        dir.join("x86_64-unknown-linux-musl/brood-server"),
        b"binary",
    )
    .unwrap();
    let holder = brood_api::Holder::with_opener(
        fake.clone(),
        brood_core::Servers::in_dir(dir),
        Arc::new(|_| Ok(())),
    );
    tokio::spawn(Arc::clone(&holder).hold());
    let to_host = || {
        holder
            .forwards_now()
            .get("alpha")?
            .iter()
            .find(|v| v.to_host)
            .cloned()
    };
    let view = wait::found("no host port held", async || to_host()).await;
    assert_eq!((view.port, view.host_port), (port, Some(port)), "{view:?}");
    assert!(brood_api::describe(&view).contains("reaches the host's"));
    // The server's own listener is no found port served back to the host, after rounds of
    // `WatchPorts` that would have found it (SEC-host-ports-allowed-per-start §1).
    // Outlasts: two rounds of `WatchPorts`, which the Brood Server makes every second.
    tokio::time::sleep(Duration::from_millis(2500)).await;
    let views = holder
        .forwards_now()
        .get("alpha")
        .cloned()
        .unwrap_or_default();
    assert!(
        !views.iter().any(|v| !v.to_host && v.port == port),
        "{views:?}"
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn the_holder_holds_the_collectors_port_as_a_host_port() {
    //! Verifies: OPS-one-collector-shown-per-signal SEC-host-ports-allowed-per-start G-41
    let fake = Fake::with(&[("alpha", "/src/alpha", "running")]);
    // The fake's container shares the test's loopback, so no collector listens there.
    let port = free_port();
    fake.labels
        .lock()
        .unwrap()
        .insert("brood.collector-port".into(), port.to_string());
    let dir = std::env::temp_dir().join(format!("brood-api-collector-{}", std::process::id()));
    std::fs::create_dir_all(dir.join("x86_64-unknown-linux-musl")).unwrap();
    std::fs::write(
        dir.join("x86_64-unknown-linux-musl/brood-server"),
        b"binary",
    )
    .unwrap();
    let holder = brood_api::Holder::with_opener(
        fake.clone(),
        brood_core::Servers::in_dir(dir),
        Arc::new(|_| Ok(())),
    );
    tokio::spawn(Arc::clone(&holder).hold());
    let to_host = || {
        holder
            .forwards_now()
            .get("alpha")?
            .iter()
            .find(|v| v.to_host)
            .cloned()
    };
    let view = wait::found("no collector's port held", async || to_host()).await;
    assert_eq!((view.port, view.host_port), (port, Some(port)), "{view:?}");
}

#[tokio::test(flavor = "multi_thread")]
async fn a_host_port_whose_listen_failed_leaves_the_workspaces_own_port_at_that_number_forwarded() {
    //! Verifies: SEC-host-ports-allowed-per-start G-27
    let fake = Fake::with(&[("alpha", "/src/alpha", "running")]);
    // A process of the Workspace listens at the port first, so that the server's `Listen` fails
    // there and `WatchPorts` finds the process's port, which no listener of the server's holds
    // (SEC-host-ports-allowed-per-start §1).
    let own = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let port = own.local_addr().unwrap().port();
    fake.labels
        .lock()
        .unwrap()
        .insert("brood.host-ports".into(), port.to_string());
    *fake.attributes.lock().unwrap() = Some(only_found(port));
    let dir = std::env::temp_dir().join(format!("brood-api-failed-listen-{}", std::process::id()));
    std::fs::create_dir_all(dir.join("x86_64-unknown-linux-musl")).unwrap();
    std::fs::write(
        dir.join("x86_64-unknown-linux-musl/brood-server"),
        b"binary",
    )
    .unwrap();
    let holder = brood_api::Holder::with_opener(
        fake.clone(),
        brood_core::Servers::in_dir(dir),
        Arc::new(|_| Ok(())),
    );
    tokio::spawn(Arc::clone(&holder).hold());
    let what = format!("the Workspace's own port {port} is not forwarded");
    wait::until(&what, async || {
        let views = holder
            .forwards_now()
            .get("alpha")
            .cloned()
            .unwrap_or_default();
        let failed = views.iter().any(|v| v.to_host && v.error.is_some());
        let forwarded = views
            .iter()
            .any(|v| !v.to_host && v.port == port && v.found && v.host_port.is_some());
        failed && forwarded
    })
    .await;
    drop(own);
}

/// A Fake with the Workspaces of `TWO`, and beside them a running database with a published
/// port, a container that exited, and a helper of Brood that clones a Git URL.
fn with_others() -> Fake {
    let fake = Fake::with(TWO);
    let other = |id: &str, name: &str, state: &str| brood_core::ContainerEntry {
        id: id.into(),
        name: name.into(),
        image: format!("{name}:1"),
        state: state.into(),
        status: format!("{state} a while"),
        created: 1_700_000_000,
        ..Default::default()
    };
    let mut db = other("id-db", "db", "running");
    db.ports = vec![brood_core::PublishedPort {
        container_port: 5432,
        protocol: "tcp".into(),
        host_ip: Some("127.0.0.1".into()),
        host_port: Some(15432),
    }];
    let mut helper = other("id-clone", "brood-clone", "running");
    helper.labels = HashMap::from([("brood.helper".to_string(), "clone".to_string())]);
    *fake.others.lock().unwrap() = vec![db, other("id-old", "old", "exited"), helper];
    fake
}

// Verifies: API-foreign-containers-started-stopped-removed G-38
#[tokio::test(flavor = "multi_thread")]
async fn the_containers_brood_did_not_start_are_listed_with_the_count_of_each_running_one() {
    let fake = with_others();
    *fake.count_takes.lock().unwrap() = Duration::from_secs(3);
    let served = Served::start(fake.clone()).await;
    let mut socket = served.socket("/api/v1/containers").await.unwrap();
    // The list comes at once, and does not wait for the counts, which join it later.
    let opened = Instant::now();
    let first = next_text(&mut socket).await;
    assert!(opened.elapsed() < Duration::from_secs(2), "{first}");
    assert!(first["containers"][0]["usage"].is_null(), "{first}");
    let listed = loop {
        let message = next_text(&mut socket).await;
        if !message["containers"][0]["usage"].is_null() {
            break message;
        }
    };
    let containers = listed["containers"].as_array().unwrap();
    let names: Vec<&str> = containers
        .iter()
        .map(|c| c["name"].as_str().unwrap())
        .collect();
    assert_eq!(
        names,
        ["db", "old"],
        "neither a Workspace nor a helper: {listed}"
    );
    let db = &containers[0];
    assert_eq!(db["image"], "db:1");
    assert_eq!(db["status"], "running a while");
    assert_eq!(db["created"], 1_700_000_000);
    assert_eq!(
        db["ports"],
        serde_json::json!([{
            "containerPort": 5432, "protocol": "tcp", "hostIp": "127.0.0.1", "hostPort": 15432,
        }])
    );
    assert_eq!(db["usage"]["cpuPercent"], 12.5);
    assert_eq!(db["usage"]["memory"], 256 << 20);
    assert!(
        containers[1]["usage"].is_null(),
        "a stopped container has no count: {listed}"
    );
    // An engine that fails is named in the stream.
    fake.down.store(true, std::sync::atomic::Ordering::SeqCst);
    let failed = next_text(&mut socket).await;
    assert_eq!(
        failed,
        serde_json::json!({ "error": "the container engine failed: the engine is down" })
    );
}

// Verifies: API-foreign-containers-started-stopped-removed G-38
#[tokio::test(flavor = "multi_thread")]
async fn the_logs_of_a_foreign_container_follow_its_last_lines_and_any_other_is_missing() {
    let served = Served::start(with_others()).await;
    for path in [
        "/api/v1/containers/id-alpha/logs",
        "/api/v1/containers/alpha/logs",
        "/api/v1/containers/brood-clone/logs",
        "/api/v1/containers/gone/logs",
    ] {
        match served.socket(path).await {
            Err(WsError::Http(response)) => assert_eq!(response.status(), 404, "{path}"),
            other => panic!("{path} opened: {other:?}"),
        }
    }
    for id in ["db", "id-old"] {
        let mut socket = served
            .socket(&format!("/api/v1/containers/{id}/logs"))
            .await
            .unwrap();
        assert_eq!(
            next_text(&mut socket).await,
            serde_json::json!({ "stdout": "the last 200 lines\n" })
        );
        assert_eq!(
            next_text(&mut socket).await,
            serde_json::json!({ "stderr": "a warning\n" })
        );
        assert_eq!(
            next_text(&mut socket).await,
            serde_json::json!({ "end": true })
        );
    }
}

// Verifies: API-foreign-containers-started-stopped-removed G-38
#[tokio::test(flavor = "multi_thread")]
async fn the_list_and_the_logs_of_containers_answer_no_method_that_could_change_one() {
    let served = Served::start(with_others()).await;
    for path in ["/api/v1/containers", "/api/v1/containers/db/logs"] {
        for method in ["POST", "PUT", "PATCH", "DELETE"] {
            let (status, body) = served.send(method, path).await;
            let body = String::from_utf8_lossy(&body);
            assert_eq!(status, 405, "{method} {path}: {body}");
        }
    }
}

/// The requests that change the container `id`.
fn changes_of(id: &str) -> [(&'static str, String); 3] {
    [
        ("POST", format!("/api/v1/containers/{id}/start")),
        ("POST", format!("/api/v1/containers/{id}/stop")),
        ("DELETE", format!("/api/v1/containers/{id}")),
    ]
}

// Verifies: API-foreign-containers-started-stopped-removed
#[tokio::test(flavor = "multi_thread")]
async fn a_foreign_container_is_started_stopped_and_removed_and_any_other_is_missing() {
    let fake = with_others();
    let served = Served::start(fake.clone()).await;
    // A stop of a stopped one and a start of a running one succeed and change nothing.
    for (method, path) in [
        ("POST", "/api/v1/containers/old/stop"),
        ("POST", "/api/v1/containers/db/start"),
    ] {
        assert_eq!(served.send(method, path).await.0, 200, "{path}");
    }
    assert!(fake.changes.lock().unwrap().is_empty());
    for (method, path) in [
        ("POST", "/api/v1/containers/db/stop"),
        ("POST", "/api/v1/containers/id-old/start"),
        ("DELETE", "/api/v1/containers/old"),
    ] {
        let (status, body) = served.send(method, path).await;
        let body = String::from_utf8_lossy(&body);
        assert_eq!(status, 200, "{method} {path}: {body}");
    }
    let asked = ["stop id-db", "start id-old", "remove id-old"];
    assert_eq!(*fake.changes.lock().unwrap(), asked);
    // Neither a Workspace, nor a helper, nor a container that is not there.
    for id in ["alpha", "id-alpha", "brood-clone", "id-clone", "gone"] {
        for (method, path) in changes_of(id) {
            assert_eq!(served.send(method, &path).await.0, 404, "{method} {path}");
        }
    }
    assert_eq!(*fake.changes.lock().unwrap(), asked);
    // An engine that fails is named.
    fake.down.store(true, std::sync::atomic::Ordering::SeqCst);
    for (method, path) in changes_of("db") {
        assert_eq!(served.send(method, &path).await.0, 502, "{method} {path}");
    }
}

// Verifies: API-foreign-containers-started-stopped-removed
#[tokio::test(flavor = "multi_thread")]
async fn a_container_that_runs_is_paused_or_restarts_is_not_removed() {
    let fake = with_others();
    let served = Served::start(fake.clone()).await;
    for state in ["running", "paused", "restarting"] {
        fake.others.lock().unwrap()[0].state = state.into();
        for path in ["/api/v1/containers/db", "/api/v1/containers/db?force=true"] {
            let (status, body) = served.send("DELETE", path).await;
            let body = String::from_utf8_lossy(&body);
            assert_eq!(status, 409, "{state}: {body}");
        }
    }
    assert!(fake.changes.lock().unwrap().is_empty());
}

// Verifies: API-foreign-containers-started-stopped-removed
#[tokio::test(flavor = "multi_thread")]
async fn a_stop_that_removes_the_container_is_refused_until_the_client_says_so() {
    let fake = with_others();
    *fake.removed_once_stopped.lock().unwrap() = vec!["id-db".into()];
    let served = Served::start(fake.clone()).await;
    for path in [
        "/api/v1/containers/db/stop",
        "/api/v1/containers/db/stop?remove=false",
    ] {
        let (status, body) = served.send("POST", path).await;
        assert_eq!(status, 409, "{path}");
        let body = String::from_utf8_lossy(&body);
        assert!(body.contains(r#""removes":true"#), "{body}");
    }
    assert!(fake.changes.lock().unwrap().is_empty());
    let (status, _) = served
        .send("POST", "/api/v1/containers/db/stop?remove=true")
        .await;
    assert_eq!(status, 200);
    assert_eq!(*fake.changes.lock().unwrap(), ["stop id-db"]);
}

/// The engine of [`with_others`] with volumes and networks: `db` mounts `shop_data` and joins
/// `shop_default` with `old`, and the helper mounts Brood's own `dc-projects`.
fn with_volumes_and_networks() -> Fake {
    let fake = with_others();
    for c in fake.others.lock().unwrap().iter_mut() {
        match c.name.as_str() {
            "db" => {
                c.volumes = vec!["shop_data".into()];
                c.networks = vec!["shop_default".into()];
            }
            "old" => c.networks = vec!["shop_default".into()],
            _ => c.volumes = vec!["dc-projects".into()],
        }
    }
    let volume = |name: &str| brood_core::VolumeEntry {
        name: name.into(),
        driver: "local".into(),
        scope: "local".into(),
        mountpoint: format!("/volumes/{name}/_data"),
        created: "2026-11-21T19:33:41+01:00".into(),
        ..Default::default()
    };
    *fake.volumes.lock().unwrap() = vec![volume("shop_data"), volume("dc-projects")];
    *fake.sizes.lock().unwrap() = HashMap::from([("shop_data".to_string(), 127_127_551)]);
    *fake.networks.lock().unwrap() = vec![brood_core::NetworkEntry {
        id: "net-shop".into(),
        name: "shop_default".into(),
        driver: "bridge".into(),
        scope: "local".into(),
        subnets: vec![brood_core::Subnet {
            subnet: "10.89.2.0/24".into(),
            gateway: Some("10.89.2.1".into()),
        }],
        created: "2026-10-06T12:14:20+02:00".into(),
        ..Default::default()
    }];
    fake
}

// Verifies: API-volumes-networks-watched-read-only G-39
#[tokio::test(flavor = "multi_thread")]
async fn each_volume_is_listed_with_its_size_and_the_containers_that_mount_it() {
    let fake = with_volumes_and_networks();
    let served = Served::start(fake.clone()).await;
    let mut socket = served.socket("/api/v1/volumes").await.unwrap();
    let listed = loop {
        let message = next_text(&mut socket).await;
        if !message["volumes"][1]["size"].is_null() {
            break message;
        }
    };
    let shop = &listed["volumes"][1];
    assert_eq!(shop["name"], "shop_data");
    assert_eq!(shop["driver"], "local");
    assert_eq!(shop["mountpoint"], "/volumes/shop_data/_data");
    assert_eq!(shop["created"], "2026-11-21T19:33:41+01:00");
    assert_eq!(shop["size"], 127_127_551);
    assert_eq!(shop["brood"], false);
    assert_eq!(
        shop["containers"],
        serde_json::json!([{ "id": "id-db", "name": "db", "brood": false }])
    );
    let own = &listed["volumes"][0];
    assert_eq!(
        own["brood"], true,
        "Brood keeps its clones in dc-projects: {listed}"
    );
    assert!(
        own["size"].is_null(),
        "the engine measured no size: {listed}"
    );
    assert_eq!(
        own["containers"],
        serde_json::json!([{ "id": "id-clone", "name": "brood-clone", "brood": true }])
    );
    // An engine that fails is named in the stream.
    fake.down.store(true, std::sync::atomic::Ordering::SeqCst);
    assert_eq!(
        next_text(&mut socket).await,
        serde_json::json!({ "error": "the container engine failed: the engine is down" })
    );
}

// Verifies: API-volumes-networks-watched-read-only G-39
#[tokio::test(flavor = "multi_thread")]
async fn each_network_is_listed_with_the_containers_that_join_it() {
    let fake = with_volumes_and_networks();
    let served = Served::start(fake.clone()).await;
    let mut socket = served.socket("/api/v1/networks").await.unwrap();
    let listed = next_text(&mut socket).await;
    assert_eq!(
        listed,
        serde_json::json!({ "networks": [{
            "id": "net-shop",
            "name": "shop_default",
            "driver": "bridge",
            "scope": "local",
            "internal": false,
            "created": "2026-10-06T12:14:20+02:00",
            "labels": {},
            "subnets": [{ "subnet": "10.89.2.0/24", "gateway": "10.89.2.1" }],
            "containers": [
                { "id": "id-db", "name": "db", "brood": false },
                { "id": "id-old", "name": "old", "brood": false },
            ],
        }] })
    );
    fake.down.store(true, std::sync::atomic::Ordering::SeqCst);
    assert_eq!(
        next_text(&mut socket).await,
        serde_json::json!({ "error": "the container engine failed: the engine is down" })
    );
}

// Verifies: API-volumes-networks-watched-read-only G-39
#[tokio::test(flavor = "multi_thread")]
async fn the_volumes_and_networks_endpoints_answer_no_method_that_could_change_one() {
    let served = Served::start(with_volumes_and_networks()).await;
    for path in ["/api/v1/volumes", "/api/v1/networks"] {
        for method in ["POST", "PUT", "PATCH", "DELETE"] {
            let (status, body) = served.send(method, path).await;
            let body = String::from_utf8_lossy(&body);
            assert_eq!(status, 405, "{method} {path}: {body}");
        }
    }
}

// Verifies: API-foreign-containers-started-stopped-removed API-volumes-networks-watched-read-only
// Verifies: G-38 G-39
#[tokio::test(flavor = "multi_thread")]
async fn the_lists_are_sorted_by_name_and_stay_still_when_the_engine_answers_in_another_order() {
    let fake = with_volumes_and_networks();
    let named = |id: &str, name: &str| brood_core::NetworkEntry {
        id: id.into(),
        name: name.into(),
        ..Default::default()
    };
    *fake.networks.lock().unwrap() = vec![
        named("2", "same"),
        named("3", "Host"),
        named("1", "same"),
        named("4", "bridge"),
    ];
    {
        let mut others = fake.others.lock().unwrap();
        let second = brood_core::PublishedPort {
            container_port: 80,
            protocol: "tcp".into(),
            ..Default::default()
        };
        others[0].ports.push(second);
        others.reverse();
    }
    let served = Served::start(fake.clone()).await;
    let mut containers = served.socket("/api/v1/containers").await.unwrap();
    let mut volumes = served.socket("/api/v1/volumes").await.unwrap();
    let mut networks = served.socket("/api/v1/networks").await.unwrap();
    let names = |list: &serde_json::Value| -> Vec<String> {
        let entries = list.as_array().unwrap().iter();
        entries
            .map(|e| e["name"].as_str().unwrap().to_string())
            .collect()
    };

    let listed = loop {
        let message = next_text(&mut containers).await;
        if !message["containers"][0]["usage"].is_null() {
            break message;
        }
    };
    assert_eq!(names(&listed["containers"]), ["db", "old"]);
    let ports = &listed["containers"][0]["ports"];
    assert_eq!(ports[0]["containerPort"], 80, "{listed}");
    assert_eq!(ports[1]["containerPort"], 5432, "{listed}");
    let listed = loop {
        let message = next_text(&mut volumes).await;
        if !message["volumes"][1]["size"].is_null() {
            break message;
        }
    };
    assert_eq!(names(&listed["volumes"]), ["dc-projects", "shop_data"]);
    let listed = next_text(&mut networks).await;
    assert_eq!(
        names(&listed["networks"]),
        ["bridge", "Host", "same", "same"]
    );
    assert_eq!(listed["networks"][2]["id"], "1", "{listed}");

    // The same entries in another order are no change: nothing is sent.
    {
        let mut others = fake.others.lock().unwrap();
        others.reverse();
        others[0].ports.reverse();
    }
    fake.volumes.lock().unwrap().reverse();
    fake.networks.lock().unwrap().reverse();
    let still = Duration::from_millis(2500);
    tokio::select! {
        message = next_text(&mut containers) => panic!("sent again: {message}"),
        message = next_text(&mut volumes) => panic!("sent again: {message}"),
        message = next_text(&mut networks) => panic!("sent again: {message}"),
        // Outlasts: two looks of each stream at the engine, which it takes every second.
        () = tokio::time::sleep(still) => {}
    }
}

// Verifies: API-container-storage-measured-on-demand
#[tokio::test(flavor = "multi_thread")]
async fn the_storage_of_one_container_is_measured_stopped_or_not() {
    let fake = with_others();
    let served = Served::start(fake.clone()).await;
    for (path, container) in [
        ("/api/v1/workspaces/alpha/storage", "id-alpha"),
        ("/api/v1/workspaces/beta/storage", "id-beta"),
        ("/api/v1/containers/id-db/storage", "id-db"),
        ("/api/v1/containers/old/storage", "id-old"),
    ] {
        let (status, body) = served.send("GET", path).await;
        assert_eq!(status, 200, "{path}");
        let answer: serde_json::Value = serde_json::from_slice(&body).unwrap();
        assert_eq!(
            answer,
            serde_json::json!({ "writable": 4096, "total": null }),
            "a number the engine does not report is null"
        );
        assert_eq!(
            std::mem::take(&mut *fake.measured.lock().unwrap()),
            [container],
            "{path} measures its container alone"
        );
    }
}

// Verifies: API-container-storage-measured-on-demand
#[tokio::test(flavor = "multi_thread")]
async fn a_storage_is_missing_for_a_container_of_the_other_kind_and_a_bad_gateway_when_it_fails() {
    let fake = with_others();
    let served = Served::start(fake.clone()).await;
    for path in [
        "/api/v1/workspaces/gone/storage",
        "/api/v1/workspaces/db/storage",
        "/api/v1/containers/gone/storage",
        "/api/v1/containers/id-alpha/storage",
        "/api/v1/containers/brood-clone/storage",
    ] {
        let (status, _) = served.send("GET", path).await;
        assert_eq!(status, 404, "{path}");
    }
    assert!(fake.measured.lock().unwrap().is_empty());
    let paths = [
        "/api/v1/workspaces/alpha/storage",
        "/api/v1/containers/db/storage",
    ];
    for (flag, message) in [
        (&fake.measure_fails, "the measurement timed out"),
        (&fake.down, "the engine is down"),
    ] {
        flag.store(true, std::sync::atomic::Ordering::SeqCst);
        for path in paths {
            let (status, body) = served.send("GET", path).await;
            let body = String::from_utf8_lossy(&body);
            assert_eq!(status, 502, "{path}: {body}");
            assert!(body.contains(message), "{path}: {body}");
        }
    }
}

// Verifies: API-container-storage-measured-on-demand
#[tokio::test(flavor = "multi_thread")]
async fn no_stream_and_no_usage_measures_a_storage() {
    let fake = with_volumes_and_networks();
    let served = Served::start(fake.clone()).await;
    let mut sockets = Vec::new();
    for path in [
        "/api/v1/events",
        "/api/v1/containers",
        "/api/v1/volumes",
        "/api/v1/networks",
    ] {
        let mut socket = served.socket(path).await.unwrap();
        next_text(&mut socket).await;
        sockets.push(socket);
    }
    for path in [
        "/api/v1/workspaces",
        "/api/v1/usage",
        "/api/v1/workspaces/alpha/usage",
    ] {
        assert_eq!(served.send("GET", path).await.0, 200, "{path}");
    }
    // Each stream asks the engine again while its socket is open.
    // Outlasts: two looks of each stream at the engine, which it takes every second.
    tokio::time::sleep(Duration::from_millis(2500)).await;
    drop(sockets);
    assert!(fake.measured.lock().unwrap().is_empty());
}

// Verifies: API-host-folders-listed-by-name
#[tokio::test(flavor = "multi_thread")]
async fn the_folders_of_the_host_are_listed_by_name_without_a_file() {
    let top = scratch().join("host-folders");
    for folder in ["b", "Alpha", ".hidden", "with space", "b/inner"] {
        std::fs::create_dir_all(top.join(folder)).unwrap();
    }
    std::fs::write(top.join("file.txt"), "text").unwrap();
    for (target, link) in [("b", "linked"), ("file.txt", "to-file"), ("gone", "broken")] {
        let _ = std::fs::remove_file(top.join(link));
        std::os::unix::fs::symlink(top.join(target), top.join(link)).unwrap();
    }
    let served = Served::start(Fake::with(TWO)).await;
    let list = async |path: String| {
        let (status, body) = served.send("GET", &path).await;
        let body: serde_json::Value = serde_json::from_slice(&body).unwrap();
        (status, body)
    };
    let of = |path: &str| format!("/api/v1/host/folders?path={path}");
    let top = top.display().to_string();

    let (status, body) = list(of(&top)).await;
    assert_eq!(status, 200, "{body}");
    assert_eq!(
        body,
        serde_json::json!({
            "path": top,
            "parent": scratch().display().to_string(),
            "folders": [".hidden", "Alpha", "b", "linked", "with space"],
        })
    );
    // A link keeps its own path, and `..` is resolved.
    let (_, body) = list(of(&format!("{top}/linked/"))).await;
    assert_eq!(body["path"], format!("{top}/linked"));
    assert_eq!(body["folders"], serde_json::json!(["inner"]));
    let (_, body) = list(of(&format!("{top}/b/.."))).await;
    let resolved = std::fs::canonicalize(&top).unwrap();
    assert_eq!(body["path"], resolved.display().to_string());
    let (_, body) = list(of("/")).await;
    assert_eq!(body["parent"], serde_json::Value::Null);

    for (path, wanted) in [
        ("src/app".to_string(), 400),
        (format!("{top}/no-such"), 404),
        (format!("{top}/file.txt"), 404),
    ] {
        let (status, body) = list(of(&path)).await;
        assert_eq!(status, wanted, "{path}: {body}");
        assert!(body["error"].is_string(), "{path}: {body}");
    }
}

// Verifies: API-host-folders-listed-by-name
#[tokio::test(flavor = "multi_thread")]
async fn the_folders_of_the_home_are_listed_where_no_path_is_given() {
    let home = scratch().join("home");
    std::fs::create_dir_all(home.join("src")).unwrap();
    let served = Served::start(Fake::with(TWO)).await;
    for path in ["/api/v1/host/folders", "/api/v1/host/folders?path="] {
        let (status, body) = served.send("GET", path).await;
        let body: serde_json::Value = serde_json::from_slice(&body).unwrap();
        assert_eq!(status, 200, "{body}");
        assert_eq!(body["path"], home.display().to_string());
        let folders = body["folders"].as_array().unwrap();
        assert!(folders.contains(&"src".into()), "{body}");
    }
}

// Verifies: API-host-folders-listed-by-name SEC-home-via-workspace-and-logins
#[tokio::test(flavor = "multi_thread")]
async fn an_empty_or_relative_home_is_no_home_to_list() {
    for home in ["", "relative"] {
        let served = Served::start_at(
            Fake::with(TWO),
            &stub().display().to_string(),
            false,
            None,
            std::path::Path::new(home),
        )
        .await;
        let (status, body) = served.send("GET", "/api/v1/host/folders").await;
        let body: serde_json::Value = serde_json::from_slice(&body).unwrap();
        assert_eq!(status, 404, "{home:?}: {body}");
        assert_eq!(
            body["error"],
            brood_core::xdg::missing("HOME"),
            "{home:?}: {body}"
        );
    }
}

// Verifies: API-host-folders-listed-by-name
#[tokio::test(flavor = "multi_thread")]
async fn the_host_folders_endpoint_answers_no_method_that_could_change_one() {
    let served = Served::start(Fake::with(TWO)).await;
    for method in ["POST", "PUT", "PATCH", "DELETE"] {
        let (status, _) = served.send(method, "/api/v1/host/folders?path=/tmp").await;
        assert_eq!(status, 405, "{method}");
    }
}

// Verifies: API-engine-capacity-shown
#[tokio::test(flavor = "multi_thread")]
async fn the_disks_of_the_engine_are_read_once_each_and_a_folder_that_is_not_there_has_no_numbers()
{
    let engine = scratch().join("engine");
    let containerd = scratch().join("containerd");
    for folder in [&engine, &containerd] {
        std::fs::create_dir_all(folder).unwrap();
    }
    let fake = Fake::with(TWO);
    let served = Served::start(fake.clone()).await;
    let disks = async || {
        let (status, body) = served.send("GET", "/api/v1/host/disks").await;
        let body: serde_json::Value = serde_json::from_slice(&body).unwrap();
        (status, body)
    };

    // An engine whose folders this host does not have.
    let elsewhere = scratch().join("elsewhere");
    let unread = serde_json::json!({ "path": elsewhere });
    *fake.data_folders.lock().unwrap() = vec![elsewhere.clone()];
    assert_eq!(disks().await, (200, serde_json::json!([unread])));
    // One that names no folder, such as one on another machine.
    fake.data_folders.lock().unwrap().clear();
    assert_eq!(disks().await, (200, serde_json::json!([])));

    *fake.data_folders.lock().unwrap() = vec![elsewhere, engine.clone(), containerd];
    let (status, body) = disks().await;
    assert_eq!(status, 200, "{body}");
    let entries = body.as_array().unwrap();
    assert_eq!(entries.len(), 2, "{body}");
    assert_eq!(entries[0], unread);
    assert_eq!(entries[1]["path"], engine.display().to_string());
    let bytes = |name: &str| entries[1][name].as_u64().unwrap();
    assert!(bytes("total") > 0 && bytes("used") > 0, "{body}");
    assert!(
        bytes("used") + bytes("available") <= bytes("total"),
        "{body}"
    );

    fake.down.store(true, std::sync::atomic::Ordering::SeqCst);
    let (status, body) = disks().await;
    assert_eq!(status, 502, "{body}");
    assert!(body["error"].is_string(), "{body}");
}

// Verifies: API-engine-capacity-shown
#[tokio::test(flavor = "multi_thread")]
async fn the_cpus_of_the_engine_are_answered_as_it_reports_them() {
    use std::sync::atomic::Ordering::SeqCst;
    let fake = Fake::with(TWO);
    let served = Served::start(fake.clone()).await;
    let engine = async || {
        let (status, body) = served.send("GET", "/api/v1/engine").await;
        let body: serde_json::Value = serde_json::from_slice(&body).unwrap();
        (status, body)
    };
    fake.cpus.store(24, SeqCst);
    assert_eq!(engine().await, (200, serde_json::json!({ "cpus": 24 })));
    fake.cpus.store(0, SeqCst);
    assert_eq!(engine().await, (200, serde_json::json!({ "cpus": null })));
    fake.down.store(true, SeqCst);
    let (status, body) = engine().await;
    assert_eq!(status, 502, "{body}");
    assert!(body["error"].is_string(), "{body}");
}

// Verifies: API-ui-through-local-http-api
#[tokio::test(flavor = "multi_thread")]
async fn the_version_of_brood_serve_is_answered() {
    let served = Served::start(Fake::with(TWO)).await;
    let (status, body) = served.send("GET", "/api/v1/version").await;
    let body: serde_json::Value = serde_json::from_slice(&body).unwrap();
    assert_eq!(
        (status, body),
        (
            200,
            serde_json::json!({ "version": env!("CARGO_PKG_VERSION") })
        )
    );
}

/// The chat shows what Claude Code thinks. No test here can run the page either: what it asks for
/// is looked for in its scripts.
#[test]
fn the_web_ui_asks_for_thoughts_and_goes_on_without_where_claude_code_refuses_the_option() {
    // Verifies: API-chat-holds-one-restartable-claude
    let app = include_str!("../web/app.js");
    for rule in [
        r#"["--thinking-display", "summarized"],"#,
        "].filter(([option]) => !unknownOptions[name]?.has(option));",
        "if (extras.some(([option]) => option === refused)) {",
    ] {
        assert!(app.contains(rule), "no {rule}");
    }
    let claude = include_str!("../web/claude.js");
    for rule in [
        r#"line.subtype === "thinking_tokens""#,
        r#"if (this.thinking != null) return { text: "Thinking", at: this.thinking };"#,
        // What a subagent does shows with the agent it is of, and with no other tool.
        "this.running.get(line.parent_tool_use_id).inner = text;",
    ] {
        assert!(claude.contains(rule), "no {rule}");
    }
}

/// A new chat lets Claude Code edit files without asking for each, as the maintainer asked. No test
/// here can run the page: the mode is looked for in its script.
#[test]
fn a_new_chat_of_the_web_ui_accepts_edits() {
    let app = include_str!("../web/app.js");
    for rule in [
        r#"const presetMode = "acceptEdits";"#,
        r#"chat.options ??= { model: "", effort: "", mode: presetMode };"#,
        // After `/clear`, and where `/plan` is left.
        "options.mode ||= presetMode;",
        r#"options.mode === "plan" && !value ? presetMode : "plan""#,
        r#"...(mode ? ["--permission-mode", mode] : []),"#,
    ] {
        assert!(app.contains(rule), "no {rule}");
    }
}

/// The settings dialog asks before it trusts a source, and before one it removes falls to its
/// owner's entry. It reads the list anew before it changes it. No test here runs the page, so each
/// rule is looked for in its script.
/// Verifies: SEC-logins-host-or-none-chosen
#[test]
fn the_web_ui_asks_before_a_source_gets_more_logins() {
    let script = include_str!("../web/settings.js");
    for rule in [
        r#"if (logins !== "none" && !confirm("#,
        "if (wider && !confirm(",
        r#"const { settings: now } = await request("settings");"#,
        "if (await changeTrusted((now) => ({ ...without(now, source), [source]: logins })))",
    ] {
        assert!(script.contains(rule), "no {rule}");
    }
    let sends = script.matches(r#"{ "logins.trusted": "#).count();
    assert_eq!(sends, 1, "each change goes through changeTrusted");
}

/// The page goes back to a shell by the rules below, which no test here can run: each is looked for
/// in the page's script. A login shell is a terminal Session without a command.
/// Verifies: API-sessions-resume-where-stopped
#[test]
fn the_web_ui_goes_back_to_its_own_shell_or_the_youngest_without_a_client() {
    let app = include_str!("../web/app.js");
    let body = |function: &str| {
        app.split(&format!("function {function}"))
            .nth(1)
            .and_then(|rest| rest.split("\n}\n").next())
            .unwrap_or_else(|| panic!("{function} in app.js"))
    };
    for (function, rule) in [
        ("shellToResume(", "if (mine && !mine.attached) return mine;"),
        (
            "shellToResume(",
            r#"s.kind === "terminal" && !s.command.length && !s.exit && !s.attached"#,
        ),
        (
            "shellToResume(",
            "b.started - a.started || b.id - a.id)[0] ?? null",
        ),
        ("openShell(", "const found = shellToResume(sessions, kept);"),
    ] {
        assert!(body(function).contains(rule), "no {rule} in {function}");
    }
    assert!(app.contains(r#"$("new-shell").addEventListener("click", () => openTerminal({}));"#));
}

/// A name declared twice at the top of a script is a syntax error: the browser runs none of it, and
/// the page stays at "connecting".
#[test]
fn the_web_uis_scripts_declare_no_top_level_name_twice() {
    for (script, text) in [
        ("app.js", include_str!("../web/app.js")),
        ("markdown.js", include_str!("../web/markdown.js")),
        ("claude.js", include_str!("../web/claude.js")),
        ("conversations.js", include_str!("../web/conversations.js")),
        ("tools.js", include_str!("../web/tools.js")),
        ("settings.js", include_str!("../web/settings.js")),
    ] {
        let mut seen = std::collections::HashSet::new();
        for line in text.lines() {
            // `import { a, b as c } from "…"` declares `a` and `c`.
            if let Some(names) = line
                .strip_prefix("import {")
                .and_then(|rest| rest.split_once('}'))
            {
                for name in names.0.split(',') {
                    let name = name.rsplit(" as ").next().unwrap().trim();
                    assert!(
                        seen.insert(name.to_string()),
                        "{script} declares {name} twice"
                    );
                }
                continue;
            }
            let line = line.strip_prefix("export ").unwrap_or(line);
            let line = line.strip_prefix("async ").unwrap_or(line);
            let Some(rest) = ["const ", "let ", "class ", "function "]
                .iter()
                .find_map(|word| line.strip_prefix(word))
            else {
                continue;
            };
            let name: String = rest
                .chars()
                .take_while(|c| c.is_alphanumeric() || matches!(c, '_' | '$'))
                .collect();
            assert!(
                name.is_empty() || seen.insert(name.clone()),
                "{script} declares {name} twice"
            );
        }
        assert!(!seen.is_empty(), "{script}: no declaration found");
    }
}

/// A home with transcripts of the folder `work`, and a stand-in for `claude` beside it: `agents`
/// prints what `agents.json` holds, or fails without that file, and any other call names itself
/// there under the id in `id` and waits for a line.
fn conversations(case: &str) -> (std::path::PathBuf, std::path::PathBuf, String) {
    use std::os::unix::fs::PermissionsExt;
    let home = scratch().join(format!("conversations-{case}"));
    let _ = std::fs::remove_dir_all(&home);
    let folder = scratch().join("work").display().to_string();
    let name: String = folder
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() { c } else { '-' })
        .collect();
    let transcripts = home.join(".claude/projects").join(name);
    std::fs::create_dir_all(&transcripts).unwrap();
    let claude = home.join("claude");
    std::fs::write(
        &claude,
        "#!/bin/sh\ncd \"$(dirname \"$0\")\" || exit 1\n\
         if [ \"$1\" = agents ]; then cat agents.json; exit; fi\n\
         printf '[{\"sessionId\":\"%s\",\"pid\":%s}]' \"$(cat id)\" $$ >agents.json\n\
         echo ready; read -r line\n",
    )
    .unwrap();
    std::fs::set_permissions(&claude, std::fs::Permissions::from_mode(0o755)).unwrap();
    (home, transcripts, claude.display().to_string())
}

async fn json_of(served: &Served, path: &str) -> (u16, serde_json::Value) {
    let bearer = served.bearer();
    let (status, _, body) = served.get(path, &[("Authorization", &bearer)]).await;
    (status, serde_json::from_slice(&body).unwrap())
}

/// A file an answer names opens on a click, wherever in the chat the answer stands. No test here
/// can run the page: what listens, and what it holds, are looked for in its files.
#[test]
fn a_click_on_a_file_is_heard_wherever_the_chat_shows_an_answer() {
    let app = include_str!("../web/app.js");
    let listens = r#"  $("chat").addEventListener(kind, (event) => {
    if (event.button !== 2) openFile(event, null);"#;
    assert!(app.contains(listens), "no {listens}");
    let page = include_str!("../web/index.html");
    let (_, chat) = page.split_once(r#"<div id="chat""#).unwrap();
    let (chat, _) = chat.split_once(r#"<ul id="slash""#).unwrap();
    for part in ["history", "messages", "questions"] {
        assert!(chat.contains(&format!(r#"<div id="{part}""#)), "no {part}");
    }
}

const CONVERSATIONS: &str = "/api/v1/workspaces/alpha/conversations";
const FIRST: &str = "11111111-1111-4111-8111-111111111111";
const SECOND: &str = "22222222-2222-4222-8222-222222222222";

#[tokio::test(flavor = "multi_thread")]
async fn the_conversations_of_the_folder_are_listed_with_their_state() {
    //! Verifies: API-conversations-listed-by-transcript G-35
    let (home, transcripts, claude) = conversations("list");
    let served = Served::start_at(Fake::with(TWO), &claude, true, None, &home).await;
    std::fs::write(transcripts.join(format!("{FIRST}.jsonl")), "{}\n").unwrap();
    let old = std::time::SystemTime::now() - Duration::from_secs(3600);
    std::fs::File::open(transcripts.join(format!("{FIRST}.jsonl")))
        .unwrap()
        .set_modified(old)
        .unwrap();
    std::fs::write(transcripts.join(format!("{SECOND}.jsonl")), "{}\n{}\n").unwrap();
    // No conversation: another name, and the folder of one's subagents.
    std::fs::write(transcripts.join("notes.jsonl"), "{}\n").unwrap();
    std::fs::create_dir_all(transcripts.join(FIRST)).unwrap();
    // One of another folder is not named.
    let other = home.join(".claude/projects/-elsewhere");
    std::fs::create_dir_all(&other).unwrap();
    let elsewhere = "33333333-3333-4333-8333-333333333333";
    std::fs::write(other.join(format!("{elsewhere}.jsonl")), "{}\n").unwrap();

    // `claude agents` fails: nobody knows what runs.
    let (status, answer) = json_of(&served, CONVERSATIONS).await;
    assert_eq!(status, 200, "{answer}");
    let listed = answer["conversations"].as_array().unwrap();
    let ids: Vec<_> = listed.iter().map(|c| c["id"].as_str().unwrap()).collect();
    assert_eq!(ids, [SECOND, FIRST], "{answer}");
    assert_eq!(listed[0]["size"], 6);
    assert!(listed.iter().all(|c| c["state"] == "unknown"), "{answer}");
    assert!(answer["unknown"].is_string(), "{answer}");

    // Claude Code in a terminal of Brood runs the first: its Session is named.
    std::fs::write(home.join("id"), FIRST).unwrap();
    let mut socket = served
        .socket("/api/v1/workspaces/alpha/terminal?claude=true")
        .await
        .unwrap();
    let Message::Text(text) = next_message(&mut socket).await else {
        panic!("expected the Session's id");
    };
    let session = serde_json::from_str::<serde_json::Value>(&text).unwrap()["session"].clone();
    read_until(&mut socket, "ready").await;
    let (_, answer) = json_of(&served, CONVERSATIONS).await;
    let listed = answer["conversations"].as_array().unwrap();
    assert_eq!(listed[1]["state"], "running", "{answer}");
    assert_eq!(listed[1]["session"], session, "{answer}");
    assert_eq!(listed[0]["state"], "ended", "{answer}");
    assert_eq!(answer["unknown"], serde_json::Value::Null);
    socket
        .send(Message::Binary(b"end\n".to_vec().into()))
        .await
        .unwrap();

    // Until Claude Code names itself, the command of its Session tells; a copy is another one.
    for (more, state) in [("&fork=false", "running"), ("", "ended")] {
        let path = format!(
            "/api/v1/workspaces/alpha/terminal?claude=true&remoteControl=true&resume={FIRST}{more}"
        );
        let mut socket = served.socket(&path).await.unwrap();
        read_until(&mut socket, "ready").await;
        std::fs::write(home.join("agents.json"), "[]").unwrap();
        let (_, answer) = json_of(&served, CONVERSATIONS).await;
        let listed = answer["conversations"].as_array().unwrap();
        assert_eq!(listed[1]["state"], state, "{answer}");
        assert_eq!(
            listed[1]["session"].is_u64(),
            state == "running",
            "{answer}"
        );
        socket
            .send(Message::Binary(b"end\n".to_vec().into()))
            .await
            .unwrap();
        while !matches!(next_message(&mut socket).await, Message::Text(t) if t.contains("exit")) {}
    }

    // One that no Session of Brood runs has none, and noise of a login shell in front is skipped.
    let pid = std::process::id();
    let agents = format!("[motd]\n[{{\"sessionId\":\"{SECOND}\",\"pid\":{pid}}}]\n");
    std::fs::write(home.join("agents.json"), agents).unwrap();
    let (_, answer) = json_of(&served, CONVERSATIONS).await;
    let listed = answer["conversations"].as_array().unwrap();
    assert_eq!(listed[0]["state"], "running", "{answer}");
    assert_eq!(listed[0]["session"], serde_json::Value::Null, "{answer}");
}

#[tokio::test(flavor = "multi_thread")]
async fn a_transcript_is_read_in_whole_lines_and_passed_on_as_it_is() {
    //! Verifies: API-conversations-listed-by-transcript
    let (home, transcripts, claude) = conversations("read");
    let (url, received) = collector().await;
    let served = Served::start_at(Fake::with(TWO), &claude, false, Some(&url), &home).await;
    let telemetry = served.telemetry.clone();
    let mut whole = String::new();
    for n in 0..9000 {
        whole.push_str(&format!(
            "{{\"type\":\"never-seen-{n}\",\"text\":\"{}\"}}\n",
            "ü".repeat(200)
        ));
        // One line longer than a part, in the middle and at neither end.
        if n == 4000 {
            whole.push_str(&format!("\"{}\"\n", "long".repeat(700_000)));
        }
    }
    let file = transcripts.join(format!("{FIRST}.jsonl"));
    // The last line is still being written.
    std::fs::write(&file, format!("{whole}{{\"half")).unwrap();
    let at = format!("{CONVERSATIONS}/{FIRST}");

    let mut forward = String::new();
    let mut after = 0;
    loop {
        let (status, part) = json_of(&served, &format!("{at}?after={after}")).await;
        assert_eq!(status, 200, "{part}");
        assert_eq!(part["start"], after);
        let lines = part["lines"].as_str().unwrap();
        after = part["end"].as_u64().unwrap();
        if lines.is_empty() {
            break;
        }
        assert!(lines.ends_with('\n'));
        assert!(lines.len() <= 1 << 20 || lines.lines().count() == 1);
        forward.push_str(lines);
    }
    assert!(forward == whole, "{} of {}", forward.len(), whole.len());

    let mut backward = String::new();
    let mut query = String::new();
    loop {
        let (status, part) = json_of(&served, &format!("{at}{query}")).await;
        assert_eq!(status, 200, "{part}");
        backward.insert_str(0, part["lines"].as_str().unwrap());
        let start = part["start"].as_u64().unwrap();
        if start == 0 {
            break;
        }
        query = format!("?before={start}");
    }
    assert!(backward == whole, "{} of {}", backward.len(), whole.len());

    // A first line one byte longer than a part, whose first byte alone is cut off.
    let first = format!("{}\n", "x".repeat(1 << 20));
    std::fs::write(transcripts.join(format!("{SECOND}.jsonl")), &first).unwrap();
    let (_, part) = json_of(&served, &format!("{CONVERSATIONS}/{SECOND}")).await;
    assert_eq!(part["end"], first.len());
    assert_eq!(part["lines"].as_str().unwrap().len(), first.len());
    std::fs::remove_file(transcripts.join(format!("{SECOND}.jsonl"))).unwrap();

    for (path, refused) in [
        (format!("{CONVERSATIONS}/..%2Fx"), 400),
        (format!("{CONVERSATIONS}/{FIRST}.jsonl"), 400),
        (format!("{at}?before=1&after=1"), 400),
        (format!("{CONVERSATIONS}/{SECOND}"), 404),
    ] {
        let (status, answer) = json_of(&served, &path).await;
        assert_eq!(status, refused, "{path}: {answer}");
    }
    // The collector got the calls, and no line of the transcript.
    wait::until("no span arrived", async || {
        let flushed = telemetry.clone();
        tokio::task::spawn_blocking(move || flushed.flush())
            .await
            .unwrap();
        holds(&received, "/v1/traces", "/conversations/{id}")
    })
    .await;
    for path in ["/v1/traces", "/v1/logs", "/v1/metrics"] {
        assert!(!holds(&received, path, "never-seen"), "{path}");
    }
}

/// A home with a folder of Claude Code's data of each of `names`, each with its record, and a fake
/// engine whose Workspace of the same name has it by its label; a name in `gone` has no Workspace.
fn kept_data(
    case: &str,
    names: &[&str],
    gone: &[&str],
) -> (std::path::PathBuf, std::path::PathBuf, Fake) {
    let home = scratch().join(format!("claude-data-{case}"));
    let _ = std::fs::remove_dir_all(&home);
    let data = home.join(".local/share/brood/claude");
    for name in names {
        std::fs::create_dir_all(data.join(name).join("projects")).unwrap();
        std::fs::write(data.join(name).join("projects/t.jsonl"), "0123456789").unwrap();
        std::fs::write(
            data.join(format!("{name}.brood-source")),
            format!("/src/{name}\n"),
        )
        .unwrap();
    }
    let with: Vec<_> = names
        .iter()
        .filter(|n| !gone.contains(n))
        .map(|n| (*n, "/src/x", "exited"))
        .collect();
    let fake = Fake::with(&with);
    for container in fake.containers.lock().unwrap().iter_mut() {
        let name = container.labels["brood.workspace"].clone();
        let label = data.join(name).display().to_string();
        container.labels.insert("brood.claudeData".into(), label);
    }
    (home, data, fake)
}

#[tokio::test]
async fn a_removal_removes_the_labelled_volume_of_git_without_asking_and_keeps_another() {
    //! Verifies: SEC-git-config-in-a-volume
    let fake = Fake::with(&[
        ("alpha", "/src/alpha", "exited"),
        ("beta", "/src/beta", "exited"),
    ]);
    // alpha's volume bears Brood's label; beta's name holds a volume of the user's own (§14).
    for (name, labelled) in [("alpha", true), ("beta", false)] {
        let labels = match labelled {
            true => HashMap::from([("brood.source".into(), format!("/src/{name}"))]),
            false => HashMap::new(),
        };
        fake.volumes.lock().unwrap().push(brood_core::VolumeEntry {
            name: format!("brood-git-{name}"),
            labels,
            ..Default::default()
        });
    }
    let served = Served::start(fake.clone()).await;
    let (status, body) = served.delete("/api/v1/workspaces/alpha").await;
    assert_eq!(status, 200, "{}", String::from_utf8_lossy(&body));
    let answer: serde_json::Value = serde_json::from_slice(&body).unwrap();
    assert_eq!(
        answer["gitVolume"]["removed"], "brood-git-alpha",
        "{answer}"
    );
    assert_eq!(
        *fake.changes.lock().unwrap(),
        ["remove volume brood-git-alpha"]
    );
    let (status, body) = served.delete("/api/v1/workspaces/beta").await;
    assert_eq!(status, 200, "{}", String::from_utf8_lossy(&body));
    let answer: serde_json::Value = serde_json::from_slice(&body).unwrap();
    assert!(answer["gitVolume"].is_null(), "{answer}");
    assert_eq!(fake.changes.lock().unwrap().len(), 1);
    let volumes = fake.volumes.lock().unwrap();
    assert!(volumes.iter().all(|v| v.name != "brood-git-alpha"));
    assert!(volumes.iter().any(|v| v.name == "brood-git-beta"));
}

#[tokio::test]
async fn a_removal_keeps_the_data_of_claude_code_unless_asked_to_remove_it() {
    //! Verifies: OPS-claude-data-kept-per-workspace
    let (home, data, fake) = kept_data("removal", &["alpha", "beta", "gamma", "delta"], &[]);
    // beta's and gamma's volumes bear Brood's label; delta's name holds a volume of the user's own,
    // without it (§8, §11).
    for (name, labelled) in [("beta", true), ("gamma", true), ("delta", false)] {
        let labels = match labelled {
            true => HashMap::from([("brood.source".into(), format!("/src/{name}"))]),
            false => HashMap::new(),
        };
        fake.volumes.lock().unwrap().push(brood_core::VolumeEntry {
            name: format!("brood-claude-{name}"),
            driver: "local".into(),
            scope: "local".into(),
            mountpoint: String::new(),
            created: String::new(),
            labels,
        });
    }
    let served = Served::start_at(
        fake.clone(),
        &stub().display().to_string(),
        true,
        None,
        &home,
    )
    .await;
    let (status, body) = served.delete("/api/v1/workspaces/alpha").await;
    assert_eq!(status, 200, "{}", String::from_utf8_lossy(&body));
    let answer: serde_json::Value = serde_json::from_slice(&body).unwrap();
    assert_eq!(
        answer["claudeData"]["kept"],
        data.join("alpha").display().to_string()
    );
    assert!(data.join("alpha/projects/t.jsonl").exists());
    // A word that is no choice is refused before anything goes.
    let (status, _) = served
        .delete("/api/v1/workspaces/beta?claudeData=drop")
        .await;
    assert_eq!(status, 400);
    assert!(
        fake.containers
            .lock()
            .unwrap()
            .iter()
            .any(|c| c.id == "id-beta")
    );
    let (status, body) = served
        .delete("/api/v1/workspaces/beta?claudeData=remove")
        .await;
    assert_eq!(status, 200, "{}", String::from_utf8_lossy(&body));
    let answer: serde_json::Value = serde_json::from_slice(&body).unwrap();
    assert_eq!(
        answer["claudeData"]["removed"],
        data.join("beta").display().to_string()
    );
    assert!(!data.join("beta").exists() && !data.join("beta.brood-source").exists());
    // Its volume goes with the folder, and the kept one's stays (§8, §10).
    assert_eq!(
        *fake.changes.lock().unwrap(),
        ["remove volume brood-claude-beta"]
    );
    assert!(
        !fake
            .containers
            .lock()
            .unwrap()
            .iter()
            .any(|c| c.id == "id-beta")
    );
    // A label without its record beside the folder names no folder of Brood's: it stays, and the
    // answer says so.
    std::fs::remove_file(data.join("gamma.brood-source")).unwrap();
    let (status, body) = served
        .delete("/api/v1/workspaces/gamma?claudeData=remove")
        .await;
    assert_eq!(status, 200, "{}", String::from_utf8_lossy(&body));
    let answer: serde_json::Value = serde_json::from_slice(&body).unwrap();
    assert_eq!(
        answer["claudeData"]["kept"],
        data.join("gamma").display().to_string()
    );
    assert!(data.join("gamma/projects/t.jsonl").exists());
    // Its volume bears Brood's label, so it goes all the same (§10).
    assert_eq!(
        fake.changes.lock().unwrap()[1..],
        ["remove volume brood-claude-gamma"]
    );
    // A volume of the Workspace's name without Brood's label is none of Brood's, and stays (§11).
    let (status, body) = served
        .delete("/api/v1/workspaces/delta?claudeData=remove")
        .await;
    assert_eq!(status, 200, "{}", String::from_utf8_lossy(&body));
    assert!(!data.join("delta").exists());
    assert_eq!(fake.changes.lock().unwrap().len(), 2);
}

#[tokio::test]
async fn a_removal_whose_data_cannot_be_removed_answers_500_with_what_is_gone() {
    //! Verifies: ARC-start-removal-steps-shared OPS-claude-data-kept-per-workspace
    use std::os::unix::fs::PermissionsExt;
    let (home, data, fake) = kept_data("removal-fails", &["alpha"], &[]);
    fake.volumes.lock().unwrap().push(brood_core::VolumeEntry {
        name: "brood-git-alpha".into(),
        labels: HashMap::from([("brood.source".into(), "/src/alpha".into())]),
        ..Default::default()
    });
    let locked = data.join("alpha/projects");
    std::fs::set_permissions(&locked, std::fs::Permissions::from_mode(0o555)).unwrap();
    // Where the test runs as root, the mode does not hold, and nothing fails.
    let holds = std::fs::write(locked.join("probe"), "").is_err();
    let served = Served::start_at(
        fake.clone(),
        &stub().display().to_string(),
        true,
        None,
        &home,
    )
    .await;
    let (status, body) = served
        .delete("/api/v1/workspaces/alpha?claudeData=remove")
        .await;
    std::fs::set_permissions(&locked, std::fs::Permissions::from_mode(0o755)).unwrap();
    if !holds {
        assert_eq!(status, 200, "{}", String::from_utf8_lossy(&body));
        return;
    }
    // The container and git's volume went before the data, and the answer says so (§6.6).
    assert_eq!(status, 500, "{}", String::from_utf8_lossy(&body));
    let answer: serde_json::Value = serde_json::from_slice(&body).unwrap();
    let error = answer["error"].as_str().unwrap_or_default();
    assert!(
        error.starts_with("the container of 'alpha' is removed, its data of Claude Code not: "),
        "{answer}"
    );
    assert_eq!(answer["removed"], "alpha", "{answer}");
    assert_eq!(answer["container"], "id-alpha", "{answer}");
    assert_eq!(
        answer["gitVolume"]["removed"], "brood-git-alpha",
        "{answer}"
    );
    assert!(data.join("alpha/projects/t.jsonl").exists());
}

#[tokio::test]
async fn the_folders_of_claude_codes_data_are_listed_and_one_whose_workspace_is_gone_removed() {
    //! Verifies: OPS-claude-data-kept-per-workspace
    let (home, data, fake) = kept_data("list", &["alpha", "beta"], &["beta"]);
    // The volume of a Workspace without Claude Code's login counts with its folder (§8, §11).
    fake.sizes
        .lock()
        .unwrap()
        .insert("brood-claude-alpha".into(), 5);
    // A volume whose folder is gone is listed by its label, and removed by its name; beta's own
    // goes with its folder (§3, §11).
    for name in ["gone", "beta"] {
        fake.volumes.lock().unwrap().push(brood_core::VolumeEntry {
            name: format!("brood-claude-{name}"),
            driver: "local".into(),
            scope: "local".into(),
            mountpoint: String::new(),
            created: String::new(),
            labels: HashMap::from([("brood.source".into(), format!("/src/{name}"))]),
        });
    }
    let served = Served::start_at(
        fake.clone(),
        &stub().display().to_string(),
        true,
        None,
        &home,
    )
    .await;
    let bearer = served.bearer();
    let listed = |size: bool| {
        let path = match size {
            true => "/api/v1/claude-data?size=true",
            false => "/api/v1/claude-data",
        };
        let served = &served;
        let bearer = bearer.clone();
        async move {
            let (status, _, body) = served.get(path, &[("Authorization", &bearer)]).await;
            assert_eq!(status, 200, "{}", String::from_utf8_lossy(&body));
            serde_json::from_slice::<serde_json::Value>(&body).unwrap()
        }
    };
    // Without `size`, nothing is measured.
    let answer = listed(false).await;
    let folders = answer["folders"].as_array().unwrap();
    assert_eq!(folders.len(), 3, "{answer}");
    assert_eq!(folders[0]["name"], "alpha");
    assert_eq!(folders[0]["workspace"], "alpha");
    assert_eq!(folders[1]["workspace"], serde_json::Value::Null);
    assert_eq!(folders[1]["source"], "/src/beta");
    assert_eq!(folders[2]["name"], "gone");
    assert_eq!(folders[2]["source"], "/src/gone");
    assert_eq!(folders[2]["volume"], "brood-claude-gone");
    assert_eq!(folders[2]["folder"], serde_json::Value::Null);
    assert!(folders.iter().all(|f| f["size"].is_null()), "{answer}");
    let answer = listed(true).await;
    assert_eq!(answer["folders"][0]["size"], 15, "{answer}");
    // One whose Workspace exists is refused; one whose Workspace is gone goes with its record.
    let (status, _) = served.delete("/api/v1/claude-data/alpha").await;
    assert_eq!(status, 409);
    assert!(data.join("alpha").exists());
    let (status, _) = served.delete("/api/v1/claude-data/beta").await;
    assert_eq!(status, 200);
    assert!(!data.join("beta").exists() && !data.join("beta.brood-source").exists());
    // Its volume goes with it; the held one's stays (§8, §11).
    assert_eq!(
        *fake.changes.lock().unwrap(),
        ["remove volume brood-claude-beta"]
    );
    let (status, _) = served.delete("/api/v1/claude-data/beta").await;
    assert_eq!(status, 404);
    let (status, body) = served.delete("/api/v1/claude-data/gone").await;
    assert_eq!(status, 200, "{}", String::from_utf8_lossy(&body));
    let answer: serde_json::Value = serde_json::from_slice(&body).unwrap();
    assert_eq!(answer["folder"], serde_json::Value::Null, "{answer}");
    assert_eq!(answer["volume"], "brood-claude-gone", "{answer}");
    // A folder that cannot be removed is no missing one: the answer says it failed.
    use std::os::unix::fs::PermissionsExt;
    let locked = data.join("gamma/projects");
    std::fs::create_dir_all(&locked).unwrap();
    std::fs::write(locked.join("t.jsonl"), "0").unwrap();
    std::fs::write(data.join("gamma.brood-source"), "/src/gamma\n").unwrap();
    std::fs::set_permissions(&locked, std::fs::Permissions::from_mode(0o555)).unwrap();
    // Where the test runs as root, the mode does not hold, and nothing fails.
    let holds = std::fs::write(locked.join("probe"), "").is_err();
    let (status, body) = served.delete("/api/v1/claude-data/gamma").await;
    std::fs::set_permissions(&locked, std::fs::Permissions::from_mode(0o755)).unwrap();
    let expected = if holds { 500 } else { 200 };
    assert_eq!(status, expected, "{}", String::from_utf8_lossy(&body));
}

#[tokio::test]
async fn a_start_asks_for_no_install_of_claude_code_where_the_api_runs_another_program() {
    //! Verifies: ARC-start-removal-steps-shared
    // A home of its own, whose settings leave `start.claude` at its built-in `true`.
    let home = scratch().join("home-other-program");
    std::fs::create_dir_all(&home).unwrap();
    let served = Served::start_at(
        Fake::default(),
        &stub().display().to_string(),
        false,
        None,
        &home,
    )
    .await;
    let source = scratch().join("src").join("other-program");
    std::fs::create_dir_all(&source).unwrap();
    std::fs::write(
        source.join(".devcontainer.json"),
        r#"{ "image": "debian" }"#,
    )
    .unwrap();
    let request = serde_json::json!({ "source": source.display().to_string() });
    let (phases, done) = start_over(&served, request).await;
    assert_eq!(done["done"]["claude"]["state"], "skipped", "{done}");
    assert!(
        !phases
            .iter()
            .any(|p| p == "loading-claude" || p == "installing-claude"),
        "{phases:?}"
    );
}
