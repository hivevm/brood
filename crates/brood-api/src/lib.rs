//! The local HTTP and WebSocket API of `brood serve`, and the web UI as one client of it
//! (API-ui-through-local-http-api). Every endpoint and stream is described in `docs/API.md`.
//!
//! The server listens on the loopback address alone, and every request carries the token of
//! this start, by a query parameter, a cookie, or an `Authorization` header. A request without
//! it, or from a foreign `Origin`, is refused with 401 before anything else happens.

pub mod after_start;
pub mod lines;
pub mod run;
mod settings;
pub mod telemetry;
pub mod usage;

mod containers;
mod conversations;
mod disks;
mod engine;
mod host_display;
mod host_folders;
mod lifecycle;
mod logins;
mod storage;
mod volumes_networks;

use std::net::{Ipv4Addr, SocketAddr};
use std::sync::Arc;
use std::time::Duration;

use axum::Router;
use axum::extract::ws::{Message, WebSocket, WebSocketUpgrade};
use axum::extract::{DefaultBodyLimit, Path, Query, Request, State};
use axum::http::{HeaderValue, StatusCode, header};
use axum::middleware::{self, Next};
use axum::response::{IntoResponse, Response};
use axum::routing::{delete, get, post};
use brood_client::{Connection, EntryKind, Event, ProcessEvent, Size, forward};
use brood_core::profiles::Logins;
use brood_core::workspace::{self, Workspace};
use brood_core::{Backend, Servers, open_tunnel};
use serde::{Deserialize, Serialize};
use tokio::net::TcpListener;

/// How often the stream of the Workspaces asks the engine for their state.
const POLL: Duration = Duration::from_secs(1);

/// The `$TERM` of a terminal in the web UI, which xterm.js emulates.
const TERM: &str = "xterm-256color";
/// The name of the cookie that carries the token after the first page, followed by the port: a
/// browser scopes cookies by host alone, and two servers on one host must not overwrite each
/// other's.
const COOKIE: &str = "brood_token_";

/// The files of the web UI, embedded in the binary (§6).
const FILES: &[(&str, &str, &[u8])] = &[
    (
        "/",
        "text/html; charset=utf-8",
        include_bytes!("../web/index.html"),
    ),
    (
        "/app.js",
        "text/javascript; charset=utf-8",
        include_bytes!("../web/app.js"),
    ),
    (
        "/markdown.js",
        "text/javascript; charset=utf-8",
        include_bytes!("../web/markdown.js"),
    ),
    (
        "/claude.js",
        "text/javascript; charset=utf-8",
        include_bytes!("../web/claude.js"),
    ),
    (
        "/conversations.js",
        "text/javascript; charset=utf-8",
        include_bytes!("../web/conversations.js"),
    ),
    (
        "/tools.js",
        "text/javascript; charset=utf-8",
        include_bytes!("../web/tools.js"),
    ),
    (
        "/pick.js",
        "text/javascript; charset=utf-8",
        include_bytes!("../web/pick.js"),
    ),
    (
        "/settings.js",
        "text/javascript; charset=utf-8",
        include_bytes!("../web/settings.js"),
    ),
    (
        "/style.css",
        "text/css; charset=utf-8",
        include_bytes!("../web/style.css"),
    ),
    (
        "/icon.svg",
        "image/svg+xml",
        include_bytes!("../web/icon.svg"),
    ),
    (
        "/vendor/xterm.mjs",
        "text/javascript; charset=utf-8",
        include_bytes!("../web/vendor/xterm.mjs"),
    ),
    (
        "/vendor/xterm.css",
        "text/css; charset=utf-8",
        include_bytes!("../web/vendor/xterm.css"),
    ),
    (
        "/vendor/addon-fit.mjs",
        "text/javascript; charset=utf-8",
        include_bytes!("../web/vendor/addon-fit.mjs"),
    ),
    (
        "/vendor/hanken-grotesk-latin-wght-normal.woff2",
        "font/woff2",
        include_bytes!("../web/vendor/hanken-grotesk-latin-wght-normal.woff2"),
    ),
    (
        "/vendor/hanken-grotesk-latin-wght-italic.woff2",
        "font/woff2",
        include_bytes!("../web/vendor/hanken-grotesk-latin-wght-italic.woff2"),
    ),
    (
        "/vendor/hanken-grotesk-latin-ext-wght-normal.woff2",
        "font/woff2",
        include_bytes!("../web/vendor/hanken-grotesk-latin-ext-wght-normal.woff2"),
    ),
    (
        "/vendor/hanken-grotesk-latin-ext-wght-italic.woff2",
        "font/woff2",
        include_bytes!("../web/vendor/hanken-grotesk-latin-ext-wght-italic.woff2"),
    ),
];

/// The variables of the host, as `${localEnv:...}` and the logins read them.
pub type Env = Arc<dyn Fn(&str) -> Option<String> + Send + Sync>;

/// How a server runs, beside its listener and Backend.
#[derive(Clone)]
pub struct Settings {
    /// Where the Brood Server binaries are taken from.
    pub servers: Servers,
    /// The token of this start (§5).
    pub token: String,
    /// The host's variables; the process's own by default.
    pub env: Env,
    /// The program that runs Claude Code in a Workspace; `claude` by default.
    pub claude: String,
    /// The folder of Claude Code's configuration in a Workspace; `None` for the one its user has.
    pub claude_folder: Option<String>,
    /// The user that owns a clone into a host folder, as `uid:gid`.
    pub host_user: String,
    /// The process id of the brood daemon that runs, where one does (API-workspace-usage §5).
    pub daemon_pid: DaemonPid,
    /// The export to a collector, which follows the settings `telemetry.*`
    /// (API-settings-hold-without-restart §9, OPS-telemetry-to-one-collector §3).
    pub telemetry: Arc<telemetry::Telemetry>,
    /// The collector `brood serve --otlp` names, which holds whatever the settings say
    /// (OPS-telemetry-to-one-collector §1, §8).
    pub otlp: Option<String>,
    /// Opens the host's browser, for a launch's `serverReadyAction` and its `url`
    /// (API-vscode-runs-with-aliases §4, §5).
    pub opener: brood_core::opener::Opener,
    /// How long a Brood Server may take to name its Sessions before a stop or a removal is
    /// refused; `brood_client::LIST_WAIT` but in tests.
    pub list_wait: std::time::Duration,
}

/// Asks for the process id of the brood daemon that runs; `None` where none answers.
pub type DaemonPid =
    Arc<dyn Fn() -> std::pin::Pin<Box<dyn Future<Output = Option<u32>> + Send>> + Send + Sync>;

impl Settings {
    /// The settings of a server that reads the process's own environment.
    pub fn new(servers: Servers, token: String) -> Self {
        Self {
            servers,
            token,
            env: Arc::new(|name| std::env::var(name).ok()),
            claude: "claude".into(),
            claude_folder: None,
            host_user: brood_core::git::host_user(),
            daemon_pid: Arc::new(|| Box::pin(async { None })),
            telemetry: Arc::default(),
            otlp: None,
            opener: brood_core::opener::host(),
            list_wait: brood_client::LIST_WAIT,
        }
    }
}

/// The largest file `GET .../file` sends: each one uploaded, such as a screenshot.
pub const MAX_FILE: usize = MAX_UPLOAD;
/// The most of each output stream `POST .../claude` keeps; the rest is dropped.
pub const MAX_OUTPUT: usize = 4 * 1024 * 1024;
/// The largest file `POST .../uploads` takes.
pub const MAX_UPLOAD: usize = 20 * 1024 * 1024;
/// The folder, under the Workspace's own, that `POST .../uploads` writes into.
pub const UPLOADS: &str = ".brood/uploads";

/// What every handler shares.
struct Shared<B> {
    backend: B,
    servers: Servers,
    token: String,
    env: Env,
    claude: String,
    claude_folder: Option<String>,
    host_user: String,
    daemon_pid: DaemonPid,
    telemetry: Arc<telemetry::Telemetry>,
    otlp: Option<String>,
    opener: brood_core::opener::Opener,
    list_wait: std::time::Duration,
    /// The origins a browser sends from the server's own pages.
    origins: [String; 2],
    /// The `Host` headers a request to this server sends; a rebound name sends another.
    hosts: [String; 2],
    /// The name of this server's cookie.
    cookie: String,
    /// The forwards the daemon holds, as `serve` last read them, by Workspace
    /// (API-forwards-held-by-one-daemon §11).
    forwards: std::sync::Mutex<Forwards>,
    /// The folders whose file system is being read (API-engine-capacity-shown §7).
    disk_reads: disks::Reads,
}

/// A new token of 128 random bits, as 32 hexadecimal digits (§5).
pub fn new_token() -> std::io::Result<String> {
    use std::io::Read;
    let mut bytes = [0u8; 16];
    std::fs::File::open("/dev/urandom")?.read_exact(&mut bytes)?;
    Ok(bytes.iter().map(|b| format!("{b:02x}")).collect())
}

/// Listens on the loopback address alone, on `port`, or on one the system picks where it is 0
/// (§4).
pub async fn bind(port: u16) -> std::io::Result<TcpListener> {
    TcpListener::bind(SocketAddr::from((Ipv4Addr::LOCALHOST, port))).await
}

/// The URL of the web UI on `listener`, with the token.
pub fn url(listener: &TcpListener, token: &str) -> std::io::Result<String> {
    Ok(format!("http://{}/?token={token}", listener.local_addr()?))
}

/// Where `serve` shows the forwards from, the `brood daemon`'s: each call returns them, or `None`
/// where no daemon answers.
pub type ForwardSource =
    Box<dyn Fn() -> std::pin::Pin<Box<dyn Future<Output = Option<Forwards>> + Send>> + Send + Sync>;

/// Serves the API and the web UI on `listener` until the process ends, reaching Workspaces
/// through `backend` and placing the Brood Server from `servers`. It shows the forwards
/// `source` gives, asked once a second, and none while it gives none. It holds no forward itself:
/// the daemon alone does (API-forwards-held-by-one-daemon §9, §11).
pub async fn serve<B: Backend + 'static>(
    listener: TcpListener,
    backend: B,
    settings: Settings,
    source: ForwardSource,
) -> std::io::Result<()> {
    let (app, shared) = router_with(&listener, backend, settings)?;
    tokio::spawn(count_for_export(shared.clone()));
    tokio::spawn(follow_for_export(shared.clone(), now()));
    tokio::spawn(follow_the_setting(shared.clone()));
    tokio::spawn(async move {
        loop {
            *shared.forwards.lock().unwrap() = source().await.unwrap_or_default();
            tokio::time::sleep(POLL).await;
        }
    });
    axum::serve(listener, app).await
}

/// A span for each request of the API: its method, its route, and its status
/// (OPS-telemetry-to-one-collector §7).
async fn traced<B: Backend>(
    State(shared): State<Arc<Shared<B>>>,
    request: axum::extract::Request,
    next: middleware::Next,
) -> Response {
    let method = request.method().to_string();
    // The route as the router matched it, never the path with its values or the query.
    let route = request
        .extensions()
        .get::<axum::extract::MatchedPath>()
        .map_or_else(String::new, |p| p.as_str().to_string());
    let span = shared.telemetry.span(
        format!("{method} {route}"),
        opentelemetry::trace::SpanKind::Server,
        vec![
            opentelemetry::KeyValue::new("http.request.method", method),
            opentelemetry::KeyValue::new("http.route", route),
        ],
    );
    let response = next.run(request).await;
    if let Some(span) = span {
        let status = response.status();
        span.set(opentelemetry::KeyValue::new(
            "http.response.status_code",
            i64::from(status.as_u16()),
        ));
        if status.is_server_error() {
            span.fail(status.to_string());
        }
    }
    response
}

/// Reads each running Workspace's count, and Brood's own processes, for the export of the metrics
/// (OPS-telemetry-to-one-collector §5). It reads them at least every 10 seconds, so that an
/// export reads counts no older than that.
async fn count_for_export<B: Backend>(shared: Arc<Shared<B>>) {
    let telemetry = &shared.telemetry;
    loop {
        if !telemetry.counts_wanted() {
            tokio::time::sleep(EXPORT_POLL).await;
            continue;
        }
        let mut counts = telemetry::Counts::default();
        if let Ok(all) = usage::of_all(&shared.backend).await {
            counts.workspaces = all
                .into_iter()
                .filter_map(|(w, counted)| Some((w.name, w.container, counted.ok()?)))
                .collect();
        }
        counts
            .processes
            .extend(usage::process(std::process::id()).map(|p| ("serve", p)));
        if let Some(pid) = (shared.daemon_pid)().await {
            counts
                .processes
                .extend(usage::process(pid).map(|p| ("daemon", p)));
        }
        telemetry.set_counts(counts);
        let every = telemetry.interval().unwrap_or(EXPORT_POLL);
        tokio::time::sleep(every.min(std::time::Duration::from_secs(10))).await;
    }
}

