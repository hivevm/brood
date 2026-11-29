//! The local HTTP and WebSocket API of `brood serve`, and the web UI as one client of it
//! (API-ui-through-local-http-api). Every endpoint and stream is described in `docs/API.md`.
//!
//! The server listens on the loopback address alone, and every request carries the token of
//! this start, by a query parameter, a cookie, or an `Authorization` header. A request without
//! it, or from a foreign `Origin`, is refused with 401 before anything else happens.

use std::net::{Ipv4Addr, SocketAddr};
use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;

use axum::Router;
use axum::extract::ws::{Message, WebSocket, WebSocketUpgrade};
use axum::extract::{Path, Query, Request, State};
use axum::http::{HeaderValue, StatusCode, header};
use axum::middleware::{self, Next};
use axum::response::{IntoResponse, Response};
use axum::routing::get;
use brood_client::{Event, Session, Size};
use brood_core::workspace::{self, Workspace};
use brood_core::{Backend, open_tunnel};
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
        "/style.css",
        "text/css; charset=utf-8",
        include_bytes!("../web/style.css"),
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
];

/// What every handler shares.
struct Shared<B> {
    backend: B,
    server_dir: PathBuf,
    token: String,
    /// The origins a browser sends from the server's own pages.
    origins: [String; 2],
    /// The `Host` headers a request to this server sends; a rebound name sends another.
    hosts: [String; 2],
    /// The name of this server's cookie.
    cookie: String,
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

/// Serves the API and the web UI on `listener` until the process ends, reaching Workspaces
/// through `backend` and placing the Brood Server from `server_dir`.
pub async fn serve<B: Backend + 'static>(
    listener: TcpListener,
    backend: B,
    server_dir: PathBuf,
    token: String,
) -> std::io::Result<()> {
    let app = router(&listener, backend, server_dir, token)?;
    axum::serve(listener, app).await
}

/// The routes of the API and the web UI, behind the check of token and origin.
pub fn router<B: Backend + 'static>(
    listener: &TcpListener,
    backend: B,
    server_dir: PathBuf,
    token: String,
) -> std::io::Result<Router> {
    let port = listener.local_addr()?.port();
    let shared = Arc::new(Shared {
        backend,
        server_dir,
        token,
        origins: [
            format!("http://127.0.0.1:{port}"),
            format!("http://localhost:{port}"),
        ],
        hosts: [format!("127.0.0.1:{port}"), format!("localhost:{port}")],
        cookie: format!("{COOKIE}{port}"),
    });
    let mut app = Router::new()
        .route("/api/v1/workspaces", get(list::<B>))
        .route("/api/v1/events", get(events::<B>))
        .route("/api/v1/workspaces/{name}/terminal", get(terminal::<B>));
    for (path, kind, body) in FILES {
        app = app.route(path, get(move || async move { file(kind, body) }));
    }
    Ok(app
        .layer(middleware::from_fn_with_state(shared.clone(), guard::<B>))
        .with_state(shared))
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
}

impl From<Workspace> for WorkspaceView {
    fn from(w: Workspace) -> Self {
        Self {
            name: w.name,
            source: w.source,
            state: w.state,
            container: w.container,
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

async fn workspaces<B: Backend>(backend: &B) -> Result<Vec<WorkspaceView>, String> {
    workspace::list(backend)
        .await
        .map(|list| list.into_iter().map(Into::into).collect())
        .map_err(|e| e.to_string())
}

/// `GET /api/v1/workspaces`: every Workspace, by name.
async fn list<B: Backend>(State(shared): State<Arc<Shared<B>>>) -> Response {
    match workspaces(&shared.backend).await {
        Ok(list) => axum::Json(list).into_response(),
        Err(e) => error(StatusCode::BAD_GATEWAY, e),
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
        let now = workspaces(&shared.backend).await;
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

/// `GET /api/v1/workspaces/{name}/terminal?rows=&cols=`: a WebSocket to the login shell of the
/// running Workspace `name`. Binary messages carry the terminal's bytes both ways; text messages
/// carry JSON: `{"resize":{"rows":..,"cols":..}}` from the client, `{"exit":{..}}` or
/// `{"error":..}` from the server, which then closes.
async fn terminal<B: Backend + 'static>(
    State(shared): State<Arc<Shared<B>>>,
    Path(name): Path<String>,
    Query(opening): Query<Opening>,
    upgrade: WebSocketUpgrade,
) -> Response {
    let found = match workspace::find(&shared.backend, &name).await {
        Ok(found) => found,
        // A name no Workspace has, or an engine that failed to answer.
        Err(e @ brood_core::CoreError::Workspace(_)) => return error(StatusCode::NOT_FOUND, e),
        Err(e) => return error(StatusCode::BAD_GATEWAY, e),
    };
    if found.state != "running" {
        return error(
            StatusCode::CONFLICT,
            format!("the Workspace '{name}' is {}", found.state),
        );
    }
    let size = Size {
        rows: opening.rows.unwrap_or(24).max(1),
        cols: opening.cols.unwrap_or(80).max(1),
    };
    upgrade.on_upgrade(move |socket| run_terminal(socket, shared, found.container, size))
}

async fn run_terminal<B: Backend>(
    mut socket: WebSocket,
    shared: Arc<Shared<B>>,
    container: String,
    size: Size,
) {
    let opened = async {
        let tunnel = open_tunnel(&shared.backend, &container, &shared.server_dir)
            .await
            .map_err(|e| e.to_string())?;
        let mut session = Session::connect(tunnel).await.map_err(|e| e.to_string())?;
        let terminal = session
            .terminal_running(TERM, size, &[], "")
            .await
            .map_err(|e| e.to_string())?;
        Ok::<_, String>((session, terminal))
    }
    .await;
    // The session holds the connection to the Brood Server while the terminal runs.
    let (_session, mut terminal) = match opened {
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
                Ok(None) | Err(_) => break,
            },
        }
    }
    let _ = socket.send(Message::Close(None)).await;
}