/// Exports as the settings `telemetry.*` say, from a few seconds after each change of them, by
/// whomever. `--otlp` and the variables of the collector win over them as at the start. A file
/// with a fault, or a collector no exporter can be built for, leaves the export as it is
/// (API-settings-hold-without-restart §9, OPS-telemetry-to-one-collector §3).
async fn follow_the_setting<B: Backend + 'static>(shared: Arc<Shared<B>>) {
    loop {
        tokio::time::sleep(EXPORT_POLL).await;
        let followed = shared.clone();
        // The client of gRPC is built within the runtime, whose connections it runs on.
        let runtime = tokio::runtime::Handle::current();
        let _ = tokio::task::spawn_blocking(move || {
            let _inside = runtime.enter();
            let env = |name: &str| (followed.env)(name);
            let Ok(kept) = brood_core::settings::Kept::read(&env) else {
                return;
            };
            let flag = followed.otlp.as_deref();
            if let Ok(collector) = telemetry::collector(&kept, flag, &env) {
                let _ = followed.telemetry.turn(collector);
            }
        })
        .await;
    }
}

/// How often `brood serve` looks for Workspaces and Sessions to follow for the export.
const EXPORT_POLL: std::time::Duration = std::time::Duration::from_secs(2);
/// The longest wait before a tunnel that failed is opened again for the export.
const EXPORT_BACKOFF: std::time::Duration = std::time::Duration::from_secs(60);

/// The seconds since the Unix epoch.
fn now() -> u64 {
    telemetry::seconds(std::time::SystemTime::now())
}

/// Follows each running Workspace for the export, one task each, from when it is found running
/// (OPS-telemetry-to-one-collector §6). `since` is the start of `brood serve`, in seconds
/// since the Unix epoch. While no logs are sent, it follows none, and then goes on from when the
/// last were sent (API-settings-hold-without-restart §9).
async fn follow_for_export<B: Backend + 'static>(shared: Arc<Shared<B>>, since: u64) {
    loop {
        let quiet = shared.telemetry.quiet();
        if shared.telemetry.logs_wanted() {
            follow_until_quiet(&shared, quiet, since).await;
        }
        tokio::time::sleep(EXPORT_POLL).await;
    }
}

/// Follows them until the logs are not sent for a while, also one shorter than a look at it:
/// what the followers read then is lost, so others begin anew. `quiet` is the last such time, from
/// which the logs go on. Lines read before a short one is noticed can arrive twice, so that none is
/// lost. The Sessions count from `since`: one that runs on and was not found before is sent too.
async fn follow_until_quiet<B: Backend + 'static>(
    shared: &Arc<Shared<B>>,
    quiet: telemetry::Quiet,
    since: u64,
) {
    let followed: Arc<std::sync::Mutex<std::collections::HashSet<String>>> = Arc::default();
    // Dropped at the end, which ends each task.
    let mut following = tokio::task::JoinSet::new();
    while shared.telemetry.quiet() == quiet {
        if let Ok(all) = workspace::list(&shared.backend).await {
            for w in all.into_iter().filter(|w| w.state == "running") {
                if followed.lock().unwrap().insert(w.container.clone()) {
                    following.spawn(follow_workspace(
                        shared.clone(),
                        shared.telemetry.clone(),
                        followed.clone(),
                        w,
                        quiet.since.unwrap_or(since),
                        since,
                    ));
                }
            }
        }
        while following.try_join_next().is_some() {}
        tokio::time::sleep(EXPORT_POLL).await;
    }
}

/// Follows the Workspace `w` while it runs: its log, from `from` and then from where a stream
/// ended, and its process Sessions that started at `since` or later. A stop that ends the log, or an engine that cut it, resumes
/// it once the container runs again; once it no longer runs, the task ends.
async fn follow_workspace<B: Backend + 'static>(
    shared: Arc<Shared<B>>,
    telemetry: Arc<telemetry::Telemetry>,
    followed: Arc<std::sync::Mutex<std::collections::HashSet<String>>>,
    w: workspace::Workspace,
    mut from: u64,
    since: u64,
) {
    // Ends with this task, also where that is ended from outside.
    let mut sessions = tokio::task::JoinSet::new();
    sessions.spawn(follow_sessions(
        shared.clone(),
        telemetry.clone(),
        w.clone(),
        since,
    ));
    loop {
        follow_log(&shared, &telemetry, &w, from).await;
        from = now();
        tokio::time::sleep(EXPORT_POLL).await;
        let running = workspace::list(&shared.backend).await.map(|all| {
            all.iter()
                .any(|x| x.container == w.container && x.state == "running")
        });
        if matches!(running, Ok(false)) {
            break;
        }
    }
    sessions.abort_all();
    telemetry.forget(&w.container);
    followed.lock().unwrap().remove(&w.container);
}

/// Sends each line of the engine's log of the Workspace `w` from `since`, until its stream ends.
async fn follow_log<B: Backend>(
    shared: &Shared<B>,
    telemetry: &telemetry::Telemetry,
    w: &workspace::Workspace,
    since: u64,
) {
    use futures_util::StreamExt;
    let Ok(mut parts) = shared
        .backend
        .follow_logs(&w.container, i64::try_from(since).unwrap_or(0))
        .await
    else {
        return;
    };
    let mut lines = lines::Lines::default();
    let send = |line: String, error: bool| {
        let stream = if error { "stderr" } else { "stdout" };
        telemetry.log(
            None,
            &line,
            vec![
                ("brood.workspace.name", w.name.clone().into()),
                ("container.id", w.container.clone().into()),
                ("log.iostream", stream.into()),
            ],
        );
    };
    while let Some(Ok(part)) = parts.next().await {
        let (bytes, error) = match &part {
            brood_core::LogPart::Stdout(bytes) => (bytes, false),
            brood_core::LogPart::Stderr(bytes) => (bytes, true),
        };
        for line in lines.push(bytes, error) {
            send(line, error);
        }
    }
    for (line, error) in lines.rest() {
        send(line, error);
    }
}

/// Watches each process Session of the Workspace `w` that started while `brood serve` runs and
/// is found running, every 2 seconds, and sends its output. A tunnel that fails is opened again
/// after a wait that doubles up to a minute. The Sessions of the server it reached are
/// forgotten, since a server started again numbers its Sessions anew.
async fn follow_sessions<B: Backend>(
    shared: Arc<Shared<B>>,
    telemetry: Arc<telemetry::Telemetry>,
    w: workspace::Workspace,
    since: u64,
) {
    let mut connection = None;
    let mut wait = EXPORT_POLL;
    loop {
        if connection.is_none() {
            match connection_to(&shared, &w.container).await {
                Ok((opened, _)) => {
                    connection = Some(opened);
                    wait = EXPORT_POLL;
                }
                Err(_) => wait = (wait * 2).min(EXPORT_BACKOFF),
            }
        }
        if let Some(open) = connection.as_mut() {
            match open.sessions().await {
                Ok(sessions) => {
                    for info in sessions {
                        if info.kind != "process" || info.started < since || info.exit.is_some() {
                            continue;
                        }
                        let Some(claim) = Claim::of(&telemetry, &w.container, info.id) else {
                            continue;
                        };
                        if let Ok(process) = open.watch_process(info.id).await {
                            tokio::spawn(send_process(claim, w.clone(), process));
                        }
                    }
                }
                Err(_) => {
                    connection = None;
                    telemetry.forget(&w.container);
                }
            }
        }
        tokio::time::sleep(wait).await;
    }
}

/// A process Session claimed for the export, released when this goes, also where the task that
/// holds it is ended from outside.
struct Claim {
    telemetry: Arc<telemetry::Telemetry>,
    container: String,
    id: u64,
}

impl Claim {
    /// `None` where it is claimed already.
    fn of(telemetry: &Arc<telemetry::Telemetry>, container: &str, id: u64) -> Option<Self> {
        telemetry.claim(container, id).then(|| Self {
            telemetry: telemetry.clone(),
            container: container.to_string(),
            id,
        })
    }
}

impl Drop for Claim {
    fn drop(&mut self) {
        self.telemetry.release(&self.container, self.id);
    }
}

/// Sends each line `process` writes, and its exit, as records of the Session `claim` names in `w`.
async fn send_process(claim: Claim, w: workspace::Workspace, mut process: brood_client::Process) {
    let mut lines = SessionLines::new(&claim.telemetry, &w, claim.id);
    while let Ok(Some(event)) = process.next().await {
        if !lines.event(event) {
            break;
        }
    }
    lines.end();
}

/// The lines of a process Session's output, sent as records
/// (OPS-telemetry-to-one-collector §6).
struct SessionLines<'a> {
    telemetry: &'a telemetry::Telemetry,
    workspace: String,
    container: String,
    id: u64,
    lines: lines::Lines,
}

impl<'a> SessionLines<'a> {
    fn new(telemetry: &'a telemetry::Telemetry, w: &workspace::Workspace, id: u64) -> Self {
        Self {
            telemetry,
            workspace: w.name.clone(),
            container: w.container.clone(),
            id,
            lines: Default::default(),
        }
    }

    fn send(&self, line: &str, error: bool) {
        let stream = if error { "stderr" } else { "stdout" };
        self.telemetry
            .log(None, line, self.attributes(Some(stream)));
    }

    fn attributes(&self, stream: Option<&'static str>) -> Vec<(&'static str, telemetry::AnyValue)> {
        let mut attributes = vec![
            ("brood.workspace.name", self.workspace.clone().into()),
            ("container.id", self.container.clone().into()),
            ("brood.session.id", (self.id as i64).into()),
        ];
        if let Some(stream) = stream {
            attributes.push(("log.iostream", stream.into()));
        }
        attributes
    }

    /// Sends the lines `event` completes; `false` once it was the last.
    fn event(&mut self, event: ProcessEvent) -> bool {
        match event {
            ProcessEvent::Stdout(data) => {
                self.output(&data, false);
                true
            }
            ProcessEvent::Stderr(data) => {
                self.output(&data, true);
                true
            }
            ProcessEvent::Exit(status) => {
                self.end();
                let mut attributes = self.attributes(None);
                attributes.push(("process.exit.code", i64::from(status.code).into()));
                if status.signal != 0 {
                    attributes.push(("brood.exit.signal", i64::from(status.signal).into()));
                }
                self.telemetry.log(
                    Some(telemetry::Severity::Info),
                    &format!("Session {} ended with {}", self.id, status.code),
                    attributes,
                );
                self.telemetry.release(&self.container, self.id);
                false
            }
            ProcessEvent::TakenOver => false,
        }
    }

    fn output(&mut self, data: &[u8], error: bool) {
        for line in self.lines.push(data, error) {
            self.send(&line, error);
        }
    }

    /// Sends what is left of a line.
    fn end(&mut self) {
        for (line, error) in self.lines.rest() {
            self.send(&line, error);
        }
    }
}

/// The routes of the API and the web UI, behind the check of token and origin.
pub fn router<B: Backend + 'static>(
    listener: &TcpListener,
    backend: B,
    settings: Settings,
) -> std::io::Result<Router> {
    router_with(listener, backend, settings).map(|(app, _)| app)
}

fn router_with<B: Backend + 'static>(
    listener: &TcpListener,
    backend: B,
    settings: Settings,
) -> std::io::Result<(Router, Arc<Shared<B>>)> {
    let port = listener.local_addr()?.port();
    let shared = Arc::new(Shared {
        backend,
        servers: settings.servers,
        token: settings.token,
        env: settings.env,
        claude: settings.claude,
        claude_folder: settings.claude_folder,
        host_user: settings.host_user,
        daemon_pid: settings.daemon_pid,
        telemetry: settings.telemetry,
        otlp: settings.otlp,
        opener: settings.opener,
        list_wait: settings.list_wait,
        origins: [
            format!("http://127.0.0.1:{port}"),
            format!("http://localhost:{port}"),
        ],
        hosts: [format!("127.0.0.1:{port}"), format!("localhost:{port}")],
        cookie: format!("{COOKIE}{port}"),
        forwards: Default::default(),
        disk_reads: Default::default(),
    });
    let mut app = Router::new()
        .route("/api/v1/workspaces", get(list::<B>))
        .route("/api/v1/events", get(events::<B>))
        .route("/api/v1/workspaces/{name}/terminal", get(terminal::<B>))
        .route("/api/v1/workspaces/{name}", delete(remove::<B>))
        .route("/api/v1/workspaces/{name}/stop", post(stop::<B>))
        .route("/api/v1/workspaces/{name}/rebuild", post(rebuild::<B>))
        .route("/api/v1/workspaces/{name}/sessions", get(sessions::<B>))
        .route(
            "/api/v1/workspaces/{name}/sessions/{id}/kill",
            post(kill::<B>),
        )
        .route("/api/v1/workspaces/{name}/process", get(process::<B>))
        .route("/api/v1/start", get(start::<B>))
        .route("/api/v1/engine", get(engine::offers::<B>))
        .route(
            "/api/v1/settings",
            get(settings::list::<B>).patch(settings::change::<B>),
        )
        .route("/api/v1/telemetry", get(settings::telemetry::<B>))
        .route(
            "/api/v1/logins",
            get(logins::list::<B>).post(logins::make::<B>),
        )
        .route("/api/v1/usual-logins", get(logins::usual::<B>))
        .route("/api/v1/logins/{name}", delete(logins::remove::<B>))
        .route("/api/v1/host/disks", get(disks::list::<B>))
        .route("/api/v1/host/display", get(host_display::offered::<B>))
        .route("/api/v1/host/folders", get(host_folders::list::<B>))
        .route("/api/v1/workspaces/{name}/claude", post(claude::<B>))
        .route(
            "/api/v1/workspaces/{name}/conversations",
            get(conversations::list::<B>),
        )
        .route(
            "/api/v1/workspaces/{name}/conversations/{id}",
            get(conversations::read::<B>),
        )
        .route("/api/v1/workspaces/{name}/files", get(files::<B>))
        .route("/api/v1/workspaces/{name}/file", get(read_file::<B>))
        .route(
            "/api/v1/workspaces/{name}/uploads",
            post(upload::<B>).layer(DefaultBodyLimit::max(MAX_UPLOAD)),
        )
        .route(
            "/api/v1/workspaces/{name}/run",
            get(runnables::<B>).post(run_one::<B>),
        )
        .route("/api/v1/usage", get(usage_of_all::<B>))
        .route("/api/v1/usage/brood", get(usage_of_brood::<B>))
        .route("/api/v1/workspaces/{name}/usage", get(usage_of_one::<B>))
        .route(
            "/api/v1/workspaces/{name}/storage",
            get(storage::workspace::<B>),
        )
        .route(
            "/api/v1/containers/{id}/storage",
            get(storage::container::<B>),
        )
        .route("/api/v1/containers", get(containers::stream::<B>))
        .route("/api/v1/containers/{id}/logs", get(containers::logs::<B>))
        .route("/api/v1/containers/{id}", delete(containers::remove::<B>))
        .route(
            "/api/v1/containers/{id}/start",
            post(containers::start::<B>),
        )
        .route("/api/v1/containers/{id}/stop", post(containers::stop::<B>))
        .route("/api/v1/volumes", get(volumes_networks::volumes::<B>))
        .route("/api/v1/networks", get(volumes_networks::networks::<B>));
    for (path, kind, body) in FILES {
        app = app.route(path, get(move || async move { file(kind, body) }));
    }
    let app = app
        .route_layer(middleware::from_fn_with_state(shared.clone(), traced::<B>))
        .layer(middleware::from_fn_with_state(shared.clone(), guard::<B>))
        .with_state(shared.clone());
    Ok((app, shared))
}

fn file(kind: &'static str, body: &'static [u8]) -> Response {
    (
        [
            (header::CONTENT_TYPE, kind),
            (header::CACHE_CONTROL, "no-store"),
        ],
        body,
    )
        .into_response()
}

/// The token a request carries: the query parameter `token`, the cookie named `cookie`, or a
/// bearer token.
fn token_of(request: &Request, cookie: &str) -> Option<String> {
    let from_query = request.uri().query().and_then(|q| {
        q.split('&')
            .find_map(|pair| pair.strip_prefix("token="))
            .map(String::from)
    });
    let headers = request.headers();
    let from_cookie = headers
        .get_all(header::COOKIE)
        .iter()
        .filter_map(|v| v.to_str().ok())
        .flat_map(|v| v.split(';'))
        .find_map(|c| {
            c.trim()
                .strip_prefix(&format!("{cookie}="))
                .map(String::from)
        });
    let from_header = headers
        .get(header::AUTHORIZATION)
        .and_then(|v| v.to_str().ok())
        .and_then(|v| v.strip_prefix("Bearer "))
        .map(String::from);
    from_query.or(from_cookie).or(from_header)
}

/// Compares in time independent of where the two differ.
fn same(a: &str, b: &str) -> bool {
    a.len() == b.len() && a.bytes().zip(b.bytes()).fold(0u8, |d, (x, y)| d | (x ^ y)) == 0
}

/// Refuses, with 401, a request without the token, from a foreign origin, or to a foreign host
/// (§5). The first page opened with the token in its URL sets the cookie that the page's own
/// requests carry. No response may be framed by another page, nor name its URL to another.
async fn guard<B: Backend>(
    State(shared): State<Arc<Shared<B>>>,
    request: Request,
    next: Next,
) -> Response {
    let headers = request.headers();
    let foreign_origin = headers.get(header::ORIGIN).is_some_and(|o| {
        !shared
            .origins
            .iter()
            .any(|own| o.as_bytes() == own.as_bytes())
    });
    let foreign_host = !headers.get(header::HOST).is_some_and(|h| {
        shared
            .hosts
            .iter()
            .any(|own| h.as_bytes() == own.as_bytes())
    });
    let token = token_of(&request, &shared.cookie);
    let mut response = if foreign_origin
        || foreign_host
        || !token.as_deref().is_some_and(|t| same(t, &shared.token))
    {
        error(
            StatusCode::UNAUTHORIZED,
            "the token is missing or wrong, or the request comes from another site",
        )
    } else {
        let set_cookie = request.uri().path() == "/";
        let mut response = next.run(request).await;
        if set_cookie
            && let Ok(cookie) = HeaderValue::from_str(&format!(
                "{}={}; HttpOnly; SameSite=Strict; Path=/",
                shared.cookie, shared.token
            ))
        {
            response.headers_mut().append(header::SET_COOKIE, cookie);
        }
        response
    };
    let headers = response.headers_mut();
    headers.insert(
        header::CONTENT_SECURITY_POLICY,
        HeaderValue::from_static("frame-ancestors 'none'"),
    );
    headers.insert(header::X_FRAME_OPTIONS, HeaderValue::from_static("DENY"));
    headers.insert(
        header::REFERRER_POLICY,
        HeaderValue::from_static("no-referrer"),
    );
    response
}

/// A Workspace as the API shows it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct WorkspaceView {
    pub name: String,
    pub source: String,
    pub state: String,
    pub container: String,
    /// Whether its windows can open on the host's display (SEC-host-display-for-workspace §5).
    pub display: bool,
    /// The logins its container was created with, so that a client can create it anew with them.
    pub logins: Option<String>,
    /// The ports the daemon forwards for it, each with the error that keeps it closed.
    pub forwards: Vec<ForwardView>,
}

/// A forwarded port as the API shows it: the port in the Workspace, served on the host's
/// `127.0.0.1` at `host_port`, or kept closed by `error` (API-forwards-held-by-one-daemon §11).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, serde::Deserialize)]
pub struct ForwardView {
    pub port: u16,
    pub host_port: Option<u16>,
    pub label: Option<String>,
    pub protocol: Option<String>,
    /// Whether a process in the Workspace opened it, rather than its Definition naming it.
    pub found: bool,
    pub error: Option<String>,
    /// A port of the host's loopback the Workspace reaches as `localhost:<port>`, rather than a
    /// port of the Workspace the host reaches (SEC-host-ports-refuse-the-engine §5).
    #[serde(default, rename = "toHost", skip_serializing_if = "std::ops::Not::not")]
    pub to_host: bool,
}

impl From<forward::Forward> for ForwardView {
    fn from(f: forward::Forward) -> Self {
        Self {
            port: f.port,
            host_port: f.host_port,
            label: f.label,
            protocol: f.protocol,
            found: f.found,
            error: f.error,
            to_host: false,
        }
    }
}

impl From<Workspace> for WorkspaceView {
    fn from(w: Workspace) -> Self {
        Self {
            name: w.name,
            source: w.source,
            state: w.state,
            container: w.container,
            display: w.display,
            logins: w.logins,
            forwards: Vec::new(),
        }
    }
}

fn error(status: StatusCode, message: impl std::fmt::Display) -> Response {
    (
        status,
        axum::Json(serde_json::json!({ "error": message.to_string() })),
    )
        .into_response()
}

/// The body of a request, read whole. One that is refused, such as one past the limit of its route,
/// is answered as every other failure is, in JSON.
struct Body(axum::body::Bytes);

impl<S: Send + Sync> axum::extract::FromRequest<S> for Body {
    type Rejection = Response;

    async fn from_request(request: Request, state: &S) -> Result<Self, Response> {
        match axum::body::Bytes::from_request(request, state).await {
            Ok(body) => Ok(Body(body)),
            Err(refused) if refused.status() == StatusCode::PAYLOAD_TOO_LARGE => Err(error(
                StatusCode::PAYLOAD_TOO_LARGE,
                "the body is larger than this endpoint takes",
            )),
            Err(refused) => Err(error(refused.status(), refused.body_text())),
        }
    }
}

async fn workspaces<B: Backend>(shared: &Shared<B>) -> Result<Vec<WorkspaceView>, String> {
    let list = workspace::list(&shared.backend)
        .await
        .map_err(|e| e.to_string())?;
    let forwards = shared.forwards.lock().unwrap().clone();
    Ok(list
        .into_iter()
        .map(|w| {
            let held = forwards.get(&w.name).cloned().unwrap_or_default();
            WorkspaceView {
                forwards: held,
                ..w.into()
            }
        })
        .collect())
}

/// The forwards of each Workspace, by its name.
pub type Forwards = std::collections::HashMap<String, Vec<ForwardView>>;

/// The forwards of every running Workspace, held by `brood daemon`
/// (API-forwards-held-by-one-daemon §9).
pub struct Holder<B> {
    backend: B,
    servers: Servers,
    forwards: std::sync::Mutex<Forwards>,
    /// Opens the host's browser where a port's attributes ask
    /// (API-host-browser-opened-on-request §1, §2).
    opener: brood_core::opener::Opener,
    /// The ports whose browser opened, by container: once per port while the container runs,
    /// across the tunnels the holder opens to it.
    opened: std::sync::Mutex<std::collections::HashSet<(String, u16)>>,
}

impl<B: Backend + 'static> Holder<B> {
    pub fn new(backend: B, servers: Servers) -> Arc<Self> {
        Self::with_opener(backend, servers, brood_core::opener::host())
    }

    /// `new`, opening the browser through `opener`.
    pub fn with_opener(
        backend: B,
        servers: Servers,
        opener: brood_core::opener::Opener,
    ) -> Arc<Self> {
        Arc::new(Self {
            backend,
            servers,
            forwards: Default::default(),
            opener,
            opened: Default::default(),
        })
    }

    /// The forwards held now.
    pub fn forwards_now(&self) -> Forwards {
        self.forwards.lock().unwrap().clone()
    }

    /// Holds the forwards of the running Workspaces, found every few seconds, until it is
    /// dropped.
    pub async fn hold(self: Arc<Self>) {
        hold_forwards(self).await;
    }
}

/// Holds the forwards of each running Workspace while `brood daemon` runs, and closes a
/// Workspace's once it stops (API-forwards-held-by-one-daemon §9).
async fn hold_forwards<B: Backend + 'static>(shared: Arc<Holder<B>>) {
    // The task of each Workspace, aborted with this future, which closes its host ports.
    let mut held: std::collections::HashMap<String, AbortOnDrop> = Default::default();
    let mut tick = tokio::time::interval(POLL * 3);
    loop {
        tick.tick().await;
        let Ok(list) = workspace::list(&shared.backend).await else {
            continue;
        };
        let running: Vec<Workspace> = list.into_iter().filter(|w| w.state == "running").collect();
        held.retain(|name, task| {
            let keep = !task.0.is_finished() && running.iter().any(|w| &w.name == name);
            if !keep {
                shared.forwards.lock().unwrap().remove(name);
            }
            keep
        });
        for w in running {
            if held.contains_key(&w.name) {
                continue;
            }
            let task = tokio::spawn(hold_workspace(shared.clone(), w.clone()));
            held.insert(w.name, AbortOnDrop(task));
        }
    }
}

/// A task that is aborted when this drops.
struct AbortOnDrop(tokio::task::JoinHandle<()>);

impl Drop for AbortOnDrop {
    fn drop(&mut self) {
        self.0.abort();
    }
}

/// Holds the forwards of one running Workspace until its Exec Tunnel ends: the ports its
/// Definition names, and those its processes open (API-forwards-held-by-one-daemon §5, §9).
async fn hold_workspace<B: Backend + 'static>(shared: Arc<Holder<B>>, w: Workspace) {
    let Ok(info) = shared.backend.inspect(&w.container).await else {
        return;
    };
    let record = |views: Vec<ForwardView>| {
        shared
            .forwards
            .lock()
            .unwrap()
            .insert(w.name.clone(), views);
    };
    let app_ports = workspace::app_ports_of(&info.labels);
    // The ports `appPort` names are forwarded as `forwardPorts` are, a pair at its host port
    // (API-forwards-held-by-one-daemon §13).
    let mut named = info.forward_ports.clone();
    for pair in &app_ports {
        if !named.contains(&pair.container) {
            named.push(pair.container);
        }
    }
    // The host's ports the Workspace reaches (SEC-host-ports-refuse-the-engine §3), and the
    // collector's port of the telemetry, held alike (OPS-telemetry-to-one-collector §9).
    let mut reached = workspace::host_ports_of(&info.labels);
    if let Some(port) = workspace::collector_port_of(&info.labels)
        && !reached.contains(&port)
    {
        reached.push(port);
    }
    // A tunnel that fails, such as one placed while a start places the server too, is tried
    // again later, its error shown meanwhile.
    let connection = loop {
        let connection = match open_tunnel(&shared.backend, &w.container, &shared.servers).await {
            Ok(tunnel) => Connection::connect(tunnel).await.map_err(|e| e.to_string()),
            Err(e) => Err(e.to_string()),
        };
        match connection {
            Ok(connection) => break connection,
            Err(e) => {
                record(
                    named
                        .iter()
                        .map(|port| ForwardView {
                            port: *port,
                            host_port: None,
                            label: None,
                            protocol: None,
                            found: false,
                            error: Some(e.clone()),
                            to_host: false,
                        })
                        .collect(),
                );
                tokio::time::sleep(POLL * 5).await;
            }
        }
    };
    record(Vec::new());
    let attributes = info.ports_attributes.clone();
    let open_attributes = attributes.clone();
    let report = |notice: forward::Notice| {
        // Once per port while the container runs (API-host-browser-opened-on-request §2).
        if let forward::Notice::Opened { forward, .. } = &notice
            && let Some(url) = browser_url(&open_attributes, forward)
            && shared
                .opened
                .lock()
                .unwrap()
                .insert((w.container.clone(), forward.port))
            && let Err(e) = (shared.opener)(&url)
        {
            eprintln!("brood daemon: {}: {e}", w.name);
        }
        let mut forwards = shared.forwards.lock().unwrap();
        let views = forwards.entry(w.name.clone()).or_default();
        match notice {
            forward::Notice::Opened { forward, notify } => {
                if notify {
                    eprintln!(
                        "brood daemon: {}: {}",
                        w.name,
                        describe(&forward.clone().into())
                    );
                }
                views.retain(|v| {
                    v.to_host || v.port != forward.port || v.protocol != forward.protocol
                });
                views.push(forward.into());
                views.sort_by_key(|v| v.port);
            }
            forward::Notice::Closed { port, udp } => views.retain(|v| {
                v.to_host || v.port != port || (v.protocol.as_deref() == Some("udp")) != udp
            }),
            forward::Notice::Failed(e) => eprintln!("brood daemon: {}: {e}", w.name),
        }
    };
    let host_network = info.host_network;
    // The server's own listeners of `Listen` are passed by in `WatchPorts`, so that a port found
    // here at a host port's number is a process of the Workspace's, whose `Listen` failed
    // (SEC-host-ports-refuse-the-engine §1).
    let rule = move |port| {
        let mut rule = found_rule(&attributes, host_network, port);
        // A pair serves at its host port, or not at all; a port alone as `forwardPorts` does.
        if let Some(pair) = app_ports.iter().find(|p| p.container == port)
            && pair.host != pair.container
        {
            rule.host_port = Some(pair.host);
            rule.require_local_port = true;
        }
        rule
    };
    // The host's ports the Workspace reaches, held beside its forwards until the tunnel ends
    // (SEC-host-ports-refuse-the-engine §3). On the host's network they are the host's
    // already.
    let mut reaching = tokio::task::JoinSet::new();
    for port in reached {
        reaching.spawn(reach_host(
            shared.clone(),
            connection.clone_handle(),
            w.name.clone(),
            port,
            host_network,
        ));
    }
    let _ = forward::hold(&connection, &named, rule, POLL * 2, report).await;
    reaching.abort_all();
    shared.forwards.lock().unwrap().remove(&w.name);
}

/// Holds the host's `port` that the Workspace `name` reaches, and shows it beside the forwards,
/// with the error that keeps it closed; one that fails or ends is tried again a few seconds later
/// (SEC-host-ports-refuse-the-engine §2, §5). A port where the container engine answers
/// is refused and shown so, and refused again on each try (SEC-host-ports-refuse-the-engine §6).
async fn reach_host<B: Backend + 'static>(
    shared: Arc<Holder<B>>,
    connection: Connection,
    name: String,
    port: u16,
    host_network: bool,
) {
    let show = |error: Option<String>| {
        let mut forwards = shared.forwards.lock().unwrap();
        let views = forwards.entry(name.clone()).or_default();
        views.retain(|v| !(v.to_host && v.port == port));
        views.push(ForwardView {
            port,
            host_port: error.is_none().then_some(port),
            label: None,
            protocol: None,
            found: false,
            error,
            to_host: true,
        });
        views.sort_by_key(|v| v.port);
    };
    if host_network {
        show(Some(
            "the Workspace shares the host's network, where it reaches the host's ports already"
                .into(),
        ));
        return;
    }
    loop {
        let failed = {
            let name = name.clone();
            move |e: String| eprintln!("brood daemon: {name}: {e}")
        };
        let ended = forward::reach_host(&connection, port, || show(None), failed).await;
        let error = match ended {
            Err(e) => e,
            Ok(()) => "the tunnel ended".into(),
        };
        show(Some(error));
        tokio::time::sleep(POLL * 5).await;
    }
}

/// The address the host's browser opens for `forward`, where its attributes ask for one: a TCP
/// port served on the host whose `onAutoForward` is `openBrowser` or `openPreview`
/// (API-host-browser-opened-on-request §2).
pub fn browser_url(
    attributes: &brood_core::PortsAttributes,
    forward: &forward::Forward,
) -> Option<String> {
    use brood_core::OnAutoForward;
    let host_port = forward.host_port?;
    let asks = matches!(
        attributes.of(forward.port).on_auto_forward,
        OnAutoForward::OpenBrowser | OnAutoForward::OpenPreview
    );
    let scheme = match forward.protocol.as_deref() {
        Some("udp") => return None,
        Some("https") => "https",
        _ => "http",
    };
    asks.then(|| format!("{scheme}://localhost:{host_port}"))
}

/// The rule a holder forwards `port` of a Workspace by. Under the host's own network no found port
/// is forwarded: it is the host's already, and the holder's own listeners would be found next.
pub fn found_rule(
    attributes: &brood_core::PortsAttributes,
    host_network: bool,
    port: u16,
) -> forward::Rule {
    let mut rule = forward_rule(&attributes.of(port));
    if host_network {
        rule.auto = forward::Auto::Ignore;
    }
    rule
}

/// The rule a holder forwards `port` by, from its attributes (API-forwards-held-by-one-daemon §5,
/// §6, §7).
pub fn forward_rule(attributes: &brood_core::PortAttributes) -> forward::Rule {
    use brood_core::OnAutoForward;
    forward::Rule {
        label: attributes.label.clone(),
        auto: match attributes.on_auto_forward {
            OnAutoForward::Ignore => forward::Auto::Ignore,
            OnAutoForward::Silent => forward::Auto::Silent,
            OnAutoForward::Notify | OnAutoForward::OpenBrowser | OnAutoForward::OpenPreview => {
                forward::Auto::Notify
            }
        },
        require_local_port: attributes.require_local_port,
        protocol: attributes.protocol.map(|p| p.name().to_string()),
        host_port: None,
    }
}

/// A forward in one line: its host port, the port in the Workspace, its label and protocol, or
/// the error that keeps it closed (API-forwards-held-by-one-daemon §11).
pub fn describe(forward: &ForwardView) -> String {
    let port = forward.port;
    if forward.to_host {
        return match &forward.error {
            Some(e) => format!("host port {port} is not reached from the Workspace: {e}"),
            None => {
                format!("the Workspace reaches the host's 127.0.0.1:{port} as localhost:{port}")
            }
        };
    }
    let mut about = Vec::new();
    if let Some(label) = &forward.label {
        about.push(label.clone());
    }
    if forward.found {
        about.push("found".to_string());
    }
    let about = if about.is_empty() {
        String::new()
    } else {
        format!(" ({})", about.join(", "))
    };
    match (forward.host_port, &forward.error) {
        (Some(host), _) => {
            let scheme = forward.protocol.as_deref().unwrap_or("http");
            let moved = if host == port {
                String::new()
            } else {
                format!("; {port} is taken on the host")
            };
            format!(
                "forwarding {scheme}://127.0.0.1:{host} to port {port} in the Workspace{about}{moved}"
            )
        }
        (None, error) => format!(
            "port {port}{about} is not forwarded: {}",
            error.as_deref().unwrap_or("no host port")
        ),
    }
}

/// `GET /api/v1/workspaces`: every Workspace, by name.
async fn list<B: Backend>(State(shared): State<Arc<Shared<B>>>) -> Response {
    match workspaces(&shared).await {
        Ok(list) => axum::Json(list).into_response(),
        Err(e) => error(StatusCode::BAD_GATEWAY, e),
    }
}

/// `GET /api/v1/usage`: what each running Workspace uses now, by name, as the engine counts it; a
/// Workspace whose count failed carries its error (API-workspace-usage §3).
async fn usage_of_all<B: Backend>(State(shared): State<Arc<Shared<B>>>) -> Response {
    match usage::of_all(&shared.backend).await {
        Ok(all) => axum::Json(
            all.into_iter()
                .map(|(w, counted)| {
                    let mut value = match &counted {
                        Ok(u) => usage::json(u, None),
                        Err(e) => serde_json::json!({ "error": e.to_string() }),
                    };
                    value["name"] = w.name.into();
                    value
                })
                .collect::<Vec<_>>(),
        )
        .into_response(),
        Err(e) => error(StatusCode::BAD_GATEWAY, e),
    }
}

/// `GET /api/v1/usage/brood`: what Brood's own processes on the host use: this `brood serve`, and
/// the brood daemon where one runs (API-workspace-usage §5).
async fn usage_of_brood<B: Backend>(State(shared): State<Arc<Shared<B>>>) -> Response {
    let daemon = (shared.daemon_pid)().await.and_then(usage::process);
    axum::Json(serde_json::json!({
        "serve": usage::process(std::process::id()).map(|p| usage::process_json(&p)),
        "daemon": daemon.map(|p| usage::process_json(&p)),
    }))
    .into_response()
}

/// `GET /api/v1/workspaces/{name}/usage`: what the running Workspace `name` uses now, with the
/// peaks and the limit of CPUs its Brood Server reads (API-workspace-usage §2, §3).
async fn usage_of_one<B: Backend>(
    State(shared): State<Arc<Shared<B>>>,
    Path(name): Path<String>,
) -> Response {
    let container = match running(&shared, &name).await {
        Ok(container) => container,
        Err(refused) => return refused.into_response(),
    };
    let (mut connection, _) = match connection_to(&shared, &container).await {
        Ok(opened) => opened,
        Err(refused) => return refused.into_response(),
    };
    let counted = match shared.backend.usage(&container).await {
        Ok(counted) => counted,
        Err(e) => return error(StatusCode::BAD_GATEWAY, e),
    };
    let peaks = usage::peaks(&mut connection).await;
    let mut value = usage::json(&counted, Some(&peaks));
    value["name"] = name.into();
    axum::Json(value).into_response()
}

/// `GET /api/v1/workspaces/{name}/run`: the tasks, launch configurations, compounds, and inputs
/// of the Workspace's `.vscode` (API-vscode-runs-with-aliases §7).
async fn runnables<B: Backend>(
    State(shared): State<Arc<Shared<B>>>,
    Path(name): Path<String>,
) -> Response {
    let (mut connection, folder) = match connection(&shared, &name).await {
        Ok(opened) => opened,
        Err(refused) => return refused.into_response(),
    };
    let runnables = match run::load(&mut connection, &folder).await {
        Ok(runnables) => runnables,
        Err(e) => return error(StatusCode::BAD_REQUEST, e),
    };
    let tasks: Vec<serde_json::Value> = runnables
        .tasks
        .iter()
        .map(|t| {
            serde_json::json!({
                "label": t.label,
                "background": t.background,
                "runs": !matches!(t.kind, brood_core::vscode::TaskKind::Extension(_)),
                "inputs": run::task_inputs(&runnables, &t.label),
            })
        })
        .collect();
    let launches: Vec<serde_json::Value> = runnables
        .launches
        .iter()
        .map(|l| {
            serde_json::json!({
                "name": l.name,
                "type": l.kind_name,
                "runs": l.kind != brood_core::vscode::LaunchKind::NotRun,
                "inputs": run::launch_inputs(&runnables, &l.name),
            })
        })
        .collect();
    let compounds: Vec<serde_json::Value> = runnables
        .compounds
        .iter()
        .map(|c| {
            let mut inputs: Vec<String> = Vec::new();
            for name in &c.configurations {
                for id in run::launch_inputs(&runnables, name) {
                    if !inputs.contains(&id) {
                        inputs.push(id);
                    }
                }
            }
            serde_json::json!({ "name": c.name, "configurations": c.configurations, "inputs": inputs })
        })
        .collect();
    let inputs: Vec<serde_json::Value> = runnables
        .inputs
        .iter()
        .map(|i| {
            serde_json::json!({
                "id": i.id,
                "description": i.description,
                "default": i.default,
                "options": i.options,
                "password": i.password,
            })
        })
        .collect();
    axum::Json(serde_json::json!({
        "tasks": tasks,
        "launches": launches,
        "compounds": compounds,
        "inputs": inputs,
    }))
    .into_response()
}

/// The request of `POST /api/v1/workspaces/{name}/run`: one of `task`, `launch`, or `compound`,
/// and the answers to its inputs.
#[derive(Deserialize)]
struct RunRequest {
    task: Option<String>,
    launch: Option<String>,
    compound: Option<String>,
    #[serde(default)]
    inputs: std::collections::HashMap<String, String>,
}

/// What a run did so far, kept for the answer: brood's own lines and the output of what runs
/// before the main command, and the Sessions of the main commands that started.
#[derive(Default)]
struct Kept {
    log: std::sync::Mutex<String>,
    sessions: std::sync::Mutex<Vec<u64>>,
}

impl run::Report for Kept {
    fn started(&self, session: u64) {
        self.sessions.lock().unwrap().push(session);
    }
    fn note(&self, line: &str) {
        let mut kept = self.log.lock().unwrap();
        kept.push_str("brood: ");
        kept.push_str(line);
        kept.push('\n');
    }
    fn output(&self, data: &[u8], _error: bool) {
        let mut kept = self.log.lock().unwrap();
        // The last MAX_OUTPUT bytes are kept.
        kept.push_str(&String::from_utf8_lossy(data));
        if kept.len() > MAX_OUTPUT {
            let cut = kept.len() - MAX_OUTPUT;
            let cut = (cut..kept.len())
                .find(|i| kept.is_char_boundary(*i))
                .unwrap_or(cut);
            kept.drain(..cut);
        }
    }
}

/// Ends the Sessions a run started where the client went away before the answer named them: it
/// could not end them itself.
struct Unanswered {
    connection: Option<brood_client::Connection>,
    kept: Kept,
}

impl Drop for Unanswered {
    fn drop(&mut self) {
        let sessions = std::mem::take(&mut *self.kept.sessions.lock().unwrap());
        if let Some(mut connection) = self.connection.take()
            && !sessions.is_empty()
            && let Ok(term) = brood_client::signal_number("TERM")
        {
            tokio::spawn(async move {
                for id in sessions {
                    let _ = connection.kill(id, term).await;
                }
            });
        }
    }
}

/// `POST /api/v1/workspaces/{name}/run`: runs a task, a launch configuration, or a compound as
/// process Sessions, after what each needs first, and answers with their ids, the URLs opened,
/// and what ran before them (API-vscode-runs-with-aliases §7). A compound is answered once its
/// configurations started; each opens the address of its `serverReadyAction` on its own after
/// the answer, though the client went away.
async fn run_one<B: Backend>(
    State(shared): State<Arc<Shared<B>>>,
    Path(name): Path<String>,
    Body(body): Body,
) -> Response {
    let request: RunRequest = match serde_json::from_slice(&body) {
        Ok(request) => request,
        Err(e) => return error(StatusCode::BAD_REQUEST, format!("not a run request: {e}")),
    };
    let (mut connection, folder) = match connection(&shared, &name).await {
        Ok(opened) => opened,
        Err(refused) => return refused.into_response(),
    };
    let runnables = match run::load(&mut connection, &folder).await {
        Ok(runnables) => runnables,
        Err(e) => return error(StatusCode::BAD_REQUEST, e),
    };
    let env = run::environment(&mut connection, &folder)
        .await
        .unwrap_or_default();
    let ask = |input: &brood_core::vscode::Input| -> Result<String, String> {
        input
            .default
            .clone()
            .ok_or_else(|| format!("the input '{}' is needed: {}", input.id, input.description))
    };
    let mut values = run::Values::new(
        folder.clone(),
        env,
        runnables.inputs.clone(),
        request.inputs.clone(),
        &ask,
    );
    let mut unanswered = Unanswered {
        connection: Some(connection.clone_handle()),
        kept: Kept::default(),
    };
    let ran = match run_target(&request) {
        Ok(target) => {
            run::dispatch(
                &connection,
                &runnables,
                target,
                false,
                &mut values,
                &unanswered.kept,
                &shared.opener,
            )
            .await
        }
        Err(e) => Err(e),
    };
    unanswered.connection = None;
    let log = std::mem::take(&mut *unanswered.kept.log.lock().unwrap());
    let sessions = std::mem::take(&mut *unanswered.kept.sessions.lock().unwrap());
    match ran {
        Ok(started) => axum::Json(serde_json::json!({
            "sessions": started.sessions,
            "opened": started.opened,
            "notes": started.notes,
            "log": log,
        }))
        .into_response(),
        Err(e) => (
            StatusCode::BAD_REQUEST,
            axum::Json(serde_json::json!({ "error": e, "log": log, "sessions": sessions })),
        )
            .into_response(),
    }
}

/// What `request` names: a task before a launch configuration before a compound.
fn run_target(request: &RunRequest) -> Result<run::Target<'_>, String> {
    match (&request.task, &request.launch, &request.compound) {
        (Some(label), _, _) => Ok(run::Target::Task(label)),
        (None, Some(name), _) => Ok(run::Target::Launch(name)),
        (None, None, Some(compound)) => Ok(run::Target::Compound(compound)),
        (None, None, None) => Err("a run names a task, a launch, or a compound".into()),
    }
}

/// `GET /api/v1/events`: a WebSocket that sends every Workspace first, and again each time their
/// list or a state changes.
async fn events<B: Backend + 'static>(
    State(shared): State<Arc<Shared<B>>>,
    upgrade: WebSocketUpgrade,
) -> Response {
    upgrade.on_upgrade(move |socket| send_events(socket, shared))
}

async fn send_events<B: Backend>(mut socket: WebSocket, shared: Arc<Shared<B>>) {
    let mut last = None;
    let mut tick = tokio::time::interval(POLL);
    tick.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Delay);
    loop {
        tokio::select! {
            _ = tick.tick() => {}
            // What the client sends is ignored, and makes the server ask the engine no sooner.
            message = socket.recv() => match message {
                Some(Ok(Message::Close(_))) | None | Some(Err(_)) => return,
                Some(Ok(_)) => continue,
            },
        }
        let now = workspaces(&shared).await;
        if last.as_ref() != Some(&now) {
            let message = match &now {
                Ok(list) => serde_json::json!({ "workspaces": list }),
                Err(e) => serde_json::json!({ "error": e }),
            };
            if socket
                .send(Message::Text(message.to_string().into()))
                .await
                .is_err()
            {
                return;
            }
            last = Some(now);
        }
    }
}

/// The first message of `GET /api/v1/start`.
#[derive(Deserialize)]
struct StartRequest {
    source: String,
    into: Option<String>,
    #[serde(flatten)]
    options: StartOptions,
}

/// The body of `POST /api/v1/workspaces/{name}/rebuild`, each part of it optional.
#[derive(Deserialize, Default)]
struct RebuildRequest {
    /// Build without the engine's cache (API-workspace-rebuilt-from-its-definition §8).
    #[serde(rename = "noCache", default)]
    no_cache: bool,
    #[serde(flatten)]
    options: StartOptions,
}

/// What a start and a rebuild ask alike.
#[derive(Deserialize, Default)]
struct StartOptions {
    /// Install Claude Code where the Workspace lacks it; as the settings say where left out.
    claude: Option<bool>,
    /// Install `gh` where the Workspace lacks it; as the settings say where left out.
    gh: Option<bool>,
    /// Run the host command of a Git URL's definition (SEC-lifecycle-and-host-commands §4).
    #[serde(rename = "allowHostCommand", default)]
    allow_host_command: bool,
    /// Run it only where it is this one, as the refusal named it.
    #[serde(rename = "hostCommand")]
    host_command: Option<String>,
    /// The host's paths and variables a Git URL's definition may reach, by name
    /// (SEC-host-access-asked-each-start §4).
    #[serde(rename = "allowHostPaths", default)]
    allow_host_paths: Vec<std::path::PathBuf>,
    #[serde(rename = "allowHostEnv", default)]
    allow_host_env: Vec<String>,
    /// The logins a new Workspace gets, such as `host`, `none`, or `host:claude,work:gh`
    /// (SEC-logins-sourced-per-program §2).
    logins: Option<String>,
    /// The same as `"logins":"host"`.
    #[serde(rename = "shareLogins", default)]
    share_logins: bool,
    /// Show the Workspace's windows on the host's display (SEC-host-display-for-workspace §1).
    #[serde(default)]
    display: bool,
}

/// `GET /api/v1/start`: a WebSocket that starts a local folder or a Git URL as a Workspace, as
/// `brood up` does. The client sends `{"source":..,"into":..}` first; the server answers with a
/// `{"phase":..,"detail":..}` as each step begins, then `{"done":{..}}` or `{"error":..}`, and
/// closes.
async fn start<B: Backend + 'static>(
    State(shared): State<Arc<Shared<B>>>,
    upgrade: WebSocketUpgrade,
) -> Response {
    upgrade.on_upgrade(move |socket| run_start(socket, shared))
}

async fn run_start<B: Backend + 'static>(mut socket: WebSocket, shared: Arc<Shared<B>>) {
    let send = |value: serde_json::Value| Message::Text(value.to_string().into());
    let request = match socket.recv().await {
        Some(Ok(Message::Text(text))) => serde_json::from_str::<StartRequest>(&text)
            .map_err(|e| format!("not a start request: {e}"))
            .and_then(checked_start),
        Some(Ok(_)) => Err("the first message must be a start request as JSON text".to_string()),
        _ => return,
    };
    let request = match request {
        Ok(request) => request,
        Err(e) => {
            let _ = socket.send(send(serde_json::json!({ "error": e }))).await;
            return;
        }
    };
    let mut forwarded = in_own_task(shared, request, None);
    while let Some(message) = forwarded.recv().await {
        if socket.send(send(message)).await.is_err() {
            return;
        }
    }
    let _ = socket.send(Message::Close(None)).await;
}

/// The Workspace a rebuild replaces the container of.
struct Replaced {
    name: String,
    no_cache: bool,
}

/// Runs a start, or a rebuild of `replaced`, in a task of its own, to its end, whether the client
/// stays or not: a start cut off between two steps would leave a container half made. Returns what
/// it reports.
fn in_own_task<B: Backend + 'static>(
    shared: Arc<Shared<B>>,
    request: StartRequest,
    replaced: Option<Replaced>,
) -> tokio::sync::mpsc::UnboundedReceiver<serde_json::Value> {
    let (messages, forwarded) = tokio::sync::mpsc::unbounded_channel::<serde_json::Value>();
    tokio::spawn(async move {
        let span = replaced.as_ref().map_or("brood up", |_| "brood rebuild");
        let trace = shared.telemetry.span(
            span.into(),
            opentelemetry::trace::SpanKind::Internal,
            vec![opentelemetry::KeyValue::new(
                "brood.source",
                telemetry::without_userinfo(&request.source),
            )],
        );
        let steps = run_start_steps(&shared, request, replaced, &messages, trace.as_ref());
        let last = match steps.await {
            Ok(done) => done,
            Err(e) => {
                if let Some(trace) = &trace {
                    trace.fail(e.message.clone());
                }
                e.json()
            }
        };
        let _ = messages.send(last);
    });
    forwarded
}

/// `POST /api/v1/workspaces/{name}/rebuild?force=<bool>`: replaces the Workspace's container with a
/// new one of its source and its Definition as they are now
/// (API-workspace-rebuilt-from-its-definition). Where Sessions run in it and `force` is not `true`,
/// it answers `409` with them and changes nothing. Else it answers with what `GET /api/v1/start`
/// tells, one JSON object a line as each step begins.
async fn rebuild<B: Backend + 'static>(
    State(shared): State<Arc<Shared<B>>>,
    Path(name): Path<String>,
    Query(ending): Query<Ending>,
    Body(body): Body,
) -> Response {
    let request = if body.is_empty() {
        Ok(RebuildRequest::default())
    } else {
        serde_json::from_slice::<RebuildRequest>(&body)
    };
    let request = match request {
        Ok(request) => request,
        Err(e) => {
            return error(
                StatusCode::BAD_REQUEST,
                format!("not a rebuild request: {e}"),
            );
        }
    };
    let found = match may_end(&shared, &name, &ending, "rebuilds").await {
        Ok(found) => found,
        Err(refused) => return *refused,
    };
    let no_cache = request.no_cache;
    let start = StartRequest {
        source: found.source,
        // Its place is known; the settings' folder for clones says nothing of it.
        into: Some(String::new()),
        options: request.options,
    };
    let forwarded = in_own_task(shared, start, Some(Replaced { name, no_cache }));
    let lines = futures_util::stream::unfold(forwarded, |mut forwarded| async {
        let message = forwarded.recv().await?;
        Some((
            Ok::<_, std::convert::Infallible>(format!("{message}\n")),
            forwarded,
        ))
    });
    let headers = [(header::CONTENT_TYPE, "application/x-ndjson")];
    (headers, axum::body::Body::from_stream(lines)).into_response()
}

/// A start request whose folders are absolute: the API runs in no folder a client knows.
fn checked_start(request: StartRequest) -> Result<StartRequest, String> {
    let absolute = |path: &str| std::path::Path::new(path).is_absolute();
    if !brood_core::git::is_url(&request.source) && !absolute(&request.source) {
        return Err(format!(
            "'{}' is neither a Git URL nor an absolute folder; the API takes no relative path",
            request.source
        ));
    }
    if let Some(into) = request.into.as_deref().filter(|i| !i.is_empty())
        && !absolute(into)
    {
        return Err(format!("'{into}' is no absolute folder to clone into"));
    }
    Ok(request)
}

/// Why a start ended: its message, and what a client can allow or give for another start
/// (SEC-host-access-asked-each-start §5, SEC-lifecycle-and-host-commands §4,
/// SEC-logins-sourced-per-program §4).
struct StartError {
    message: String,
    host_command: Option<String>,
    host_access: Option<Box<brood_core::host_access::HostAccess>>,
    /// The programs whose login the Definition reaches and the start does not give.
    logins: Option<Vec<brood_core::claude::Login>>,
}

impl StartError {
    fn json(&self) -> serde_json::Value {
        let mut value = serde_json::json!({ "error": self.message });
        if let Some(access) = &self.host_access {
            let paths = access.paths.iter();
            let path = |(path, writable)| serde_json::json!({ "path": path, "writable": writable });
            value["hostAccess"] = serde_json::json!({
                "paths": paths.map(path).collect::<Vec<_>>(),
                "env": access.env,
            });
        }
        if let Some(command) = &self.host_command {
            value["hostCommand"] = command.as_str().into();
        }
        if let Some(logins) = &self.logins {
            value["logins"] = logins.iter().map(|l| l.key()).collect::<Vec<_>>().into();
        }
        value
    }
}

impl From<String> for StartError {
    fn from(message: String) -> Self {
        Self {
            message,
            host_command: None,
            host_access: None,
            logins: None,
        }
    }
}

impl From<&str> for StartError {
    fn from(message: &str) -> Self {
        message.to_string().into()
    }
}

impl From<brood_core::CoreError> for StartError {
    fn from(error: brood_core::CoreError) -> Self {
        let message = error.to_string();
        let mut refused = Self::from(message);
        match error {
            brood_core::CoreError::HostAccess(access) => refused.host_access = Some(access),
            brood_core::CoreError::HostCommand { command, .. } => {
                refused.host_command = Some(command);
            }
            brood_core::CoreError::Logins { logins, .. } => refused.logins = Some(logins),
            _ => {}
        }
        refused
    }
}

/// The steps of a start, each phase sent to `messages` as it begins; the `done` message.
async fn run_start_steps<B: Backend>(
    shared: &Shared<B>,
    request: StartRequest,
    replaced: Option<Replaced>,
    messages: &tokio::sync::mpsc::UnboundedSender<serde_json::Value>,
    trace: Option<&telemetry::Trace>,
) -> Result<serde_json::Value, StartError> {
    let phases = messages.clone();
    let progress = move |phase: workspace::Phase| {
        // A phase's detail can carry a command or its output, so the span names its key alone.
        if let Some(trace) = trace {
            trace.event(phase.key());
        }
        let _ = phases.send(serde_json::json!({ "phase": phase.key(), "detail": phase.detail() }));
    };
    let options = request.options;
    let logins = match &options.logins {
        Some(text) => Some(Logins::parse(text).map_err(|e| e.to_string())?),
        None => options.share_logins.then_some(Logins::HOST),
    };
    if options.share_logins && logins != Some(Logins::HOST) {
        return Err("shareLogins asks for the host's logins, and logins for others".into());
    }
    let env = shared.env.clone();
    let read = env.clone();
    let kept =
        tokio::task::spawn_blocking(move || brood_core::settings::Kept::read(&|name| read(name)))
            .await
            .map_err(|e| e.to_string())?
            .map_err(|e| e.to_string())?;
    let mut start = kept.start(
        &request.source,
        brood_core::settings::Asked {
            into: request.into.map(Into::into),
            claude: options.claude,
            gh: options.gh,
            otlp: shared.otlp.clone(),
            request: workspace::Request {
                allow_host_command: options.allow_host_command,
                host_command: options.host_command,
                logins,
                allowed: brood_core::host_access::Allowed {
                    paths: options.allow_host_paths,
                    env: options.allow_host_env,
                },
                display: options.display,
                ..workspace::Request::default()
            },
        },
        &|name| env(name),
    );
    // A program in place of `claude` needs no install.
    start.request.with_claude &= shared.claude == "claude";
    let wanted = after_start::Wanted::of(&start.request);
    let up = match replaced {
        Some(Replaced { name, no_cache }) => {
            brood_core::rebuild::rebuild(
                &shared.backend,
                &name,
                &shared.host_user,
                &|name| env(name),
                start.request,
                no_cache,
                &progress,
            )
            .await?
        }
        None => {
            workspace::start(
                || Ok(&shared.backend),
                &request.source,
                start.into.as_deref(),
                &shared.host_user,
                &|name| env(name),
                start.request,
                &progress,
            )
            .await?
        }
    };
    let notices = messages.clone();
    let notice = move |key: &'static str, detail: Option<&str>| {
        if let Some(trace) = trace {
            trace.event(key);
        }
        let _ = notices.send(serde_json::json!({ "phase": key, "detail": detail }));
    };
    let ready = after_start::run(
        &shared.backend,
        &up,
        &shared.servers,
        wanted,
        &|name| env(name),
        &notice,
        &progress,
    )
    .await?;
    let claude = match ready.claude {
        None => serde_json::json!({ "state": "skipped" }),
        Some(brood_client::claude::ClaudeState::Unavailable(reason)) => {
            serde_json::json!({ "state": "unavailable", "reason": reason })
        }
        Some(state) => serde_json::json!({ "state": state.key() }),
    };
    let hello = ready.connection.hello();
    Ok(serde_json::json!({ "done": {
        "claude": claude,
        "name": up.name,
        "source": up.source,
        "container": up.container,
        "folder": up.folder,
        "user": hello.user,
        "outcome": match up.outcome {
            workspace::Outcome::Created => "created",
            workspace::Outcome::Started => "started",
            workspace::Outcome::Running => "running",
        },
    }}))
}

/// The request of `POST /api/v1/workspaces/{name}/claude`.
#[derive(Deserialize)]
struct ClaudeRequest {
    prompt: Option<String>,
    #[serde(default)]
    args: Vec<String>,
    /// Answer with the Session at once, which the client reads over `.../process`.
    #[serde(default)]
    detach: bool,
    /// Keep Claude Code open without a prompt: the client writes to it over `.../process`.
    #[serde(default)]
    open: bool,
}

/// `POST /api/v1/workspaces/{name}/claude`: runs Claude Code headless with a prompt in the
/// Workspace's folder, through the login shell, and answers with what it printed and how it
/// ended, once it ended. With `detach`, it answers with the Session's id once that runs
/// (API-chat-on-one-open-claude §2). With `open` in place of a prompt, it starts Claude Code
/// with its input open, for a client that sends prompts over `.../process`
/// (API-chat-on-one-open-claude §1).
async fn claude<B: Backend>(
    State(shared): State<Arc<Shared<B>>>,
    Path(name): Path<String>,
    Body(body): Body,
) -> Response {
    let request: ClaudeRequest = match serde_json::from_slice(&body) {
        Ok(request) => request,
        Err(e) => {
            return error(
                StatusCode::BAD_REQUEST,
                format!("not a prompt request: {e}"),
            );
        }
    };
    let mut args = vec!["-p".to_string()];
    match (request.prompt, request.open) {
        (Some(prompt), false) => args.push(prompt),
        (None, true) => {}
        (Some(_), true) => {
            return error(
                StatusCode::BAD_REQUEST,
                "`open` takes no `prompt`; send it over the Session's `process`",
            );
        }
        (None, false) => {
            return error(
                StatusCode::BAD_REQUEST,
                "not a prompt request: it needs a `prompt`, or `open`",
            );
        }
    }
    let container = match running(&shared, &name).await {
        Ok(container) => container,
        Err(refused) => return refused.into_response(),
    };
    let (mut connection, folder) = match connection_to(&shared, &container).await {
        Ok(opened) => opened,
        Err(refused) => return refused.into_response(),
    };
    let workspace = workspace::Workspace {
        name: name.clone(),
        source: String::new(),
        state: "running".into(),
        container: container.clone(),
        display: false,
        logins: None,
    };
    args.extend(request.args);
    let argv = claude_argv(&shared.claude, &args);
    if request.detach || request.open {
        let started = claude_detached(&shared, connection, &argv, &folder, workspace, request.open);
        return match started.await {
            Ok(session) => axum::Json(serde_json::json!({ "session": session })).into_response(),
            Err(e) => client_error(e),
        };
    }
    // A Session, which runs on when the request goes, as when the page closes
    // (API-sessions-resume-where-stopped §10).
    let ran = async {
        let mut process = connection.run_session(&argv, &[], &folder, true).await?;
        let session = process.id();
        // Its output is sent from here, where it is read, and the watcher of Sessions passes it
        // by (OPS-telemetry-to-one-collector §6).
        let telemetry = Some(&shared.telemetry).filter(|t| t.logs_wanted());
        let mut lines = match (telemetry, session) {
            (Some(telemetry), Some(id)) if telemetry.claim(&container, id) => {
                Some(SessionLines::new(telemetry, &workspace, id))
            }
            _ => None,
        };
        // Claude Code reads a piped input up to its end; it gets none.
        process.control().close_stdin().await?;
        let (mut stdout, mut stderr) = (Vec::new(), Vec::new());
        let mut truncated = false;
        // Each stream keeps its first `MAX_OUTPUT` bytes; the rest is read and dropped.
        let mut keep = |into: &mut Vec<u8>, data: Vec<u8>| {
            let room = MAX_OUTPUT.saturating_sub(into.len());
            truncated |= data.len() > room;
            into.extend_from_slice(&data[..data.len().min(room)]);
        };
        loop {
            let event = process.next().await?;
            if let (Some(lines), Some(event)) = (lines.as_mut(), event.clone()) {
                lines.event(event);
            }
            match event {
                Some(ProcessEvent::Stdout(data)) => keep(&mut stdout, data),
                Some(ProcessEvent::Stderr(data)) => keep(&mut stderr, data),
                Some(ProcessEvent::Exit(status)) => {
                    break Ok((session, stdout, stderr, status, truncated));
                }
                Some(ProcessEvent::TakenOver) | None => {
                    break Err(brood_client::ClientError::Closed);
                }
            }
        }
    }
    .await;
    match ran {
        Ok((session, stdout, stderr, status, truncated)) => axum::Json(serde_json::json!({
            "session": session,
            "stdout": String::from_utf8_lossy(&stdout),
            "stderr": String::from_utf8_lossy(&stderr),
            "truncated": truncated,
            "exit": { "code": status.code, "signal": status.signal },
        }))
        .into_response(),
        Err(e) => client_error(e),
    }
}

/// Starts `argv` as a Session that runs on without a client, and returns its id. It gets no input,
/// but where `open` leaves that to the clients that attach. Where logs are sent, a watcher reads it
/// from its start (API-chat-on-one-open-claude §4).
async fn claude_detached<B: Backend>(
    shared: &Shared<B>,
    mut connection: Connection,
    argv: &[String],
    folder: &str,
    workspace: workspace::Workspace,
    open: bool,
) -> Result<u64, brood_client::ClientError> {
    let process = connection.run_session(argv, &[], folder, true).await?;
    let id = process.id().ok_or(brood_client::ClientError::Closed)?;
    // Claimed at once, before the look for Sessions finds it, whose watcher would take its exit.
    let telemetry = Some(&shared.telemetry).filter(|t| t.logs_wanted());
    let claimed = telemetry.and_then(|t| Claim::of(t, &workspace.container, id));
    let closed = if open {
        Ok(())
    } else {
        process.control().close_stdin().await
    };
    process.detach().await;
    if let Some(claim) = claimed {
        tokio::spawn(async move {
            // The connection holds the tunnel to the Brood Server until the Session ended.
            if let Ok(process) = connection.watch_process(id).await {
                // The client that asked may attach only after the exit, and takes it.
                send_process(claim, workspace, process.leave_exit()).await;
            }
        });
    }
    closed?;
    Ok(id)
}

/// The command that runs Claude Code with `args`: `claude` from the login shell's `PATH` or where
/// its installer puts it, or the program `Settings.claude` names in its place.
fn claude_argv(program: &str, args: &[String]) -> Vec<String> {
    if program == "claude" {
        return brood_client::claude::command(args);
    }
    let mut argv = vec![program.to_string()];
    argv.extend(args.iter().cloned());
    argv
}

/// The status of a call the Brood Server refused or could not answer.
fn client_error(e: brood_client::ClientError) -> Response {
    use tonic::Code;
    let status = match &e {
        brood_client::ClientError::Call(status) => match status.code() {
            Code::InvalidArgument | Code::FailedPrecondition => StatusCode::BAD_REQUEST,
            Code::NotFound => StatusCode::NOT_FOUND,
            Code::PermissionDenied => StatusCode::FORBIDDEN,
            _ => StatusCode::BAD_GATEWAY,
        },
        _ => StatusCode::BAD_GATEWAY,
    };
    error(status, e)
}

/// The query of the file endpoints.
#[derive(Deserialize)]
struct FileQuery {
    path: Option<String>,
}

/// `GET /api/v1/workspaces/{name}/files?path=`: the entries of a folder in the Workspace, its
/// own folder where no path is given.
async fn files<B: Backend>(
    State(shared): State<Arc<Shared<B>>>,
    Path(name): Path<String>,
    Query(query): Query<FileQuery>,
) -> Response {
    let (mut connection, folder) = match connection(&shared, &name).await {
        Ok(opened) => opened,
        Err(refused) => return refused.into_response(),
    };
    let path = query.path.filter(|p| !p.is_empty()).unwrap_or(folder);
    match connection.list_dir(&path).await {
        Ok(entries) => {
            let entries: Vec<serde_json::Value> = entries
                .into_iter()
                .map(|e| {
                    serde_json::json!({
                        "name": e.name,
                        "kind": match e.kind {
                            EntryKind::File => "file",
                            EntryKind::Directory => "directory",
                            EntryKind::Symlink => "symlink",
                            EntryKind::Other => "other",
                        },
                        "size": e.size,
                        "mode": e.mode,
                        "modified": e.modified,
                    })
                })
                .collect();
            axum::Json(serde_json::json!({ "path": path, "entries": entries })).into_response()
        }
        Err(e) => client_error(e),
    }
}

/// `GET /api/v1/workspaces/{name}/file?path=`: the content of a file in the Workspace, as it is,
/// up to `MAX_FILE` bytes.
async fn read_file<B: Backend>(
    State(shared): State<Arc<Shared<B>>>,
    Path(name): Path<String>,
    Query(query): Query<FileQuery>,
) -> Response {
    let Some(path) = query.path.filter(|p| !p.is_empty()) else {
        return error(StatusCode::BAD_REQUEST, "the query names no path");
    };
    let (mut connection, _) = match connection(&shared, &name).await {
        Ok(opened) => opened,
        Err(refused) => return refused.into_response(),
    };
    // The file is read up to the limit, and no further: a link to a large file, or a device
    // without end, costs no more than the limit.
    // The file of a login is refused there (SEC-logins-sourced-per-program §10).
    match connection.show_file_up_to(&path, MAX_FILE).await {
        Ok(None) => error(
            StatusCode::PAYLOAD_TOO_LARGE,
            format!("{path} is larger than {MAX_FILE} bytes, which the API sends at most"),
        ),
        Ok(Some(content)) => (
            [(header::CONTENT_TYPE, "application/octet-stream")],
            content,
        )
            .into_response(),
        Err(e) => client_error(e),
    }
}

/// The query of `POST .../uploads`.
#[derive(Deserialize)]
struct UploadQuery {
    name: Option<String>,
}

/// `POST /api/v1/workspaces/{name}/uploads?name=`: writes the body, a file the user hands over
/// such as a screenshot, under `UPLOADS` in the Workspace's folder, by a name of its own, and
/// answers its path. Beside it lies a `.gitignore` that keeps the folder out of git. The API
/// writes no other file.
async fn upload<B: Backend>(
    State(shared): State<Arc<Shared<B>>>,
    Path(name): Path<String>,
    Query(query): Query<UploadQuery>,
    Body(body): Body,
) -> Response {
    let (mut connection, folder) = match connection(&shared, &name).await {
        Ok(opened) => opened,
        Err(refused) => return refused.into_response(),
    };
    let since = upload_time();
    let folder = format!("{}/{UPLOADS}", folder.trim_end_matches('/'));
    let path = format!(
        "{folder}/{since}-{}",
        upload_name(query.name.as_deref().unwrap_or(""))
    );
    let written = async {
        connection
            .write_file(&format!("{folder}/.gitignore"), b"*\n", 0, true)
            .await?;
        connection.write_file(&path, &body, 0, true).await
    }
    .await;
    match written {
        Ok(size) => (
            StatusCode::CREATED,
            axum::Json(serde_json::json!({ "path": path, "size": size })),
        )
            .into_response(),
        Err(e) => client_error(e),
    }
}

/// The milliseconds since the Unix epoch, each answered once, so that two uploads at the same time
/// with the same name are two files.
fn upload_time() -> u64 {
    static LAST: std::sync::Mutex<u64> = std::sync::Mutex::new(0);
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis() as u64;
    let mut last = LAST.lock().unwrap();
    *last = now.max(*last + 1);
    *last
}

/// The name an upload is kept by: the last part of the name the client gave, of letters, digits,
/// `.`, `-`, and `_` alone, the rest as `_`, at most 100 characters, and `upload` where none is
/// left. It starts with no dot, so that no upload hides or names `.gitignore`.
fn upload_name(given: &str) -> String {
    let last = given.rsplit(['/', '\\']).next().unwrap_or("");
    let kept: String = last
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | '_') {
                c
            } else {
                '_'
            }
        })
        .collect();
    let kept: String = kept.trim_start_matches('.').chars().take(100).collect();
    if kept.is_empty() {
        "upload".into()
    } else {
        kept
    }
}

/// What the client sends to a terminal, in order.
enum Typed {
    Data(Vec<u8>),
    Resize(Size),
}

/// The size of a new terminal.
#[derive(Deserialize)]
struct Opening {
    rows: Option<u16>,
    cols: Option<u16>,
    /// Run Claude Code in the Workspace's folder in place of the login shell.
    claude: Option<bool>,
    /// Attach to this terminal Session in place of a new one.
    session: Option<u64>,
    /// Watch that Session: no input, no resize, no takeover.
    watch: Option<bool>,
    /// With `claude`: Claude Code with Remote Control.
    #[serde(rename = "remoteControl")]
    remote_control: Option<bool>,
    /// With `claude`: the conversation Claude Code goes on with; with Remote Control, in a copy.
    resume: Option<String>,
    /// `false`: Remote Control goes on with the conversation itself, which no other process writes.
    fork: Option<bool>,
    /// With `claude`: the model Claude Code runs with.
    model: Option<String>,
    /// With `claude`: the effort Claude Code runs with.
    effort: Option<String>,
    /// With `claude`: the permission mode Claude Code starts in.
    #[serde(rename = "permissionMode")]
    permission_mode: Option<String>,
}

/// The arguments of Claude Code in a terminal that `opening` asks for, or why they are refused:
/// a value that is empty or starts with `-` would read as a flag of its own.
fn terminal_claude_args(opening: &Opening) -> Result<Vec<String>, String> {
    let mut args = Vec::new();
    if opening.remote_control == Some(true) {
        args.push("--remote-control".to_string());
    }
    // Two that write one conversation lose messages of each other: who drives Claude Code remotely
    // goes on in a copy, unless the client says that nobody else writes
    // (API-chat-on-one-open-claude §11).
    if opening.remote_control == Some(true)
        && opening.resume.is_some()
        && opening.fork != Some(false)
    {
        args.push("--fork-session".to_string());
    }
    for (flag, value) in [
        ("--resume", &opening.resume),
        ("--model", &opening.model),
        ("--effort", &opening.effort),
        ("--permission-mode", &opening.permission_mode),
    ] {
        let Some(value) = value else { continue };
        if value.is_empty() || value.starts_with('-') {
            return Err(format!("{flag} takes no value '{value}'"));
        }
        args.extend([flag.to_string(), value.clone()]);
    }
    Ok(args)
}

/// A message the client sends on a terminal's WebSocket as text.
#[derive(Deserialize)]
struct Control {
    resize: Option<Resize>,
}

#[derive(Deserialize)]
struct Resize {
    rows: u16,
    cols: u16,
}

/// `GET /api/v1/workspaces/{name}/terminal?rows=&cols=&claude=&session=`: a WebSocket to the
/// login shell of the running Workspace `name`, to Claude Code in its folder where `claude=true`,
/// or to the terminal Session `session` (API-sessions-resume-where-stopped §10). Binary messages
/// carry the terminal's bytes both ways. Text messages carry JSON:
/// `{"resize":{"rows":..,"cols":..}}` from the client; `{"session":<id>}` first from the server,
/// and last `{"exit":{..}}`, `{"taken_over":true}`, or `{"error":..}`, after which it closes.
async fn terminal<B: Backend + 'static>(
    State(shared): State<Arc<Shared<B>>>,
    Path(name): Path<String>,
    Query(opening): Query<Opening>,
    upgrade: WebSocketUpgrade,
) -> Response {
    let container = match running(&shared, &name).await {
        Ok(container) => container,
        Err(refused) => return refused.into_response(),
    };
    let size = Size {
        rows: opening.rows.unwrap_or(24).max(1),
        cols: opening.cols.unwrap_or(80).max(1),
    };
    let start = match (opening.session, opening.watch == Some(true)) {
        (Some(id), true) => Start::Watch(id),
        (Some(id), false) => Start::Attach(id),
        (None, _) => {
            // The shell and Claude Code both start in the Workspace's folder, the container's
            // working folder.
            let cwd = match shared.backend.inspect(&container).await {
                Ok(info) => info.working_dir,
                Err(e) => return error(StatusCode::BAD_GATEWAY, e),
            };
            let command = if opening.claude == Some(true) {
                match terminal_claude_args(&opening) {
                    Ok(args) => claude_argv(&shared.claude, &args),
                    Err(refused) => return error(StatusCode::BAD_REQUEST, refused),
                }
            } else {
                Vec::new()
            };
            Start::Open(command, cwd)
        }
    };
    upgrade.on_upgrade(move |socket| run_terminal(socket, shared, container, size, start))
}

/// What a terminal's WebSocket connects to: a new terminal Session, or one that runs.
enum Start {
    Open(Vec<String>, String),
    Attach(u64),
    Watch(u64),
}

/// `GET /api/v1/workspaces/{name}/sessions`: the Sessions of the running Workspace `name`, by id
/// (API-sessions-resume-where-stopped §8, §9).
async fn sessions<B: Backend>(
    State(shared): State<Arc<Shared<B>>>,
    Path(name): Path<String>,
) -> Response {
    let (mut connection, _) = match connection(&shared, &name).await {
        Ok(opened) => opened,
        Err(refused) => return refused.into_response(),
    };
    match connection.sessions().await {
        Ok(list) => axum::Json(
            list.into_iter()
                .map(|info| {
                    serde_json::json!({
                        "id": info.id,
                        "kind": info.kind,
                        "command": info.command,
                        "started": info.started,
                        "attached": info.attached,
                        "watchers": info.watchers,
                        "exit": info.exit.map(|e| serde_json::json!({
                            "code": e.code, "signal": e.signal
                        })),
                    })
                })
                .collect::<Vec<_>>(),
        )
        .into_response(),
        Err(e) => client_error(e),
    }
}

/// Whether a removal or a stop goes on although Sessions run.
#[derive(Deserialize)]
struct Ending {
    force: Option<bool>,
}

/// The Workspace `name`, which a removal or a stop may end. Without `force`, one in which Sessions
/// run is answered with `409` and them; `does` says what `force` does to it.
async fn may_end<B: Backend>(
    shared: &Arc<Shared<B>>,
    name: &str,
    ending: &Ending,
    does: &str,
) -> Result<workspace::Workspace, Box<Response>> {
    let found = match workspace::find(&shared.backend, name).await {
        Ok(found) => found,
        Err(e @ brood_core::CoreError::Workspace(_)) => {
            return Err(Box::new(error(StatusCode::NOT_FOUND, e.to_string())));
        }
        Err(e) => return Err(Box::new(error(StatusCode::BAD_GATEWAY, e.to_string()))),
    };
    if ending.force == Some(true) || !matches!(found.state.as_str(), "running" | "paused") {
        return Ok(found);
    }
    let refused = |why: String, sessions: Vec<serde_json::Value>| {
        let body = serde_json::json!({ "error": why, "sessions": sessions });
        Err(Box::new(
            (StatusCode::CONFLICT, axum::Json(body)).into_response(),
        ))
    };
    let listed = if found.state == "paused" {
        Err("it is paused".to_string())
    } else {
        let open = async {
            let opened = connection(shared, name).await;
            opened.map(|(connection, _)| connection).map_err(|r| r.1)
        };
        brood_client::running_sessions(shared.list_wait, open).await
    };
    let listed = match listed {
        Ok(listed) => listed,
        Err(e) => {
            return refused(
                format!("cannot list the Sessions of '{name}': {e}; force=true {does} it anyway"),
                Vec::new(),
            );
        }
    };
    let sessions: Vec<_> = listed
        .into_iter()
        .map(|s| serde_json::json!({ "id": s.id, "kind": s.kind, "command": s.command }))
        .collect();
    if sessions.is_empty() {
        return Ok(found);
    }
    refused(
        format!("Sessions run in '{name}'; force=true {does} it with them"),
        sessions,
    )
}

/// `POST /api/v1/workspaces/{name}/stop?force=<bool>`: stops the Workspace's container with all it
/// runs, and keeps the container; one that does not run stays as it is, and `ran` says which. Where
/// Sessions run in it
/// and `force` is not `true`, it answers `409` with them and stops nothing.
async fn stop<B: Backend>(
    State(shared): State<Arc<Shared<B>>>,
    Path(name): Path<String>,
    Query(ending): Query<Ending>,
) -> Response {
    let found = match may_end(&shared, &name, &ending, "stops").await {
        Ok(found) => found,
        Err(refused) => return *refused,
    };
    match workspace::stop(&shared.backend, &found).await {
        Ok(ran) => axum::Json(serde_json::json!({
            "stopped": name,
            "container": found.container,
            "ran": ran,
        }))
        .into_response(),
        Err(e) => error(StatusCode::BAD_GATEWAY, e.to_string()),
    }
}

/// `DELETE /api/v1/workspaces/{name}?force=<bool>`: removes the Workspace's container with all it
/// runs, and keeps its clone or host folder (G-14). Where Sessions run in it and `force` is not
/// `true`, it answers `409` with them and removes nothing.
async fn remove<B: Backend>(
    State(shared): State<Arc<Shared<B>>>,
    Path(name): Path<String>,
    Query(ending): Query<Ending>,
) -> Response {
    if let Err(refused) = may_end(&shared, &name, &ending, "removes").await {
        return *refused;
    }
    // The host's variables of the settings name the file, as they name every host path.
    let file = match workspace::current_file_in(
        (shared.env)("XDG_STATE_HOME").map(Into::into),
        (shared.env)("HOME").map(Into::into),
    ) {
        Ok(file) => file,
        Err(e) => return error(StatusCode::INTERNAL_SERVER_ERROR, e.to_string()),
    };
    match workspace::remove(&shared.backend, &name, &file).await {
        Ok(removed) => axum::Json(serde_json::json!({
            "removed": name,
            "container": removed.container,
            "source": removed.source,
        }))
        .into_response(),
        Err(e) => error(StatusCode::BAD_GATEWAY, e.to_string()),
    }
}

/// The signal that ends a Session, by name or number; `TERM` where none is given.
#[derive(Deserialize, Default)]
struct Kill {
    signal: Option<String>,
}

/// `POST /api/v1/workspaces/{name}/sessions/{id}/kill`, with an optional body
/// `{"signal":"KILL"}`: sends a signal to the process group of a Session, `SIGTERM` by default,
/// without an attach (API-sessions-resume-where-stopped §7, §10).
async fn kill<B: Backend>(
    State(shared): State<Arc<Shared<B>>>,
    Path((name, id)): Path<(String, u64)>,
    Body(body): Body,
) -> Response {
    let request: Kill = if body.is_empty() {
        Kill::default()
    } else {
        match serde_json::from_slice(&body) {
            Ok(request) => request,
            Err(e) => {
                return error(
                    StatusCode::BAD_REQUEST,
                    format!("not a signal request: {e}"),
                );
            }
        }
    };
    let name_of = request.signal.as_deref().unwrap_or("TERM");
    let number = match brood_client::signal_number(name_of) {
        Ok(number) => number,
        Err(e) => return error(StatusCode::BAD_REQUEST, e),
    };
    let (mut connection, _) = match connection(&shared, &name).await {
        Ok(opened) => opened,
        Err(refused) => return refused.into_response(),
    };
    match connection.kill(id, number).await {
        Ok(()) => {
            axum::Json(serde_json::json!({ "session": id, "signal": number })).into_response()
        }
        Err(e) => client_error(e),
    }
}

/// Which process Session a process WebSocket attaches to.
#[derive(Deserialize)]
struct ProcessQuery {
    session: u64,
    /// Watch the Session in place of attaching to it.
    watch: Option<bool>,
}

/// `GET /api/v1/workspaces/{name}/process?session=<id>`: a WebSocket attached to a process Session
/// of the running Workspace `name`. The server sends text JSON: `{"session":<id>}` first, then
/// `{"stdout":".."}` and `{"stderr":".."}` as the command printed them, the kept output first,
/// and last `{"exit":{..}}`, `{"taken_over":true}`, or `{"error":..}`, then closes. The client
/// sends binary messages as the command's input, and text `{"signal":<number>}`. Closing the
/// socket detaches; the command runs on.
async fn process<B: Backend + 'static>(
    State(shared): State<Arc<Shared<B>>>,
    Path(name): Path<String>,
    Query(query): Query<ProcessQuery>,
    upgrade: WebSocketUpgrade,
) -> Response {
    let container = match running(&shared, &name).await {
        Ok(container) => container,
        Err(refused) => return refused.into_response(),
    };
    let watch = query.watch == Some(true);
    upgrade.on_upgrade(move |socket| run_process(socket, shared, container, query.session, watch))
}

/// The text of a stream's bytes, which holds back a character split across two chunks until its
/// last byte came.
#[derive(Default)]
struct Utf8Carry(Vec<u8>);

impl Utf8Carry {
    fn text(&mut self, data: &[u8]) -> String {
        self.0.extend_from_slice(data);
        let whole = match std::str::from_utf8(&self.0) {
            Ok(_) => self.0.len(),
            // Only an incomplete character at the end waits; a wrong byte goes as U+FFFD.
            Err(e) if e.error_len().is_none() => e.valid_up_to(),
            Err(_) => self.0.len(),
        };
        let rest = self.0.split_off(whole);
        let text = String::from_utf8_lossy(&self.0).into_owned();
        self.0 = rest;
        text
    }
}

/// A message the client sends on a process WebSocket as text.
#[derive(Deserialize)]
struct ProcessControl {
    signal: Option<i32>,
}

async fn run_process<B: Backend>(
    mut socket: WebSocket,
    shared: Arc<Shared<B>>,
    container: String,
    id: u64,
    watch: bool,
) {
    let text = |value: serde_json::Value| Message::Text(value.to_string().into());
    let opened = async {
        let tunnel = open_tunnel(&shared.backend, &container, &shared.servers)
            .await
            .map_err(|e| e.to_string())?;
        let mut connection = Connection::connect(tunnel)
            .await
            .map_err(|e| e.to_string())?;
        let process = if watch {
            connection.watch_process(id).await
        } else {
            connection.attach_process(id).await
        }
        .map_err(|e| e.to_string())?;
        Ok::<_, String>((connection, process))
    }
    .await;
    // The connection holds the tunnel to the Brood Server while the socket is open.
    let (_connection, mut process) = match opened {
        Ok(opened) => opened,
        Err(e) => {
            let _ = socket.send(text(serde_json::json!({ "error": e }))).await;
            return;
        }
    };
    if socket
        .send(text(serde_json::json!({ "session": id })))
        .await
        .is_err()
    {
        return;
    }
    let control = process.control();
    let (mut out, mut err) = (Utf8Carry::default(), Utf8Carry::default());
    loop {
        tokio::select! {
            message = socket.recv() => match message {
                Some(Ok(Message::Binary(data))) => {
                    if control.write(&data).await.is_err() {
                        break;
                    }
                }
                Some(Ok(Message::Text(body))) => {
                    if let Ok(ProcessControl { signal: Some(number) }) = serde_json::from_str(&body)
                        && control.signal(number).await.is_err()
                    {
                        break;
                    }
                }
                Some(Ok(Message::Close(_))) | None | Some(Err(_)) => break,
                Some(Ok(_)) => {}
            },
            event = process.next() => {
                let (message, last) = match event {
                    Ok(Some(ProcessEvent::Stdout(data))) => {
                        (serde_json::json!({ "stdout": out.text(&data) }), false)
                    }
                    Ok(Some(ProcessEvent::Stderr(data))) => {
                        (serde_json::json!({ "stderr": err.text(&data) }), false)
                    }
                    Ok(Some(ProcessEvent::Exit(status))) => (
                        serde_json::json!({
                            "exit": { "code": status.code, "signal": status.signal }
                        }),
                        true,
                    ),
                    Ok(Some(ProcessEvent::TakenOver)) => {
                        (serde_json::json!({ "taken_over": true }), true)
                    }
                    Ok(None) | Err(_) => break,
                };
                if socket.send(text(message)).await.is_err() || last {
                    break;
                }
            },
        }
    }
    let _ = socket.send(Message::Close(None)).await;
}

/// The container of the running Workspace `name`, or the refusal: 404 for a name no Workspace
/// has, 409 for one that is not running, 502 for an engine that failed.
async fn running<B: Backend>(shared: &Shared<B>, name: &str) -> Result<String, Refusal> {
    let found = found(shared, name).await?;
    if found.state != "running" {
        return Err(Refusal(
            StatusCode::CONFLICT,
            format!("the Workspace '{name}' is {}", found.state),
        ));
    }
    Ok(found.container)
}

/// The Workspace `name`, running or not, or the refusal: 404 for a name no Workspace has, 502 for
/// an engine that failed.
async fn found<B: Backend>(
    shared: &Shared<B>,
    name: &str,
) -> Result<workspace::Workspace, Refusal> {
    workspace::find(&shared.backend, name)
        .await
        .map_err(|e| match e {
            brood_core::CoreError::Workspace(_) => Refusal(StatusCode::NOT_FOUND, e.to_string()),
            _ => Refusal(StatusCode::BAD_GATEWAY, e.to_string()),
        })
}

/// A refusal before a call reaches the Brood Server: its status and message.
struct Refusal(StatusCode, String);

impl IntoResponse for Refusal {
    fn into_response(self) -> Response {
        error(self.0, self.1)
    }
}

/// A connection with the Brood Server of the running Workspace `name`, and its folder.
async fn connection<B: Backend>(
    shared: &Shared<B>,
    name: &str,
) -> Result<(Connection, String), Refusal> {
    let container = running(shared, name).await?;
    connection_to(shared, &container).await
}

/// A Connection to the Brood Server of the running `container`, with its working folder.
async fn connection_to<B: Backend>(
    shared: &Shared<B>,
    container: &str,
) -> Result<(Connection, String), Refusal> {
    let bad = |e: &dyn std::fmt::Display| Refusal(StatusCode::BAD_GATEWAY, e.to_string());
    let folder = shared
        .backend
        .inspect(container)
        .await
        .map_err(|e| bad(&e))?
        .working_dir;
    let tunnel = open_tunnel(&shared.backend, container, &shared.servers)
        .await
        .map_err(|e| bad(&e))?;
    let connection = Connection::connect(tunnel).await.map_err(|e| bad(&e))?;
    Ok((connection, folder))
}

async fn run_terminal<B: Backend>(
    mut socket: WebSocket,
    shared: Arc<Shared<B>>,
    container: String,
    size: Size,
    start: Start,
) {
    let opened = async {
        let tunnel = open_tunnel(&shared.backend, &container, &shared.servers)
            .await
            .map_err(|e| e.to_string())?;
        let mut connection = Connection::connect(tunnel)
            .await
            .map_err(|e| e.to_string())?;
        let terminal = match start {
            Start::Open(command, cwd) => {
                connection
                    .terminal_running(TERM, size, &command, &cwd)
                    .await
            }
            Start::Attach(id) => connection.attach(id, size).await,
            Start::Watch(id) => connection.watch(id, size).await,
        }
        .map_err(|e| e.to_string())?;
        Ok::<_, String>((connection, terminal))
    }
    .await;
    // The connection holds the tunnel to the Brood Server while the terminal runs.
    let (_connection, mut terminal) = match opened {
        Ok(opened) => opened,
        Err(e) => {
            let _ = socket
                .send(Message::Text(
                    serde_json::json!({ "error": e }).to_string().into(),
                ))
                .await;
            return;
        }
    };
    // The client learns which Session it is attached to, first.
    let named = serde_json::json!({ "session": terminal.id() });
    if socket
        .send(Message::Text(named.to_string().into()))
        .await
        .is_err()
    {
        return;
    }
    // What the client types goes to the terminal from a task of its own, so that a shell that
    // does not read stops only its input, never its output.
    let (typed, mut queue) = tokio::sync::mpsc::unbounded_channel::<Typed>();
    let keys = terminal.keys();
    tokio::spawn(async move {
        while let Some(input) = queue.recv().await {
            let sent = match input {
                Typed::Data(data) => keys.write(&data).await,
                Typed::Resize(size) => keys.resize(size).await,
            };
            if sent.is_err() {
                break;
            }
        }
    });
    loop {
        tokio::select! {
            message = socket.recv() => match message {
                Some(Ok(Message::Binary(data))) => {
                    if typed.send(Typed::Data(data.to_vec())).is_err() {
                        break;
                    }
                }
                Some(Ok(Message::Text(text))) => {
                    if let Ok(Control { resize: Some(r) }) = serde_json::from_str(&text) {
                        let size = Size { rows: r.rows.max(1), cols: r.cols.max(1) };
                        if typed.send(Typed::Resize(size)).is_err() {
                            break;
                        }
                    }
                }
                Some(Ok(Message::Close(_))) | None | Some(Err(_)) => break,
                Some(Ok(_)) => {}
            },
            event = terminal.next() => match event {
                Ok(Some(Event::Output(data))) => {
                    if socket.send(Message::Binary(data.into())).await.is_err() {
                        break;
                    }
                }
                Ok(Some(Event::Exit(status))) => {
                    let exit = serde_json::json!({
                        "exit": { "code": status.code, "signal": status.signal }
                    });
                    let _ = socket.send(Message::Text(exit.to_string().into())).await;
                    break;
                }
                // Another client attached to the Session, which runs on there
                // (API-sessions-resume-where-stopped §3).
                Ok(Some(Event::TakenOver)) => {
                    let notice = serde_json::json!({ "taken_over": true });
                    let _ = socket.send(Message::Text(notice.to_string().into())).await;
                    break;
                }
                Ok(None) | Err(_) => break,
            },
        }
    }
    let _ = socket.send(Message::Close(None)).await;
}

#[cfg(test)]
mod tests {
    #[test]
    fn no_two_uploads_get_one_time() {
        //! Verifies: API-uploads-written-into-workspace
        let times: Vec<u64> = (0..1000).map(|_| super::upload_time()).collect();
        assert!(times.windows(2).all(|pair| pair[0] < pair[1]));
    }

    #[test]
    fn under_the_hosts_own_network_no_found_port_is_forwarded() {
        //! Verifies: API-forwards-held-by-one-daemon G-18
        let attributes = brood_core::PortsAttributes::default();
        assert_eq!(
            crate::found_rule(&attributes, false, 3000).auto,
            brood_client::forward::Auto::Notify
        );
        assert_eq!(
            crate::found_rule(&attributes, true, 3000).auto,
            brood_client::forward::Auto::Ignore
        );
    }

    use super::Utf8Carry;

    #[test]
    fn a_character_split_across_chunks_comes_whole() {
        let mut carry = Utf8Carry::default();
        let bytes = "ä€".as_bytes();
        assert_eq!(carry.text(&bytes[..1]), "");
        assert_eq!(carry.text(&bytes[1..3]), "ä");
        assert_eq!(carry.text(&bytes[3..]), "€");
        // A byte that starts no character goes as U+FFFD at once.
        assert_eq!(carry.text(&[b'a', 0xff, b'b']), "a\u{fffd}b");
    }
}
