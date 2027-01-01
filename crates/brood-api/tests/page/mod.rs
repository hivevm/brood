//! The page of the web UI in a headless Chromium, driven over the DevTools protocol.
//!
//! A test asks the page by a JavaScript expression and waits until it holds. Without a browser the
//! tests say that they skipped; in CI, where `CI` is set, they fail, so that none is skipped there
//! unseen.

use std::io::{BufRead, BufReader};
use std::process::{Child, Command, Stdio};
use std::time::Duration;

use futures_util::{SinkExt, StreamExt};
use serde_json::{Value, json};
use tokio_tungstenite::tungstenite::Message;

use super::{
    FIRST, Fake, SECOND, Served, TWO, conversations, wait, with_others, with_volumes_and_networks,
};

mod navigation;

type Socket =
    tokio_tungstenite::WebSocketStream<tokio_tungstenite::MaybeTlsStream<tokio::net::TcpStream>>;

/// How long the page may take until an expression holds, once it has loaded.
const WAIT: Duration = Duration::from_secs(20);

/// How long the browser may take to answer a call or to load the page: a bound that only fails a
/// run that hangs, since a loaded runner is slow and still answers.
const HANG: Duration = Duration::from_secs(120);

/// The browser the tests run, or `None` where there is none.
fn browser() -> Option<std::path::PathBuf> {
    let found = std::env::split_paths(&std::env::var_os("PATH")?)
        .flat_map(|dir| ["chromium", "google-chrome", "chromium-browser"].map(|b| dir.join(b)))
        .find(|path| path.is_file());
    assert!(
        found.is_some() || std::env::var_os("CI").is_none(),
        "no Chromium on the PATH, which CI needs"
    );
    found
}

/// One tab of a browser of its own, which ends with it.
struct Page {
    process: Child,
    profile: std::path::PathBuf,
    socket: Socket,
    session: Value,
    calls: u64,
    /// How long an expression may take to hold, `WAIT` unless a test sets another.
    wait: Duration,
    /// What the page logged as an error: an exception, an error of its console, or of the browser.
    errors: Vec<String>,
    /// The URL of each request of the page by its id, until a response arrives; a failed one says
    /// why.
    unanswered: std::collections::BTreeMap<String, String>,
    /// Whether the page loaded since it was opened, as the browser may say so before it answers
    /// the call that opened it.
    loaded: bool,
}

impl Drop for Page {
    fn drop(&mut self) {
        let _ = self.process.kill();
        let _ = self.process.wait();
        let _ = std::fs::remove_dir_all(&self.profile);
    }
}

impl Page {
    /// Opens the page of `served` as `brood serve` prints it, or `None` without a browser.
    async fn open(served: &Served, case: &str) -> Option<Self> {
        let url = format!("http://{}/?token={}", served.address, served.token);
        Self::open_url(&url, case).await
    }

    /// Opens `url`, or `None` without a browser.
    async fn open_url(url: &str, case: &str) -> Option<Self> {
        let Some(browser) = browser() else {
            eprintln!("skipped: no Chromium on the PATH");
            return None;
        };
        let profile =
            std::env::temp_dir().join(format!("brood-page-{}-{case}", std::process::id()));
        let mut process = Command::new(browser)
            // The page is the test's own, and a container lets no sandbox of Chromium's start.
            .args([
                "--headless=new",
                "--no-sandbox",
                "--disable-gpu",
                "--disable-dev-shm-usage",
                "--no-first-run",
                "--window-size=1200,700",
                "--remote-debugging-port=0",
            ])
            .arg(format!("--user-data-dir={}", profile.display()))
            .arg("about:blank")
            .stdout(Stdio::null())
            .stderr(Stdio::piped())
            .spawn()
            .unwrap();
        let mut lines = BufReader::new(process.stderr.take().unwrap()).lines();
        let address = lines
            .by_ref()
            .map_while(Result::ok)
            .find_map(|l| l.strip_prefix("DevTools listening on ").map(str::to_string))
            .expect("the browser names its address");
        // What it prints later is read too, or it would wait for a reader.
        std::thread::spawn(move || lines.for_each(drop));
        let (socket, _) = tokio_tungstenite::connect_async(&address).await.unwrap();
        let mut page = Self {
            process,
            profile,
            socket,
            session: Value::Null,
            calls: 0,
            wait: WAIT,
            errors: Vec::new(),
            unanswered: Default::default(),
            loaded: false,
        };
        // A blank tab first, so that what the page logs and asks for is heard from its start.
        let blank = json!({ "url": "about:blank" });
        let target = page.call("Target.createTarget", blank).await["targetId"].clone();
        let attach = json!({ "targetId": target, "flatten": true });
        page.session = page.call("Target.attachToTarget", attach).await["sessionId"].clone();
        for domain in ["Runtime", "Log", "Network", "Page"] {
            page.call(&format!("{domain}.enable"), json!({})).await;
        }
        // The page's own clock starts once its server answered and it loaded, however long that
        // took. A load of the blank tab is not the page's.
        page.loaded = false;
        let navigated = page.call("Page.navigate", json!({ "url": url })).await;
        let refused = &navigated["errorText"];
        assert!(refused.is_null(), "{url} did not open: {refused}");
        while !page.loaded {
            page.next("the load of the page").await;
        }
        Some(page)
    }

    /// Loads the page again, and waits until it loaded. A page that navigates while it is asked
    /// fails the question, so the reload is the browser's, not one of the page's scripts.
    async fn reload(&mut self) {
        self.loaded = false;
        self.call("Page.reload", json!({})).await;
        while !self.loaded {
            self.next("the load of the page again").await;
        }
    }

    /// The next message of the browser, which notes what it says of the page.
    async fn next(&mut self, waiting_for: &str) -> Value {
        loop {
            let message = tokio::time::timeout(HANG, self.socket.next())
                .await
                .unwrap_or_else(|_| panic!("{waiting_for} came not{}", self.report()))
                .unwrap()
                .unwrap();
            let Ok(text) = message.to_text() else {
                continue;
            };
            let Ok(message) = serde_json::from_str::<Value>(text) else {
                continue;
            };
            self.note(&message);
            return message;
        }
    }

    /// Keeps what an event says of the page's errors and requests.
    fn note(&mut self, event: &Value) {
        let params = &event["params"];
        let text = |v: &Value| {
            v.as_str()
                .map(str::to_string)
                .unwrap_or_else(|| v.to_string())
        };
        match event["method"].as_str() {
            Some("Page.loadEventFired") => self.loaded = true,
            Some("Runtime.exceptionThrown") => {
                let details = &params["exceptionDetails"];
                let description = &details["exception"]["description"];
                let said = if description.is_string() {
                    description
                } else {
                    &details["text"]
                };
                self.errors.push(text(said));
            }
            Some("Runtime.consoleAPICalled")
                if params["type"] == "error" || params["type"] == "assert" =>
            {
                let args = params["args"].as_array().into_iter().flatten();
                let said = args.map(|a| {
                    text(if a["value"].is_null() {
                        &a["description"]
                    } else {
                        &a["value"]
                    })
                });
                self.errors.push(said.collect::<Vec<_>>().join(" "));
            }
            Some("Log.entryAdded") if params["entry"]["level"] == "error" => {
                let entry = &params["entry"];
                self.errors
                    .push(format!("{} {}", text(&entry["text"]), text(&entry["url"])));
            }
            Some("Network.requestWillBeSent") => {
                let id = text(&params["requestId"]);
                self.unanswered.insert(id, text(&params["request"]["url"]));
            }
            Some("Network.responseReceived") => {
                self.unanswered.remove(&text(&params["requestId"]));
            }
            Some("Network.loadingFailed") => {
                let id = text(&params["requestId"]);
                if let Some(url) = self.unanswered.get_mut(&id) {
                    *url = format!("{url} ({})", text(&params["errorText"]));
                }
            }
            _ => {}
        }
    }

    /// What the page logged as an error, and the requests of it no response answered.
    fn report(&self) -> String {
        let unanswered: Vec<&String> = self.unanswered.values().collect();
        format!("\nerrors: {:?}\nunanswered: {unanswered:?}", self.errors)
    }

    async fn call(&mut self, method: &str, params: Value) -> Value {
        self.calls += 1;
        let mut call = json!({ "id": self.calls, "method": method, "params": params });
        if !self.session.is_null() {
            call["sessionId"] = self.session.clone();
        }
        self.socket
            .send(Message::text(call.to_string()))
            .await
            .unwrap();
        loop {
            let mut answer = self.next(&format!("an answer to {method}")).await;
            if answer["id"] == self.calls {
                assert!(answer["error"].is_null(), "{method}: {}", answer["error"]);
                return answer["result"].take();
            }
        }
    }

    /// What `expression` is in the page, or what it threw.
    async fn ask(&mut self, expression: &str) -> Result<Value, String> {
        let asked = json!({
            "expression": expression, "returnByValue": true, "awaitPromise": true, "userGesture": true,
        });
        let mut answer = self.call("Runtime.evaluate", asked).await;
        match answer.get("exceptionDetails") {
            Some(thrown) => Err(thrown.to_string()),
            None => Ok(answer["result"]["value"].take()),
        }
    }

    /// Runs `script`, which must not throw.
    async fn run(&mut self, script: &str) {
        self.ask(script)
            .await
            .unwrap_or_else(|e| panic!("{script}: {e}"));
    }

    /// Waits until `expression` is true. One that throws, as before the page is there, is not.
    async fn until(&mut self, expression: &str) {
        self.until_naming(expression, &[]).await;
    }

    /// `until`, whose failure names what each of `named`, expressions of the page, held then.
    async fn until_naming(&mut self, expression: &str, named: &[&str]) {
        let bound = self.wait;
        let mut last = Ok(Value::Null);
        let held = wait::within(bound, async || {
            last = self.ask(expression).await;
            (last == Ok(Value::Bool(true))).then_some(())
        })
        .await;
        if held.is_none() {
            let shown = self.ask("document.body.innerText").await;
            let mut held = String::new();
            for name in named {
                let value = self.ask(name).await;
                held.push_str(&format!("\n{name}: {value:?}"));
            }
            let report = self.report();
            panic!("never true: {expression}\nlast: {last:?}{held}\nshown: {shown:?}{report}");
        }
    }
}

/// The line of a transcript for one message, the `n`th of it.
fn line(n: usize, role: &str, text: &str) -> String {
    let content = match role {
        "assistant" => json!([{ "type": "text", "text": text }]),
        _ => json!(text),
    };
    let at = format!("2026-12-20T{:02}:{:02}:00.000Z", n / 60, n % 60);
    json!({
        "type": role, "uuid": format!("line-{n}"), "timestamp": at,
        "message": { "role": role, "content": content },
    })
    .to_string()
}

/// Opens the Workspace `alpha` and, in its chat, the menu of the conversations.
const OPEN_CHAT: &str = r#"
    document.querySelector('#workspaces [data-name="alpha"]').shadowRoot.querySelector('[part=main]').click();
    { const tabs = document.getElementById('tabs');
      const i = [...tabs.querySelectorAll(':scope > option')].findIndex((o) => o.value === 'claude');
      tabs.shadowRoot.querySelectorAll('[part~=tab]')[i].click(); }"#;
const OPEN_MENU: &str = r#"document.getElementById("conversations").click()"#;
const PROMPTS: &str = r##"[...document.querySelectorAll("#conversations-menu .prompt-entry")].map((b) => b.textContent)"##;

#[tokio::test(flavor = "multi_thread")]
async fn the_menu_of_the_conversations_goes_to_each_prompt_of_the_chat() {
    //! Verifies: API-conversations-listed-by-transcript G-35
    let (home, transcripts, claude) = conversations("page-prompts");
    // Long enough that the first part of 1 MiB does not hold the first prompts.
    let long = "A long answer. ".repeat(6000);
    let lines: Vec<String> = (0..40)
        .map(|n| match n % 2 {
            0 => line(n, "user", &format!("Prompt number {}", n / 2)),
            _ => line(n, "assistant", &long),
        })
        .collect();
    std::fs::write(
        transcripts.join(format!("{FIRST}.jsonl")),
        lines.join("\n") + "\n",
    )
    .unwrap();
    std::fs::write(home.join("agents.json"), "[]").unwrap();
    let served = Served::start_at(Fake::with(TWO), &claude, true, None, &home).await;
    let Some(mut page) = Page::open(&served, "prompts").await else {
        return;
    };
    page.until(r##"document.querySelector('#workspaces [data-name="alpha"]') !== null"##)
        .await;
    page.run(OPEN_CHAT).await;
    page.run(OPEN_MENU).await;
    let entry = format!(r#"document.querySelector('#conversations-menu [title="{FIRST}"]')"#);
    page.until(&format!("{entry} !== null")).await;
    // Of a conversation that is not the chat's, no prompt is listed.
    assert_eq!(page.ask(PROMPTS).await, Ok(json!([])));
    page.run(&format!("{entry}.click()")).await;
    page.until(r##"document.querySelectorAll("#history .message.user").length > 0"##)
        .await;

    page.run(OPEN_MENU).await;
    page.until(&format!(
        r#"{PROMPTS}.at(0) === "Show earlier prompts" && {PROMPTS}.at(-1) === "Prompt number 19""#
    ))
    .await;
    page.run(r##"document.querySelector(".earlier-prompts").click()"##)
        .await;
    page.until(&format!(r#"{PROMPTS}[0] === "Prompt number 0""#))
        .await;
    assert_eq!(page.ask(&format!("{PROMPTS}.length")).await, Ok(json!(20)));

    page.run(r##"[...document.querySelectorAll(".prompt-entry")].find((b) => b.textContent === "Prompt number 3").click()"##)
        .await;
    page.until(
        r##"(() => {
            const bubble = [...document.querySelectorAll("#history .bubble")].find((b) => b.textContent === "Prompt number 3");
            const [at, box] = [bubble, document.getElementById("chat")].map((n) => n.getBoundingClientRect());
            return at.top >= box.top && at.top < box.top + 100 && !document.querySelector("#conversations-menu:popover-open");
        })()"##,
    )
    .await;
}

const START: &str = r##"(() => {
    const on = (id) => document.getElementById(id).checked;
    return [on("install-gh"), on("install-claude"), on("start-remote")];
})()"##;

/// Types `url` into the field of the Git URL.
fn typed(url: &str) -> String {
    format!(
        r##"(() => {{
            const from = document.getElementById("clone-from");
            from.value = "{url}";
            from.dispatchEvent(new Event("input"));
        }})()"##
    )
}

#[tokio::test(flavor = "multi_thread")]
async fn the_start_dialog_asks_what_to_install_and_tells_the_logins_it_does_not_ask_for() {
    //! Verifies: SEC-logins-host-or-none-chosen OPS-programs-current-from-host-copies G-30
    let (home, _, claude) = conversations("page-start");
    std::fs::create_dir_all(home.join(".config/brood")).unwrap();
    std::fs::write(
        home.join(".config/brood/settings.json"),
        r#"{ "start.gh": false, "logins.trusted": { "example.com/me/*": "host:gh" } }"#,
    )
    .unwrap();
    let served = Served::start_at(Fake::with(TWO), &claude, true, None, &home).await;
    let Some(mut page) = Page::open(&served, "start").await else {
        return;
    };
    page.until(r#"document.getElementById("new") !== null && document.readyState === "complete""#)
        .await;
    // What the page sends to the start is kept, and nothing starts.
    page.run("window.sent = []; WebSocket.prototype.send = function (text) { sent.push(JSON.parse(text)); }")
        .await;
    page.run(r#"document.getElementById("new").click()"#).await;
    // Each switch stands as its setting, and the logins are told, not asked for.
    page.until(&format!("JSON.stringify({START}) === '[false,true,false]'"))
        .await;
    let note = "document.getElementById('logins-note').textContent";
    page.until(&format!(
        "{note} === 'Claude Code gets the login of this host, and GitHub gets no login.'"
    ))
    .await;
    // A folder whose repository has a GitHub remote gets gh's login by `logins.gh` `auto`.
    let repository = home.join("on-github");
    std::fs::create_dir_all(repository.join(".git")).unwrap();
    std::fs::write(
        repository.join(".git/config"),
        "[remote \"origin\"]\n\turl = git@github.com:me/app.git\n",
    )
    .unwrap();
    let folder = |path: &str| {
        format!(
            "(() => {{ const f = document.getElementById('folder'); f.value = {path:?}; \
             f.dispatchEvent(new Event('input')); }})()"
        )
    };
    page.run(&folder(repository.to_str().unwrap())).await;
    page.until(&format!(
        "{note}.startsWith('Claude Code gets the login of this host, and GitHub gets the login of \
         this host.') && {note}.includes('GitHub remote origin (git@github.com:me/app.git)')"
    ))
    .await;
    // The switch of gh's login stands as the remote gives it; turned, the start names the whole
    // choice.
    // Offered is drawn, not merely not hidden by its attribute.
    let row = "document.getElementById('start-gh-login').checkVisibility()";
    let gh_on = "document.getElementById('start-gh-login').checked";
    assert_eq!(
        page.ask(&format!("{row} && {gh_on}")).await,
        Ok(json!(true))
    );
    page.run("document.getElementById('start-gh-login').click()")
        .await;
    page.until(&format!(
        "{note}.includes('GitHub gets no login') && {note}.includes('You chose')"
    ))
    .await;
    let submitted = r#"document.getElementById("start").requestSubmit()"#;
    page.run(submitted).await;
    let sent_last = "sent.filter((m) => m.source).at(-1)";
    page.until(&format!("{sent_last}?.source.includes('on-github')"))
        .await;
    assert_eq!(
        page.ask(&format!("{sent_last}.logins")).await,
        Ok(json!("host:claude"))
    );
    // Left as it stands, or turned back to it, the switch names no choice, and Brood decides.
    let sent_count = "sent.filter((m) => m.source).length";
    let untouched = async |page: &mut Page, turns: usize| {
        let before = page.ask(sent_count).await.unwrap();
        for _ in 0..turns {
            page.run("document.getElementById('start-gh-login').click()")
                .await;
        }
        page.run(r#"document.getElementById("start").requestSubmit()"#)
            .await;
        page.until(&format!("{sent_count} > {before}")).await;
        assert_eq!(
            page.ask(&format!("'logins' in {sent_last}")).await,
            Ok(json!(false)),
            "{turns}"
        );
        page.run(r#"document.getElementById("new").click()"#).await;
    };
    for turns in [0, 2] {
        // A folder of its own each: a start of one that still starts only shows that start.
        let again = home.join(format!("on-github-{turns}"));
        std::fs::create_dir_all(again.join(".git")).unwrap();
        std::fs::copy(repository.join(".git/config"), again.join(".git/config")).unwrap();
        page.run(r#"document.getElementById("new").click()"#).await;
        page.run(&folder(again.to_str().unwrap())).await;
        page.until(&format!(
            "{note}.includes('GitHub remote origin') && {row} && {gh_on}"
        ))
        .await;
        untouched(&mut page, turns).await;
    }
    // Without a GitHub remote, it is off and says that none was found.
    let elsewhere = home.join("elsewhere");
    std::fs::create_dir_all(elsewhere.join(".git")).unwrap();
    std::fs::write(
        elsewhere.join(".git/config"),
        "[remote \"origin\"]\n\turl = https://example.com/me/app.git\n",
    )
    .unwrap();
    page.run(&folder(elsewhere.to_str().unwrap())).await;
    page.until(&format!(
        "{note}.includes('No GitHub remote') && {row} && !{gh_on}"
    ))
    .await;
    page.run(&folder("")).await;
    // A trusted source gives what its entry says, with the switch preset by it, and any other
    // repository nothing, without a switch.
    page.run(&typed("https://example.com/me/app.git")).await;
    page.until(&format!(
        "{note}.startsWith('Claude Code gets no login, and GitHub gets the login of this host.') \
         && {note}.includes('example.com/me/*') && {row} && {gh_on}"
    ))
    .await;
    untouched(&mut page, 0).await;
    page.run(&typed("https://example.com/other/app.git")).await;
    page.until(&format!(
        "{note}.includes('GitHub gets no login') && {note}.includes('no trusted source') \
         && document.getElementById('start-remote').disabled && !({row})"
    ))
    .await;
    let submit = r#"document.getElementById("start").requestSubmit()"#;
    page.run(submit).await;
    let last = "sent.filter((m) => m.source).at(-1)";
    page.until(&format!("{last}?.source.includes('other')"))
        .await;
    // Left as they were, the switches name nothing, and Brood decides.
    for left in ["logins", "gh", "claude"] {
        let named = page.ask(&format!("{left:?} in {last}")).await;
        assert_eq!(named, Ok(json!(false)), "{left}");
    }

    // What the user switches holds for this start alone, and still names no login.
    page.run(r#"document.getElementById("new").click()"#).await;
    page.run(&typed("https://example.com/other/lib2.git")).await;
    for id in ["install-gh", "install-claude"] {
        page.run(&format!("document.getElementById('{id}').click()"))
            .await;
    }
    page.run(submit).await;
    page.until(&format!("{last}?.source.includes('lib2')"))
        .await;
    assert_eq!(
        page.ask(&format!(
            "JSON.stringify([{last}.gh, {last}.claude, 'logins' in {last}])"
        ))
        .await,
        Ok(json!("[true,false,false]"))
    );
    page.run(r#"document.getElementById("new").click()"#).await;
    page.until(&format!("JSON.stringify({START}) === '[false,true,false]'"))
        .await;

    // Remote Control needs Claude Code.
    page.run("document.getElementById('install-claude').click(); document.getElementById('start-remote').click()")
        .await;
    page.until(&format!("JSON.stringify({START}) === '[false,true,true]'"))
        .await;

    // The way to the settings ends where the source's login is given.
    page.run(&typed("https://example.com/other/x.git")).await;
    page.run("document.getElementById('change-logins').click()")
        .await;
    page.until(
        "document.getElementById('settings').open && !document.getElementById('settings-sources').hidden",
    )
    .await;
}

#[tokio::test(flavor = "multi_thread")]
async fn the_start_form_shows_what_the_api_says_of_a_source_and_its_folder() {
    //! Verifies: API-ui-through-local-http-api ARC-workspace-paths-and-clone-targets
    let (home, _, claude) = conversations("page-start-preview");
    std::fs::create_dir_all(home.join(".config/brood")).unwrap();
    std::fs::write(
        home.join(".config/brood/settings.json"),
        r#"{ "start.cloneInto": "/src" }"#,
    )
    .unwrap();
    let served = Served::start_at(Fake::with(TWO), &claude, true, None, &home).await;
    let Some(mut page) = Page::open(&served, "start-preview").await else {
        return;
    };
    page.until(r#"document.getElementById("new") !== null && document.readyState === "complete""#)
        .await;
    page.run("window.sent = []; WebSocket.prototype.send = function (text) { sent.push(JSON.parse(text)); }")
        .await;
    page.run(r#"document.getElementById("new").click()"#).await;
    let from = "document.getElementById('clone-from')";
    let folder = "document.getElementById('folder')";
    // `foo` is a folder to `brood up`, so the form offers no clone of it, and fills in no folder.
    page.run(&typed("foo")).await;
    page.until(&format!(
        "{from}.matches(':invalid') && {folder}.value === '' \
         && !{folder}.supporting.startsWith('Clones')"
    ))
    .await;
    // A Git URL gets the folder of the setting, and a start as it stands names none.
    page.run(&typed("git@example.com:me/app.git")).await;
    page.until(&format!(
        "!{from}.matches(':invalid') && {folder}.value === '/src'"
    ))
    .await;
    page.run(r#"document.getElementById("start").requestSubmit()"#)
        .await;
    let last = "sent.filter((m) => m.source).at(-1)";
    page.until(&format!("{last}?.source === 'git@example.com:me/app.git'"))
        .await;
    assert_eq!(
        page.ask(&format!("{last}.into")).await,
        Ok(Value::Null),
        "the start names the folder the setting filled in"
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn a_start_submitted_at_once_waits_for_what_the_api_says_of_its_source() {
    //! Verifies: API-ui-through-local-http-api ARC-workspace-paths-and-clone-targets
    let (home, _, claude) = conversations("page-start-at-once");
    let served = Served::start_at(Fake::with(TWO), &claude, true, None, &home).await;
    let Some(mut page) = Page::open(&served, "start-at-once").await else {
        return;
    };
    page.until(r#"document.getElementById("new") !== null && document.readyState === "complete""#)
        .await;
    page.run("window.sent = []; WebSocket.prototype.send = function (text) { sent.push(JSON.parse(text)); }")
        .await;
    // Typed and submitted before any answer: a path in the field of the Git URL starts nothing.
    let at_once = |source: &str, folder: &str| {
        format!(
            "document.getElementById('new').click(); {}; \
             document.getElementById('folder').value = {folder:?}; \
             document.getElementById('start').requestSubmit()",
            typed(source)
        )
    };
    page.run(&at_once("/home/me/app", "/home/me/src")).await;
    // The answer to the text as typed marks the field as well: the submit has its answer once the
    // form is no longer busy.
    page.until(
        "!document.getElementById('start').hasAttribute('aria-busy') \
         && document.getElementById('clone-from').matches(':invalid')",
    )
    .await;
    assert_eq!(
        page.ask("sent.filter((m) => m.source).length").await,
        Ok(json!(0))
    );
    // A Git URL starts, and the start is named as Brood names the Workspace and its folder.
    // The folder lies below the test's scratch folder, whose links the start resolves, as it would
    // `/home` where that is a link.
    let src = super::scratch()
        .join("page-start-at-once/src")
        .display()
        .to_string();
    page.run(&at_once("https://example.com/me/app.git", &src))
        .await;
    let last = "sent.filter((m) => m.source).at(-1)";
    page.until(&format!(
        "{last}?.into === {src:?} \
         && document.getElementById('start-title').textContent === 'app' \
         && document.getElementById('start-source').textContent === {:?}",
        format!("{src}/app")
    ))
    .await;
    // A URL that names no repository has no name before the start says why.
    page.run(&at_once("https://example.com/", "")).await;
    page.until(&format!(
        "{last}?.source === 'https://example.com/' \
         && document.getElementById('start-title').textContent === 'https://example.com/'"
    ))
    .await;
}

#[tokio::test(flavor = "multi_thread")]
async fn a_start_of_a_local_folder_is_named_by_the_folder_brood_records() {
    //! Verifies: API-ui-through-local-http-api ARC-workspace-paths-and-clone-targets
    let (home, _, claude) = conversations("page-start-folder-link");
    // A stand-in for a host whose `/home` is a link to `/var/home`.
    let real = home.join("var-home/app");
    std::fs::create_dir_all(&real).unwrap();
    std::os::unix::fs::symlink(home.join("var-home"), home.join("home")).unwrap();
    let served = Served::start_at(Fake::with(TWO), &claude, true, None, &home).await;
    let Some(mut page) = Page::open(&served, "start-folder-link").await else {
        return;
    };
    page.until(r#"document.getElementById("new") !== null && document.readyState === "complete""#)
        .await;
    page.run("window.sent = []; WebSocket.prototype.send = function (text) { sent.push(JSON.parse(text)); }")
        .await;
    let typed = format!("{}/home/app/", home.display());
    page.run(&format!(
        "document.getElementById('new').click(); \
         document.getElementById('folder').value = {typed:?}; \
         document.getElementById('start').requestSubmit()"
    ))
    .await;
    // The start goes as typed, and is named by the folder its Workspace records.
    let last = "sent.filter((m) => m.source).at(-1)";
    page.until(&format!(
        "{last}?.source === {typed:?} \
         && document.getElementById('start-source').textContent === {:?}",
        real.display().to_string()
    ))
    .await;
}

#[tokio::test(flavor = "multi_thread")]
async fn a_start_submitted_again_before_the_answer_goes_by_the_last_submit() {
    //! Verifies: API-ui-through-local-http-api
    let (home, _, claude) = conversations("page-start-again");
    let served = Served::start_at(Fake::with(TWO), &claude, true, None, &home).await;
    let Some(mut page) = Page::open(&served, "start-again").await else {
        return;
    };
    page.until(r#"document.getElementById("new") !== null && document.readyState === "complete""#)
        .await;
    // The answers to the submits wait until the test lets each go; `answered` counts those the
    // form has had, once what it does with each has run.
    page.run(
        "window.sent = []; WebSocket.prototype.send = function (text) { sent.push(JSON.parse(text)); }; \
         window.held = []; window.answered = 0; window.holding = false; const asked = window.fetch; \
         window.fetch = (url, ...rest) => { \
           if (!holding || !String(url).includes('/api/v1/start/preview')) return asked(url, ...rest); \
           return new Promise((go) => held.push(go)).then(() => asked(url, ...rest)).then((response) => { \
             const json = response.json.bind(response); \
             response.json = () => json().then((body) => { setTimeout(() => answered++); return body; }); \
             return response; \
           }); \
         }",
    )
    .await;
    let submitted = |source: &str, folder: &str| {
        format!(
            "document.getElementById('new').click(); {}; \
             document.getElementById('folder').value = {folder:?}; \
             holding = true; document.getElementById('start').requestSubmit(); holding = false",
            typed(source)
        )
    };
    let starts = "sent.filter((m) => m.source)";
    // A path, and before its answer the Git URL meant: the URL starts.
    page.run(&submitted("/home/me/app", "/home/me/src")).await;
    page.run(&submitted("https://example.com/me/app.git", "/home/me/src"))
        .await;
    page.until("held.length === 2").await;
    page.run("held[0](); held[1]()").await;
    page.until(&format!(
        "answered === 2 && !document.getElementById('start').hasAttribute('aria-busy') \
         && {starts}.length === 1 && {starts}[0].source === 'https://example.com/me/app.git'"
    ))
    .await;
    // A Git URL, and before its answer a path: the answer to the URL, come last, starts nothing.
    page.run(&submitted("https://example.com/me/other.git", ""))
        .await;
    page.run(&submitted("/home/me/other", "/home/me/src")).await;
    page.until("held.length === 4").await;
    page.run("held[3]()").await;
    page.until("answered === 3").await;
    page.run("held[2]()").await;
    page.until("answered === 4 && !document.getElementById('start').hasAttribute('aria-busy')")
        .await;
    assert_eq!(
        page.ask(&format!(
            "[{starts}.length, document.getElementById('clone-from').matches(':invalid')]"
        ))
        .await,
        Ok(json!([1, true]))
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn a_start_refused_for_a_login_leads_to_the_section_that_gives_it() {
    //! Verifies: SEC-logins-host-or-none-chosen
    let (home, _, claude) = conversations("page-refused-login");
    std::fs::create_dir_all(home.join(".config/brood")).unwrap();
    std::fs::write(
        home.join(".config/brood/settings.json"),
        r#"{ "logins.gh": "off" }"#,
    )
    .unwrap();
    let served = Served::start_at(Fake::with(TWO), &claude, true, None, &home).await;
    let Some(mut page) = Page::open(&served, "refused-login").await else {
        return;
    };
    let definition = r#"{ "image": "debian", "containerEnv": { "T": "${localEnv:GH_TOKEN}" } }"#;
    let url = "https://example.com/team/token.git";
    let into = super::clone_with("into-token", url, definition);
    let folder = super::scratch().join("src").join("token");
    std::fs::create_dir_all(&folder).unwrap();
    std::fs::write(folder.join(".devcontainer.json"), definition).unwrap();
    page.until(r#"document.getElementById("new") !== null && document.readyState === "complete""#)
        .await;
    // A local folder lacks the login of gh alone; a Git URL gets one by its source, also where it
    // is cloned into a folder.
    for (url, folder, section) in [("", &folder, "github"), (url, &into, "sources")] {
        page.run(r#"document.getElementById("new").click()"#).await;
        page.run(&typed(url)).await;
        page.run(&format!(
            "document.getElementById('folder').value = {:?}; \
             document.getElementById('start').requestSubmit()",
            folder.display().to_string()
        ))
        .await;
        page.until("document.getElementById('start-settings').offsetHeight > 0")
            .await;
        page.run("document.getElementById('start-settings').click()")
            .await;
        page.until(&format!(
            "document.getElementById('settings').open && !document.getElementById('settings-{section}').hidden"
        ))
        .await;
        page.run("document.getElementById('close-settings').click()")
            .await;
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn a_refused_git_url_shows_what_it_reaches_of_the_host_and_checks_none_of_it() {
    //! Verifies: SEC-host-access-asked-each-start
    let (home, _, claude) = conversations("page-access");
    let served = Served::start_at(Fake::with(TWO), &claude, true, None, &home).await;
    let Some(mut page) = Page::open(&served, "access").await else {
        return;
    };
    let url = "https://example.com/team/asks.git";
    let into = super::clone_with(
        "into-asks",
        url,
        r#"{ "image": "debian", "containerEnv": { "T": "${localEnv:EDITOR}" },
             "mounts": [ "source=/brood-none/cache,target=/c,type=bind" ] }"#,
    );
    page.until(r#"document.getElementById("new") !== null && document.readyState === "complete""#)
        .await;
    page.run(r#"document.getElementById("new").click()"#).await;
    page.run(&typed(url)).await;
    page.run(&format!(
        "document.getElementById('folder').value = {:?}",
        into.display().to_string()
    ))
    .await;
    page.run(r#"document.getElementById("start").requestSubmit()"#)
        .await;
    const BOXES: &str = "[...document.querySelectorAll('#start-access-entries h5-checkbox')]";
    page.until(&format!(
        "!document.getElementById('start-access').hidden && {BOXES}.length === 2"
    ))
    .await;
    let checked = format!("{BOXES}.some((box) => box.checked)");
    assert_eq!(page.ask(&checked).await, Ok(json!(false)));
    let text = page
        .ask("document.getElementById('start-access-entries').textContent")
        .await
        .unwrap();
    let text = text.as_str().unwrap();
    assert!(
        text.contains("/brood-none/cache, writable") && text.contains("EDITOR"),
        "{text}"
    );
    // The user checks the path alone: the next refusal names the variable alone.
    page.run(&format!("{BOXES}[0].click()")).await;
    page.run("document.getElementById('start-with-access').click()")
        .await;
    page.until(&format!("{BOXES}.length === 1 && !{BOXES}[0].checked"))
        .await;
}

/// Rebuilds the Workspace `alpha` of a folder whose Definition is `definition`, with a remote where
/// `remote` asks for it, on a page of its own; the server, the page, and the Definition's file.
/// Without a browser, `None`.
async fn rebuilt(
    case: &str,
    definition: &str,
    remote: bool,
) -> Option<(Served, Page, std::path::PathBuf)> {
    let (home, _, claude) = conversations(case);
    let source = home.join("alpha");
    let file = source.join(".devcontainer.json");
    std::fs::create_dir_all(&source).unwrap();
    std::fs::write(&file, definition).unwrap();
    if remote {
        // One with a remote counts as a Git URL's.
        std::fs::create_dir_all(source.join(".git")).unwrap();
        std::fs::write(
            source.join(".git/config"),
            "[remote \"origin\"]\n\turl = https://example.com/a.git\n",
        )
        .unwrap();
    }
    // A container that does not say which logins it got is rebuilt with those of the setting.
    std::fs::create_dir_all(home.join(".config/brood")).unwrap();
    std::fs::write(
        home.join(".config/brood/settings.json"),
        r#"{ "logins.claude": "off", "logins.gh": "off" }"#,
    )
    .unwrap();
    let fake = Fake::with(&[("alpha", source.to_str().unwrap(), "exited")]);
    let served = Served::start_at(fake, &claude, true, None, &home).await;
    let mut page = Page::open(&served, case).await?;
    let item = r##"document.querySelector('#workspaces [data-name="alpha"]')"##;
    page.until(&format!("{item} !== null")).await;
    page.run(&format!(
        "{item}.shadowRoot.querySelector('[part=main]').click()"
    ))
    .await;
    page.until("!document.getElementById('workspace').hidden")
        .await;
    page.run("document.getElementById('menu-button').click()")
        .await;
    page.run("document.getElementById('rebuild-workspace').click()")
        .await;
    page.until("document.getElementById('rebuild').open").await;
    page.run("document.getElementById('rebuild-go').click()")
        .await;
    Some((served, page, file))
}

#[tokio::test(flavor = "multi_thread")]
async fn a_start_of_a_workspace_whose_label_names_a_profile_says_how_to_make_it_anew() {
    //! Verifies: SEC-logins-host-or-none-chosen
    let (home, _, claude) = conversations("page-profile-label");
    let source = home.join("alpha");
    std::fs::create_dir_all(&source).unwrap();
    std::fs::write(
        source.join(".devcontainer.json"),
        r#"{ "image": "debian" }"#,
    )
    .unwrap();
    let fake = Fake::with(&[("alpha", source.to_str().unwrap(), "exited")]);
    let mut labels = fake.containers.lock().unwrap()[0].labels.clone();
    labels.insert("brood.logins".into(), "host:claude,work:gh".into());
    fake.containers.lock().unwrap()[0].labels = labels.clone();
    *fake.labels.lock().unwrap() = labels;
    let served = Served::start_at(fake, &claude, true, None, &home).await;
    let Some(mut page) = Page::open(&served, "profile-label").await else {
        return;
    };
    let item = r##"document.querySelector('#workspaces [data-name="alpha"]')"##;
    page.until(&format!("{item} !== null")).await;
    page.run(&format!(
        "{item}.shadowRoot.querySelector('[part=main]').click()"
    ))
    .await;
    page.until("!document.getElementById('workspace').hidden")
        .await;
    page.run("document.getElementById('start-workspace').click()")
        .await;
    // The start reads the label itself, so the refusal names the label and what to do.
    page.until(
        "['brood.logins', 'keeps no profiles', 'brood rebuild alpha --logins'].every((said) => \
         document.getElementById('start-log').textContent.includes(said))",
    )
    .await;
}

#[tokio::test(flavor = "multi_thread")]
async fn a_start_again_names_the_old_containers_choice_and_a_rebuild_names_none() {
    //! Verifies: SEC-logins-host-or-none-chosen
    let (home, _, claude) = conversations("page-again-logins");
    let source = home.join("alpha");
    std::fs::create_dir_all(&source).unwrap();
    std::fs::write(
        source.join(".devcontainer.json"),
        r#"{ "image": "debian" }"#,
    )
    .unwrap();
    let fake = Fake::with(&[("alpha", source.to_str().unwrap(), "exited")]);
    let mut labels = fake.containers.lock().unwrap()[0].labels.clone();
    labels.insert("brood.logins".into(), "host:claude".into());
    labels.insert("brood.git".into(), "none".into());
    fake.containers.lock().unwrap()[0].labels = labels.clone();
    *fake.labels.lock().unwrap() = labels;
    let served = Served::start_at(fake, &claude, true, None, &home).await;
    let Some(mut page) = Page::open(&served, "again-logins").await else {
        return;
    };
    // What the page asks of a start and of a rebuild is kept, and nothing goes out.
    page.run(
        "window.sent = []; WebSocket.prototype.send = function (text) { sent.push(JSON.parse(text)); }; \
         const fetched = window.fetch; window.fetch = (url, init) => { \
           if (String(url).includes('/rebuild')) { sent.push({ rebuild: JSON.parse(init.body) }); \
             return Promise.resolve(new Response('{\"error\":\"kept\"}', { status: 500 })); } \
           return fetched(url, init); }",
    )
    .await;
    let item = r##"document.querySelector('#workspaces [data-name="alpha"]')"##;
    page.until(&format!("{item} !== null")).await;
    page.run(&format!(
        "{item}.shadowRoot.querySelector('[part=main]').click()"
    ))
    .await;
    page.until("!document.getElementById('workspace').hidden")
        .await;
    page.run("document.getElementById('menu-button').click()")
        .await;
    page.run("document.getElementById('rebuild-workspace').click()")
        .await;
    page.until("document.getElementById('rebuild').open").await;
    page.run("document.getElementById('rebuild-go').click()")
        .await;
    page.until("sent.some((m) => m.rebuild)").await;
    assert_eq!(
        page.ask("'logins' in sent.find((m) => m.rebuild).rebuild")
            .await,
        Ok(json!(false))
    );
    page.until("document.getElementById('start-log').textContent.includes('kept')")
        .await;
    page.run(&format!(
        "{item}.shadowRoot.querySelector('[part=main]').click()"
    ))
    .await;
    page.until("!document.getElementById('workspace').hidden")
        .await;
    page.run("document.getElementById('start-workspace').click()")
        .await;
    // Verifies: SEC-git-config-in-a-volume
    page.until("sent.some((m) => m.source && m.logins === 'host:claude' && m.git === 'none')")
        .await;
    assert_eq!(
        page.ask("'git' in sent.find((m) => m.rebuild).rebuild")
            .await,
        Ok(json!(false))
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn a_rebuild_refused_for_a_login_leads_to_the_section_of_its_program() {
    //! Verifies: SEC-logins-host-or-none-chosen
    // A variable of a login is what a login lifts: a mount of one is refused as one of the home.
    let mount = r#"{ "image": "debian", "remoteEnv": { "K": "${localEnv:ANTHROPIC_API_KEY}" } }"#;
    let Some((_served, mut page, file)) = rebuilt("page-rebuild-login", mount, false).await else {
        return;
    };
    let token = r#"{ "image": "debian", "containerEnv": { "T": "${localEnv:GH_TOKEN}" } }"#;
    for (told, section) in [("ANTHROPIC_API_KEY", "claude"), ("GH_TOKEN", "github")] {
        if told == "GH_TOKEN" {
            std::fs::write(&file, token).unwrap();
            page.run("document.getElementById('start-again').click()")
                .await;
        }
        page.until(&format!(
            "document.getElementById('start-log').textContent.includes({told:?}) && \
             document.getElementById('start-settings').offsetHeight > 0"
        ))
        .await;
        page.run("document.getElementById('start-settings').click()")
            .await;
        page.until(&format!(
            "document.getElementById('settings').open && !document.getElementById('settings-{section}').hidden"
        ))
        .await;
        page.run("document.getElementById('close-settings').click()")
            .await;
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn a_rebuild_of_a_git_urls_container_refused_for_the_host_asks_for_what_it_reaches() {
    //! Verifies: SEC-host-access-asked-each-start
    // Refused for a login first, so that the next refusal must drop the way to the settings.
    let mount = r#"{ "image": "debian", "remoteEnv": { "K": "${localEnv:ANTHROPIC_API_KEY}" } }"#;
    let Some((_served, mut page, file)) = rebuilt("page-rebuild-access", mount, true).await else {
        return;
    };
    page.until("document.getElementById('start-settings').offsetHeight > 0")
        .await;
    let reaches =
        r#"{ "image": "debian", "mounts": [ "source=/brood-none/cache,target=/c,type=bind" ] }"#;
    std::fs::write(&file, reaches).unwrap();
    page.run("document.getElementById('start-again').click()")
        .await;
    page.until(
        "!document.getElementById('start-access').hidden && \
         document.getElementById('start-access-entries').textContent.includes('/brood-none/cache') && \
         document.getElementById('start-settings').hidden",
    )
    .await;
}

#[tokio::test(flavor = "multi_thread")]
async fn a_start_of_a_git_url_refused_for_its_command_on_the_host_shows_the_command() {
    //! Verifies: SEC-lifecycle-and-host-commands
    let (home, _, claude) = conversations("page-start-command");
    let served = Served::start_at(Fake::with(TWO), &claude, true, None, &home).await;
    let Some(mut page) = Page::open(&served, "start-command").await else {
        return;
    };
    // Refused for what it reaches of the host first, so that the next refusal must drop that.
    let url = "https://example.com/team/command.git";
    let into = super::clone_with(
        "into-command",
        url,
        r#"{ "image": "debian", "mounts": [ "source=/brood-none/cache,target=/c,type=bind" ] }"#,
    );
    page.until(r#"document.getElementById("new") !== null && document.readyState === "complete""#)
        .await;
    page.run(r#"document.getElementById("new").click()"#).await;
    page.run(&typed(url)).await;
    page.run(&format!(
        "document.getElementById('folder').value = {:?}; \
         document.getElementById('start').requestSubmit()",
        into.display().to_string()
    ))
    .await;
    page.until("!document.getElementById('start-access').hidden")
        .await;
    std::fs::write(
        into.join("command/.devcontainer.json"),
        r#"{ "image": "debian", "initializeCommand": "make env" }"#,
    )
    .unwrap();
    page.run("document.getElementById('start-again').click()")
        .await;
    page.until(
        "document.getElementById('start-with-command').offsetHeight > 0 && \
         document.getElementById('start-command-text').textContent === '\"make env\"' && \
         document.getElementById('start-settings').hidden && document.getElementById('start-access').hidden",
    )
    .await;
}

#[tokio::test(flavor = "multi_thread")]
async fn a_git_urls_host_ports_are_shown_with_one_button_at_a_new_start_and_at_start() {
    //! Verifies: SEC-host-ports-allowed-per-start G-27
    let (home, _, claude) = conversations("page-host-ports");
    let fake = Fake::with(TWO);
    // The fake's containers answer with the labels of a Git URL's one made with the permission.
    let held = [("brood.host-ports", "9222"), ("brood.from-url", "true")];
    let labels = held.map(|(k, v)| (k.to_string(), v.to_string()));
    fake.labels.lock().unwrap().extend(labels);
    let served = Served::start_at(fake.clone(), &claude, true, None, &home).await;
    let Some(mut page) = Page::open(&served, "host-ports").await else {
        return;
    };
    let url = "https://example.com/team/ports.git";
    let into = super::clone_with(
        "into-page-ports",
        url,
        r#"{ "image": "debian", "customizations": { "brood": { "hostPorts": [9222] } } }"#,
    );
    // What the page asks of each start is kept, and still sent.
    page.run(
        "window.sent = []; const send = WebSocket.prototype.send; \
         WebSocket.prototype.send = function (text) { sent.push(JSON.parse(text)); return send.call(this, text); }",
    )
    .await;
    page.until(r#"document.getElementById("new") !== null && document.readyState === "complete""#)
        .await;
    page.run(r#"document.getElementById("new").click()"#).await;
    page.run(&typed(url)).await;
    page.run(&format!(
        "document.getElementById('folder').value = {:?}; \
         document.getElementById('start').requestSubmit()",
        into.display().to_string()
    ))
    .await;
    let asked = "document.getElementById('start-with-host-ports').offsetHeight > 0 && \
                 document.getElementById('start-host-ports-list').textContent === '9222'";
    page.until(asked).await;
    assert_eq!(
        page.ask("sent.at(-1).allowHostPorts").await,
        Ok(json!(null))
    );
    page.run("document.getElementById('start-with-host-ports').click()")
        .await;
    let started = "document.getElementById('start-state').textContent === 'started' && \
                   document.getElementById('start-host-ports').hidden";
    page.until(started).await;
    assert_eq!(
        page.ask("sent.at(-1).allowHostPorts").await,
        Ok(json!(true))
    );

    // Its container stopped, and *Start* asks again: the permission held for that start alone.
    let item = r##"document.querySelector('#workspaces [data-name="ports"]')"##;
    page.until(&format!("{item} !== null")).await;
    fake.set_state("ports", "exited");
    page.until(&format!("{item}.textContent.includes('exited')"))
        .await;
    page.run(&format!(
        "{item}.shadowRoot.querySelector('[part=main]').click()"
    ))
    .await;
    page.until("!document.getElementById('workspace').hidden")
        .await;
    page.run("document.getElementById('start-workspace').click()")
        .await;
    page.until(asked).await;
    assert_eq!(
        page.ask("sent.at(-1).allowHostPorts").await,
        Ok(json!(null))
    );
    page.run("document.getElementById('start-with-host-ports').click()")
        .await;
    page.until(&format!(
        "sent.at(-1).allowHostPorts === true && {item}.textContent.includes('running')"
    ))
    .await;
}

#[tokio::test(flavor = "multi_thread")]
async fn the_menu_rebuilds_a_workspace_after_a_question_and_says_why_it_could_not() {
    //! Verifies: API-workspace-rebuilt-from-its-definition G-15
    let (home, _, claude) = conversations("page-rebuild");
    let source = home.join("alpha");
    let file = source.join(".devcontainer/devcontainer.json");
    std::fs::create_dir_all(file.parent().unwrap()).unwrap();
    std::fs::write(&file, r#"{ "image": "debian", "postAttachCommand": "x" }"#).unwrap();
    let fake = Fake::with(&[("alpha", source.to_str().unwrap(), "running")]);
    // Its container was made without git's configuration, which a start of it anew keeps.
    for labels in [
        &mut fake.containers.lock().unwrap()[0].labels,
        &mut *fake.labels.lock().unwrap(),
    ] {
        labels.insert("brood.git".into(), "none".into());
    }
    let served = Served::start_at(fake.clone(), &claude, true, None, &home).await;
    let Some(mut page) = Page::open(&served, "rebuild").await else {
        return;
    };
    let held = || fake.containers.lock().unwrap()[0].id.clone();
    let item = r##"document.querySelector('#workspaces [data-name="alpha"]')"##;
    page.until(&format!("{item} !== null")).await;
    // The shell the page opens runs in it, so the page asks about that too.
    page.run("window.asked = []; window.agrees = false; window.confirm = (text) => { asked.push(text); return agrees; }")
        .await;
    page.run(&format!(
        "{item}.shadowRoot.querySelector('[part=main]').click()"
    ))
    .await;
    page.until("!document.getElementById('workspace').hidden")
        .await;
    page.run("document.getElementById('menu-button').click()")
        .await;
    page.run("document.getElementById('rebuild-workspace').click()")
        .await;
    page.until("document.getElementById('rebuild').open").await;
    // The question names the Workspace in the dialog's headline.
    assert_eq!(
        page.ask("document.getElementById('rebuild').headline")
            .await,
        Ok(json!("Rebuild alpha?"))
    );
    let text = page
        .ask("document.getElementById('rebuild').textContent")
        .await
        .unwrap();
    let text = text.as_str().unwrap();
    assert!(
        text.contains("Sessions") && text.contains("installed in it by hand goes"),
        "{text}"
    );
    // A container from before, without its folder of Claude Code's data, leaves its conversations
    // in the host's folder (OPS-claude-data-kept-per-workspace §12).
    assert!(
        text.contains("from before stay in the host's Claude Code folder")
            && !text.contains("the one its logins ask for"),
        "{text}"
    );
    assert_eq!(held(), "id-alpha");
    // Declined, the Workspace shows again as it was.
    let shell = "document.getElementById('status').textContent.includes('Session')";
    page.until(shell).await;
    let go = "document.getElementById('rebuild-go').click()";
    page.run(go).await;
    page.until_naming(
        "asked.length === 1 && asked[0].includes('login shell')",
        &["asked"],
    )
    .await;
    page.until("!document.getElementById('workspace').hidden")
        .await;
    assert_eq!(held(), "id-alpha");
    page.run("agrees = true; document.getElementById('rebuild-workspace').click()")
        .await;
    page.run(go).await;
    page.until("document.getElementById('start-log').textContent.includes('postAttachCommand')")
        .await;
    assert_eq!(held(), "id-alpha");

    // The definition is put right, and the same rebuild again replaces the container.
    std::fs::write(&file, r#"{ "image": "debian" }"#).unwrap();
    page.run("document.getElementById('start-again').click()")
        .await;
    page.until("!document.getElementById('workspace').hidden")
        .await;
    assert_eq!(held(), "new0");

    // A container of an older Brood does not say where its folder came from, so one with a remote
    // counts as a Git URL's: its command on the host runs only once the user allowed it.
    let ran = home.join("ran");
    std::fs::create_dir_all(source.join(".git")).unwrap();
    std::fs::write(
        source.join(".git/config"),
        "[remote \"origin\"]\n\turl = https://example.com/a.git\n",
    )
    .unwrap();
    let command = format!("touch {}", ran.display());
    let definition = json!({ "image": "debian", "initializeCommand": command });
    std::fs::write(&file, definition.to_string()).unwrap();
    let before = held();
    page.run("document.getElementById('rebuild-workspace').click()")
        .await;
    page.run(go).await;
    let allow = "document.getElementById('start-with-command')";
    let shown = "document.getElementById('start-command-text').textContent";
    page.until(&format!(
        "{allow}.offsetHeight > 0 && {shown} === {:?}",
        format!("{command:?}")
    ))
    .await;
    assert!(held() == before && !ran.exists());
    // Changed since it was shown, the command does not run: the new one is shown.
    let other = format!("{command}; exit 3");
    let definition = json!({ "image": "debian", "initializeCommand": other });
    std::fs::write(&file, definition.to_string()).unwrap();
    page.run(&format!("{allow}.click()")).await;
    let changed = "document.getElementById('start-command-changed').offsetHeight > 0";
    page.until(&format!(
        "{shown} === {:?} && {changed}",
        format!("{other:?}")
    ))
    .await;
    assert!(!ran.exists());
    page.until(&format!("!{allow}.disabled")).await;
    page.run(&format!("{allow}.click()")).await;
    page.until("document.getElementById('start-state').textContent === 'start failed' && document.getElementById('start-command').hidden")
        .await;
    assert!(ran.exists());
    // The start failed, and the next one asks again.
    std::fs::remove_file(&ran).unwrap();
    page.run("document.getElementById('start-again').click()")
        .await;
    page.until(&format!("{allow}.offsetHeight > 0")).await;
    assert!(!ran.exists());
    std::fs::write(&file, r#"{ "image": "debian" }"#).unwrap();
    page.run("document.getElementById('start-again').click()")
        .await;
    page.until("!document.getElementById('workspace').hidden")
        .await;

    // Where a rebuild before lost the container, the same button starts the Workspace.
    page.run("document.getElementById('rebuild-workspace').click()")
        .await;
    page.until("document.getElementById('rebuild').open").await;
    fake.containers.lock().unwrap().clear();
    page.run(go).await;
    let started = || !fake.containers.lock().unwrap().is_empty();
    wait::until("nothing was started", async || started()).await;
    // Verifies: SEC-git-config-in-a-volume
    // The start names the choice of git the lost container had.
    let env = fake.created.lock().unwrap().last().unwrap().clone();
    assert!(
        env.iter().all(|e| !e.starts_with("GIT_CONFIG_SYSTEM=")),
        "{env:?}"
    );
}

/// A Claude Code in `home` that speaks the protocol of the chat: it asks to run `ls /srv` for each
/// prompt, and answers once that is allowed. It writes its arguments to `started` and the answers
/// it gets to `answered`.
fn speaking(home: &std::path::Path, claude: &str) {
    speaking_with(
        home,
        claude,
        "Bash",
        &json!({ "command": "ls /srv", "description": "List the folder" }),
    );
}

/// A Claude Code as `speaking`, which asks to use `tool` with `input` for each prompt. The input
/// must hold no `'`, since the script quotes it so. It answers `initialize` with the line of
/// `models.json` in `home`, where there is one, Remote Control with a link, and every other control
/// request with `{}`. It writes each control request it gets to `controls`, and refuses `set_model`
/// where `home` holds `refuses-model`, and `initialize` where it holds `refuses-initialize`. It
/// ends at its start where `home` holds `fails-start`, and works on a prompt without an end where
/// it holds `holds-turn`. It refuses to resume a conversation `home` holds no transcript of, as
/// Claude Code 2.1.352 did when probed on 2026-12-24. Its fast mode is on from `--settings` with
/// `"fastMode":true`, but not where it starts on `haiku`, and by `apply_flag_settings` of
/// `fastMode`, as 2.1.352 did when probed on 2027-01-01. `initialize` reports it: off on `haiku`,
/// as `cooldown` where `home` holds `fast-cooldown`, and off where it holds `fast-refused`, with
/// the reason that file holds, where it holds one. It refuses `fastMode: true` where `home` holds
/// `refuses-fast`.
fn speaking_with(home: &std::path::Path, claude: &str, tool: &str, input: &Value) {
    let input = input.to_string();
    assert!(!input.contains('\''), "{input}");
    let script = r##"#!/bin/sh
cd "$(dirname "$0")" || exit 1
if [ "$1" = agents ]; then cat agents.json; exit; fi
echo "$*" >>started
if [ -f fails-start ]; then echo "Claude Code cannot start now." >&2; exit 1; fi
id=44444444-4444-4444-8444-444444444444
last=
resumed=
model=
for arg; do
  [ "$last" = --resume ] && id=$arg resumed=$arg
  [ "$last" = --model ] && model=$arg
  last=$arg
done
if [ -n "$resumed" ] && ! ls .claude/projects/*/"$resumed.jsonl" >/dev/null 2>&1; then
  echo "No conversation found with session ID: $resumed" >&2
  printf '{"type":"result","subtype":"error_during_execution","is_error":true,"errors":["No conversation found with session ID: %s"],"startup_failure_reason":"resume_target_not_found"}\n' "$resumed"
  exit 1
fi
case "$*" in *--fork-session*) id=55555555-5555-4555-8555-555555555555;; esac
fast=off
case "$*" in *'"fastMode":true'*) fast=on;; esac
[ "$model" = haiku ] && fast=off
n=0
say() {
  n=$((n + 1))
  printf '{"type":"assistant","uuid":"said-%s","session_id":"%s","message":{"id":"msg-%s","role":"assistant","content":[%s]}}\n' "$n" "$id" "$n" "$1"
}
while read -r line; do
  case "$line" in
    *'"type":"control_request"'*)
      asked=$(printf %s "$line" | sed 's/.*"request_id":"\([^"]*\)".*/\1/')
      printf '%s\n' "$line" >>controls
      response={}
      case "$line" in
        *'"subtype":"set_model"'*) if [ -f refuses-model ]; then
          printf '{"type":"control_response","response":{"subtype":"error","request_id":"%s","error":"The model cannot change now."}}\n' "$asked"
          continue
        fi
        model=$(printf %s "$line" | sed -n 's/.*"model":"\([^"]*\)".*/\1/p');;
        *'"subtype":"initialize"'*) if [ -f refuses-initialize ]; then
          printf '{"type":"control_response","response":{"subtype":"error","request_id":"%s","error":"Already initialized."}}\n' "$asked"
          continue
        fi
        state=$fast why=
        [ $fast = on ] && [ -f fast-cooldown ] && state=cooldown
        [ $fast = on ] && [ -f fast-refused ] && state=off
        [ $fast = on ] && [ -s fast-refused ] && why=',"fast_mode_disabled_reason":"'$(cat fast-refused)'"'
        [ "$model" = haiku ] && state=off why=
        response='{"fast_mode_state":"'$state'"'$why'}'
        [ -f models.json ] && response=$(sed 's/^{/{"fast_mode_state":"'$state'"'"$why"',/' models.json);;
        *'"subtype":"apply_flag_settings"'*'"fastMode":true'*) if [ -f refuses-fast ]; then
          printf '{"type":"control_response","response":{"subtype":"error","request_id":"%s","error":"Fast mode cannot change now."}}\n' "$asked"
          continue
        fi
        fast=on;;
        *'"subtype":"apply_flag_settings"'*'"fastMode":false'*) fast=off;;
        *'"subtype":"remote_control","enabled":true'*) response='{"session_url":"https://claude.ai/code/session_1"}';;
      esac
      printf '{"type":"control_response","response":{"subtype":"success","request_id":"%s","response":%s}}\n' "$asked" "$response";;
    *'"type":"user"'*)
      printf '%s\n' "$line" | sed "s/\"session_id\":\"\"/\"session_id\":\"$id\",\"isReplay\":true/"
      if [ -f holds-turn ]; then say '{"type":"text","text":"I work on it."}'; continue; fi
      say '{"type":"text","text":"I look at the folder first."}'
      tool=tool-$n
      input='@INPUT@'
      say '{"type":"tool_use","id":"'$tool'","name":"@TOOL@","input":'"$input"'}'
      echo '{"type":"control_request","request_id":"may-'$tool'","request":{"subtype":"can_use_tool","tool_name":"@TOOL@","tool_use_id":"'$tool'","input":'"$input"'}}';;
    *'"type":"control_response"'*)
      printf '%s\n' "$line" >>answered
      printf '{"type":"user","session_id":"%s","message":{"role":"user","content":[{"type":"tool_result","tool_use_id":"%s","content":"one-file"}]}}\n' "$id" "$tool"
      say '{"type":"text","text":"The folder holds one file."}'
      printf '{"type":"result","subtype":"success","is_error":false,"session_id":"%s","result":"The folder holds one file."}\n' "$id";;
  esac
done
"##
    .replace("@TOOL@", tool)
    .replace("@INPUT@", &input);
    std::fs::write(claude, script).unwrap();
    std::fs::write(home.join("agents.json"), "[]").unwrap();
}

/// Sends `text` as a prompt of the chat by facet's send button, once the page lets it.
async fn prompt(page: &mut Page, text: &str) {
    page.until("!document.getElementById('send').disabled")
        .await;
    page.run(&format!(
        r#"(() => {{
            const field = document.getElementById("prompt-text");
            field.value = "{text}";
            field.dispatchEvent(new Event("input"));
            document.getElementById("send").click();
        }})()"#
    ))
    .await;
}

const QUESTION: &str = "document.querySelector('#questions .question')";

#[tokio::test(flavor = "multi_thread")]
async fn the_chat_shows_the_answers_and_the_tools_and_passes_a_permission_on() {
    //! Verifies: API-chat-holds-one-restartable-claude G-34
    let (home, _, claude) = conversations("page-chat");
    speaking(&home, &claude);
    let served = Served::start_at(Fake::with(TWO), &claude, true, None, &home).await;
    let Some(mut page) = Page::open(&served, "chat").await else {
        return;
    };
    page.until(r##"document.querySelector('#workspaces [data-name="alpha"]') !== null"##)
        .await;
    page.run(OPEN_CHAT).await;
    for n in 1..=2 {
        prompt(&mut page, &format!("What is there, try {n}?")).await;
        page.until(&format!(
            "{QUESTION}?.textContent.includes('Claude Code asks to use Bash') && \
             {QUESTION}.textContent.includes('ls /srv')"
        ))
        .await;
        // The answer comes only once the user allowed the tool.
        let answers = "[...document.querySelectorAll('#chat .message.assistant')]\
                       .filter((m) => m.textContent.includes('The folder holds one file.')).length";
        assert_eq!(page.ask(answers).await, Ok(json!(n - 1)));
        // Where one question left, the next takes no click for a moment.
        page.until("!document.getElementById('questions').inert")
            .await;
        page.run(&format!(
            "[...{QUESTION}.querySelectorAll('h5-button')].find((b) => b.textContent === 'Allow').click()"
        ))
        .await;
        page.until(&format!("{answers} === {n} && {QUESTION} === null"))
            .await;
    }
    let text = page
        .ask("document.getElementById('chat').textContent")
        .await
        .unwrap();
    let text = text.as_str().unwrap();
    for shown in [
        "What is there, try 1?",
        "I look at the folder first.",
        "List the folder",
    ] {
        assert!(text.contains(shown), "{shown}: {text}");
    }
    let answered = std::fs::read_to_string(home.join("answered")).unwrap();
    let allowed = r#""behavior":"allow""#;
    assert_eq!(answered.matches(allowed).count(), 2, "{answered}");
    // Both prompts went to one Claude Code.
    let started = std::fs::read_to_string(home.join("started")).unwrap();
    assert_eq!(started.lines().count(), 1, "{started}");
}

/// The labels of the entries of the menu `id`, without those of the menus beside it.
fn labels(id: &str) -> String {
    format!("[...document.querySelectorAll('#{id} > button .label')].map((l) => l.textContent)")
}

#[tokio::test(flavor = "multi_thread")]
async fn the_model_menu_offers_the_models_claude_code_names() {
    let (home, _, claude) = conversations("page-models");
    speaking(&home, &claude);
    let all = ["low", "medium", "high", "xhigh", "max"];
    let models = json!({ "models": [
        { "value": "default", "resolvedModel": "claude-opus-5-6", "displayName": "Default (recommended)",
          "supportsEffort": true, "supportedEffortLevels": all },
        { "value": "opus", "resolvedModel": "claude-opus-5-6", "displayName": "Opus 5.6",
          "supportsEffort": true, "supportedEffortLevels": all },
        { "value": "fable", "resolvedModel": "claude-fable-5-2", "displayName": "Fable 5.2",
          "supportsEffort": true, "supportedEffortLevels": all },
        { "value": "sonnet", "resolvedModel": "claude-sonnet-5-6", "displayName": "Sonnet 5.6",
          "supportsEffort": true, "supportedEffortLevels": all },
        { "value": "claude-opus-4-6", "resolvedModel": "claude-opus-4-6", "displayName": "Opus 4.6 (legacy)",
          "overflow": true, "supportsEffort": true,
          "supportedEffortLevels": ["low", "medium", "high", "max"] },
        { "value": "claude-haiku-4-5", "resolvedModel": "claude-haiku-4-5", "displayName": "Haiku 4.5",
          "overflow": true },
    ] });
    std::fs::write(home.join("models.json"), models.to_string()).unwrap();
    let served = Served::start_at(Fake::with(TWO), &claude, true, None, &home).await;
    let Some(mut page) = Page::open(&served, "models").await else {
        return;
    };
    page.until(r##"document.querySelector('#workspaces [data-name="alpha"]') !== null"##)
        .await;
    page.run(OPEN_CHAT).await;
    // The first prompt starts Claude Code, which names its models.
    prompt(&mut page, "Hello").await;
    page.until(&format!("{QUESTION} !== null")).await;
    let open = "document.getElementById('model-menu').showPopover()";
    let close = "document.getElementById('model-menu').hidePopover()";
    page.run(open).await;
    assert_eq!(
        page.ask(&labels("model-menu")).await,
        Ok(json!([
            "Opus 5.6",
            "Fable 5.2",
            "Sonnet 5.6",
            "Default (Opus 5.6)",
            "More models",
            "Effort",
            "Restart Claude Code"
        ]))
    );
    assert_eq!(
        page.ask(&labels("more-menu")).await,
        Ok(json!(["Opus 4.6 (legacy)", "Haiku 4.5"]))
    );
    page.run(close).await;
    // A model of *More models* is chosen there, and gets the effort levels it takes; an effort it
    // does not take goes back to the default.
    prompt(&mut page, "/effort xhigh").await;
    page.until("document.querySelector('#chat-model .effort')?.textContent === 'Extra high'")
        .await;
    page.run(open).await;
    page.run(
        "[...document.querySelectorAll('#more-menu button')]\
         .find((b) => b.textContent.includes('Opus 4.6')).click()",
    )
    .await;
    page.until("document.getElementById('chat-model').textContent === 'Opus 4.6 (legacy)'")
        .await;
    page.run(open).await;
    assert_eq!(
        page.ask(&labels("effort-menu")).await,
        Ok(json!(["Low", "Medium", "High", "Max", "Default"]))
    );
    page.run(close).await;
    // One without effort levels takes the default alone.
    page.run(open).await;
    page.run(
        "[...document.querySelectorAll('#more-menu button')]\
         .find((b) => b.textContent.includes('Haiku 4.5')).click()",
    )
    .await;
    page.run(open).await;
    assert_eq!(
        page.ask(&labels("effort-menu")).await,
        Ok(json!(["Default"]))
    );
    page.run(close).await;
    // A model chosen by its id, as the fixed list named it, is the entry Claude Code names it by.
    prompt(&mut page, "/model claude-fable-5-2").await;
    page.until("document.getElementById('chat-model').textContent === 'Fable 5.2'")
        .await;
    page.run(open).await;
    let fable = "[...document.querySelectorAll('#model-menu > button')]\
                 .filter((b) => b.textContent.includes('Fable 5.2')).map((b) => b.ariaChecked)";
    assert_eq!(page.ask(fable).await, Ok(json!(["true"])));
    // The page keeps them for the next start.
    let kept = page
        .ask("JSON.parse(localStorage.getItem('brood.chat.alpha')).models.map((m) => m.value)")
        .await;
    assert_eq!(
        kept,
        Ok(json!([
            "default",
            "opus",
            "fable",
            "sonnet",
            "claude-opus-4-6",
            "claude-haiku-4-5"
        ]))
    );
}

/// The models of a Claude Code where Haiku takes no effort, as `models.json` holds them.
fn haiku_without_effort(home: &std::path::Path) {
    let models = json!({ "models": [
        { "value": "default", "resolvedModel": "claude-opus-5-6", "displayName": "Default (recommended)",
          "supportsEffort": true, "supportedEffortLevels": ["low", "medium", "high"] },
        { "value": "opus", "resolvedModel": "claude-opus-5-6", "displayName": "Opus 5.6",
          "supportsEffort": true, "supportedEffortLevels": ["low", "medium", "high"] },
        { "value": "haiku", "resolvedModel": "claude-haiku-4-5", "displayName": "Haiku 4.5" },
    ] });
    std::fs::write(home.join("models.json"), models.to_string()).unwrap();
}

/// The control requests Claude Code got of `subtypes`, in order, once `done` holds of them.
async fn controls_until(
    home: &std::path::Path,
    subtypes: &[&str],
    done: impl Fn(&[Value]) -> bool,
) -> Vec<Value> {
    let mut text = String::new();
    let asked = wait::within(WAIT, async || {
        text = std::fs::read_to_string(home.join("controls")).unwrap_or_default();
        let asked: Vec<Value> = text
            .lines()
            .map(|l| serde_json::from_str::<Value>(l).unwrap()["request"].clone())
            .filter(|r| subtypes.iter().any(|s| r["subtype"] == *s))
            .collect();
        done(&asked).then_some(asked)
    })
    .await;
    asked.unwrap_or_else(|| panic!("{text}"))
}

/// The labels of the model menu.
async fn offered(page: &mut Page) -> Value {
    page.run("document.getElementById('model-menu').showPopover()")
        .await;
    let labels = page.ask(&labels("model-menu")).await.unwrap();
    page.run("document.getElementById('model-menu').hidePopover()")
        .await;
    labels
}

/// The labels of the effort's menu.
async fn efforts(page: &mut Page) -> Value {
    page.run("document.getElementById('model-menu').showPopover()")
        .await;
    let labels = page.ask(&labels("effort-menu")).await.unwrap();
    page.run("document.getElementById('model-menu').hidePopover()")
        .await;
    labels
}

/// Chooses the model of the menu whose entry names `name`.
async fn choose_model(page: &mut Page, name: &str) {
    page.run("document.getElementById('model-menu').showPopover()")
        .await;
    page.run(&format!(
        "[...document.querySelectorAll('#model-menu > button')].find((b) => b.textContent.includes('{name}')).click()"
    ))
    .await;
}

const SHOWN_MODEL: &str = "document.getElementById('chat-model').textContent";

#[tokio::test(flavor = "multi_thread")]
async fn a_model_without_the_effort_resets_it_in_the_open_claude_code() {
    let (home, _, claude) = conversations("page-model-effort");
    speaking(&home, &claude);
    haiku_without_effort(&home);
    let served = Served::start_at(Fake::with(TWO), &claude, true, None, &home).await;
    let Some(mut page) = Page::open(&served, "model-effort").await else {
        return;
    };
    page.until(r##"document.querySelector('#workspaces [data-name="alpha"]') !== null"##)
        .await;
    page.run(OPEN_CHAT).await;
    prompt(&mut page, "Hello").await;
    page.until(&format!("{QUESTION} !== null")).await;
    page.run(&format!(
        "[...{QUESTION}.querySelectorAll('h5-button')].find((b) => b.textContent === 'Allow').click()"
    ))
    .await;
    page.until(
        "document.getElementById('history').textContent.includes('The folder holds one file.')",
    )
    .await;
    // Claude Code is open and idle, with an effort chosen.
    prompt(&mut page, "/effort high").await;
    controls_until(&home, &["apply_flag_settings"], |asked| {
        asked
            .last()
            .is_some_and(|r| r["settings"]["effortLevel"] == "high")
    })
    .await;
    choose_model(&mut page, "Haiku 4.5").await;
    page.until(&format!("{SHOWN_MODEL} === 'Haiku 4.5'")).await;
    let asked = controls_until(&home, &["set_model", "apply_flag_settings"], |asked| {
        asked.len() >= 3
    })
    .await;
    assert_eq!(asked[1]["model"], "haiku", "{asked:?}");
    assert!(asked[2]["settings"]["effortLevel"].is_null(), "{asked:?}");
    assert_eq!(
        page.ask("JSON.parse(localStorage.getItem('brood.chat.alpha')).options.effort")
            .await,
        Ok(json!(""))
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn a_refused_model_gives_back_the_effort_it_dropped() {
    let (home, _, claude) = conversations("page-model-refused");
    speaking(&home, &claude);
    haiku_without_effort(&home);
    std::fs::write(home.join("refuses-model"), "").unwrap();
    let served = Served::start_at(Fake::with(TWO), &claude, true, None, &home).await;
    let Some(mut page) = Page::open(&served, "model-refused").await else {
        return;
    };
    page.until(r##"document.querySelector('#workspaces [data-name="alpha"]') !== null"##)
        .await;
    page.run(OPEN_CHAT).await;
    // A dialog would stop the page; what it says shows on it.
    page.run("window.alert = (text) => document.body.append(`alert: ${text}`)")
        .await;
    prompt(&mut page, "/model opus").await;
    prompt(&mut page, "/effort high").await;
    // Claude Code works, and waits for the permission.
    prompt(&mut page, "Hello").await;
    page.until(&format!("{QUESTION} !== null")).await;
    let before = "Opus 5.6High";
    page.until(&format!("{SHOWN_MODEL} === '{before}'")).await;
    choose_model(&mut page, "Haiku 4.5").await;
    page.until("document.body.textContent.includes('alert: /model: The model cannot change now.')")
        .await;
    page.until(&format!("{SHOWN_MODEL} === '{before}'")).await;
    let asked = controls_until(&home, &["set_model", "apply_flag_settings"], |asked| {
        asked.len() >= 3
    })
    .await;
    assert_eq!(asked[0]["subtype"], "set_model", "{asked:?}");
    assert_eq!(asked[0]["model"], "haiku", "{asked:?}");
    let last = asked.last().unwrap();
    assert_eq!(last["settings"]["effortLevel"], "high", "{asked:?}");
    assert_eq!(
        page.ask("JSON.parse(localStorage.getItem('brood.chat.alpha')).options")
            .await
            .map(|o| (o["model"].clone(), o["effort"].clone())),
        Ok((json!("opus"), json!("high")))
    );
}

/// The models of a Claude Code where Opus takes fast mode and Haiku does not, as `models.json`
/// holds them.
fn opus_with_fast_mode(home: &std::path::Path) {
    let models = json!({ "models": [
        { "value": "default", "resolvedModel": "claude-opus-5-5", "displayName": "Default (recommended)",
          "supportsFastMode": true },
        { "value": "opus", "resolvedModel": "claude-opus-5-5", "displayName": "Opus 5.5",
          "supportsFastMode": true },
        { "value": "haiku", "resolvedModel": "claude-haiku-5-5", "displayName": "Haiku 5.5" },
    ] });
    std::fs::write(home.join("models.json"), models.to_string()).unwrap();
}

/// The switch of fast mode in the model menu, opened anew: whether it is on, and its note; null
/// where the menu shows none.
const FAST: &str = "(document.getElementById('model-menu').hidePopover(), \
                    document.getElementById('model-menu').showPopover(), \
                    (() => { const row = document.getElementById('fast-entry'); \
                    return row && { on: row.querySelector('h5-switch').checked, \
                    note: row.querySelector('.aside').textContent }; })())";
const FAST_SWITCH: &str = "document.querySelector('#fast-entry h5-switch').click()";
const RESTART: &str = "(document.getElementById('model-menu').showPopover(), \
                       document.getElementById('restart-entry').click())";
const FAST_KEPT: &str = "JSON.parse(localStorage.getItem('brood.chat.alpha')).options.fast";

#[tokio::test(flavor = "multi_thread")]
async fn the_fast_mode_switch_shows_for_a_model_that_takes_it_and_switches_the_open_claude_code() {
    //! Verifies: API-chat-holds-one-restartable-claude G-34
    let (home, _, claude) = conversations("page-fast-mode");
    speaking(&home, &claude);
    opus_with_fast_mode(&home);
    let served = Served::start_at(Fake::with(TWO), &claude, true, None, &home).await;
    let Some(mut page) = Page::open(&served, "fast-mode").await else {
        return;
    };
    page.until(r##"document.querySelector('#workspaces [data-name="alpha"]') !== null"##)
        .await;
    page.run(OPEN_CHAT).await;
    // Before Claude Code named its models, nothing says which takes fast mode.
    assert_eq!(page.ask(FAST).await, Ok(Value::Null));
    page.run(CLOSE_MODELS).await;
    prompt(&mut page, "Hello").await;
    page.until(&format!("{QUESTION} !== null")).await;
    page.run(ALLOW).await;
    page.until(
        "document.getElementById('chat').textContent.includes('The folder holds one file.')",
    )
    .await;
    let shown = page.ask(FAST).await.unwrap();
    assert_eq!(shown["on"], false, "{shown}");
    assert!(
        shown["note"].as_str().unwrap().contains("higher rate"),
        "{shown}"
    );
    page.run(FAST_SWITCH).await;
    let asked = controls_until(&home, &["apply_flag_settings", "initialize"], |asked| {
        asked.len() >= 3
    })
    .await;
    assert_eq!(asked[1]["settings"]["fastMode"], true, "{asked:?}");
    assert_eq!(asked[2]["subtype"], "initialize", "{asked:?}");
    page.until(&format!("{SHOWN_MODEL} === 'Default modelFast'"))
        .await;
    page.run(CLOSE_MODELS).await;
    // A model without it hides the switch and the mark, and the chat keeps it on.
    choose_model(&mut page, "Haiku 5.5").await;
    page.until(&format!("{SHOWN_MODEL} === 'Haiku 5.5'")).await;
    assert_eq!(page.ask(FAST).await, Ok(Value::Null));
    page.run(CLOSE_MODELS).await;
    assert_eq!(
        page.ask("JSON.parse(localStorage.getItem('brood.chat.alpha')).options.fast")
            .await,
        Ok(json!(true))
    );
    // A Claude Code started on it gets fast mode again once the chat picks one that takes it.
    page.run(RESTART).await;
    wait::within(WAIT, async || {
        let started = std::fs::read_to_string(home.join("started")).unwrap_or_default();
        started.contains(r#"--model haiku"#).then_some(())
    })
    .await
    .expect("Claude Code started again");
    controls_until(&home, &["initialize"], |asked| asked.len() >= 3).await;
    choose_model(&mut page, "Opus 5.5").await;
    let asked = controls_until(&home, &["set_model", "apply_flag_settings"], |asked| {
        asked.len() >= 4
    })
    .await;
    assert_eq!(asked[2]["model"], "opus", "{asked:?}");
    assert_eq!(asked[3]["settings"]["fastMode"], true, "{asked:?}");
    page.until(&format!("{SHOWN_MODEL} === 'Opus 5.5Fast'"))
        .await;
    assert_eq!(page.ask(FAST).await.unwrap()["on"], true);
    page.run(FAST_SWITCH).await;
    let asked = controls_until(&home, &["apply_flag_settings"], |asked| asked.len() >= 3).await;
    assert_eq!(asked[2]["settings"]["fastMode"], false, "{asked:?}");
    page.until(&format!("{SHOWN_MODEL} === 'Opus 5.5'")).await;
}

#[tokio::test(flavor = "multi_thread")]
async fn a_fresh_claude_code_starts_in_fast_mode_and_one_that_keeps_it_off_turns_the_switch_off() {
    //! Verifies: API-chat-holds-one-restartable-claude G-34
    let (home, _, claude) = conversations("page-fast-start");
    speaking(&home, &claude);
    opus_with_fast_mode(&home);
    std::fs::write(home.join("fast-cooldown"), "").unwrap();
    let served = Served::start_at(Fake::with(TWO), &claude, true, None, &home).await;
    let Some(mut page) = Page::open(&served, "fast-start").await else {
        return;
    };
    page.until(r##"document.querySelector('#workspaces [data-name="alpha"]') !== null"##)
        .await;
    page.run(OPEN_CHAT).await;
    page.run("window.alert = (text) => document.body.append(`alert: ${text}`)")
        .await;
    prompt(&mut page, "Hello").await;
    page.until(&format!("{QUESTION} !== null")).await;
    page.run(ALLOW).await;
    page.until(
        "document.getElementById('chat').textContent.includes('The folder holds one file.')",
    )
    .await;
    page.run(&format!("({FAST}, {FAST_SWITCH})")).await;
    page.until(&format!("{SHOWN_MODEL}.endsWith('Fast')")).await;
    page.run(CLOSE_MODELS).await;
    page.run(RESTART).await;
    let started = wait::within(WAIT, async || {
        let started = std::fs::read_to_string(home.join("started")).unwrap_or_default();
        (started.lines().count() >= 2).then_some(started)
    })
    .await
    .expect("Claude Code started again");
    let lines: Vec<_> = started.lines().collect();
    assert!(!lines[0].contains("fastMode"), "{started}");
    assert!(
        lines[1].contains(r#"--settings {"fastMode":true}"#),
        "{started}"
    );
    // Paused after a rate limit, it counts as on, with a note.
    page.until(&format!(
        "(({FAST}) ?? {{}}).note?.includes('Paused for now')"
    ))
    .await;
    assert_eq!(page.ask(FAST).await.unwrap()["on"], true);
    page.run(CLOSE_MODELS).await;
    // One that keeps it off says why, and the switch goes back to off.
    std::fs::remove_file(home.join("fast-cooldown")).unwrap();
    std::fs::write(home.join("fast-refused"), "extra_usage_disabled").unwrap();
    page.run(&format!("({FAST}, {FAST_SWITCH}, {FAST_SWITCH})"))
        .await;
    page.until("document.body.textContent.includes('alert: /fast: Usage credits are turned off for the account.')")
        .await;
    page.until(&format!("{SHOWN_MODEL} === 'Default model'"))
        .await;
    assert_eq!(
        page.ask("JSON.parse(localStorage.getItem('brood.chat.alpha')).options.fast")
            .await,
        Ok(json!(false))
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn a_refused_fast_mode_goes_off_and_says_why_and_one_held_off_for_now_stays_chosen() {
    //! Verifies: API-chat-holds-one-restartable-claude G-34
    let (home, _, claude) = conversations("page-fast-refused");
    speaking(&home, &claude);
    opus_with_fast_mode(&home);
    std::fs::write(home.join("refuses-fast"), "").unwrap();
    let served = Served::start_at(Fake::with(TWO), &claude, true, None, &home).await;
    let Some(mut page) = Page::open(&served, "fast-refused").await else {
        return;
    };
    page.until(r##"document.querySelector('#workspaces [data-name="alpha"]') !== null"##)
        .await;
    page.run(OPEN_CHAT).await;
    page.run("window.alert = (text) => document.body.append(`alert: ${text}`)")
        .await;
    prompt(&mut page, "Hello").await;
    page.until(&format!("{QUESTION} !== null")).await;
    page.run(ALLOW).await;
    page.until(
        "document.getElementById('chat').textContent.includes('The folder holds one file.')",
    )
    .await;
    // Refused while idle, it goes off at once, and says why without more.
    page.run(&format!("({FAST}, {FAST_SWITCH})")).await;
    page.until("document.body.textContent.endsWith('alert: /fast: Fast mode cannot change now.')")
        .await;
    assert_eq!(page.ask(FAST).await.unwrap()["on"], false);
    assert_eq!(page.ask(FAST_KEPT).await, Ok(json!(false)));
    page.run(CLOSE_MODELS).await;
    std::fs::remove_file(home.join("refuses-fast")).unwrap();
    page.run(&format!("({FAST}, {FAST_SWITCH})")).await;
    page.until(&format!("{SHOWN_MODEL} === 'Default modelFast'"))
        .await;
    page.run(CLOSE_MODELS).await;
    // A fresh one whose check of availability is not done yet keeps the chat's choice.
    std::fs::write(home.join("fast-refused"), "pending").unwrap();
    page.run(RESTART).await;
    page.until(&format!("{SHOWN_MODEL} === 'Default model'"))
        .await;
    assert_eq!(page.ask(FAST).await.unwrap()["on"], false);
    assert_eq!(page.ask(FAST_KEPT).await, Ok(json!(true)));
    page.run(CLOSE_MODELS).await;
    // One that keeps it off without a reason turns it off, with a line in the chat.
    std::fs::write(home.join("fast-refused"), "").unwrap();
    page.run(RESTART).await;
    page.until("document.getElementById('chat').textContent.includes('Fast mode is off: Claude Code keeps fast mode off for this model.')")
        .await;
    assert_eq!(page.ask(FAST_KEPT).await, Ok(json!(false)));
}

#[tokio::test(flavor = "multi_thread")]
async fn a_reload_and_a_new_conversation_offer_the_kept_models() {
    let (home, _, claude) = conversations("page-models-kept");
    speaking(&home, &claude);
    haiku_without_effort(&home);
    let served = Served::start_at(Fake::with(TWO), &claude, true, None, &home).await;
    let Some(mut page) = Page::open(&served, "models-kept").await else {
        return;
    };
    page.until(r##"document.querySelector('#workspaces [data-name="alpha"]') !== null"##)
        .await;
    page.run(OPEN_CHAT).await;
    prompt(&mut page, "Hello").await;
    page.until(&format!("{QUESTION} !== null")).await;
    page.run(&format!(
        "[...{QUESTION}.querySelectorAll('h5-button')].find((b) => b.textContent === 'Allow').click()"
    ))
    .await;
    page.until(
        "document.getElementById('history').textContent.includes('The folder holds one file.')",
    )
    .await;
    let kept = json!(["Opus 5.6", "Haiku 4.5", "Default (Opus 5.6)", "Effort"]);
    // A dialog would stop the page; what it says shows on it.
    page.run("window.alert = (text) => document.body.append(`alert: ${text}`)")
        .await;
    // No Claude Code answers again: the one that ran was asked once, and another would name none.
    std::fs::remove_file(home.join("models.json")).unwrap();
    prompt(&mut page, "/clear").await;
    page.until("JSON.parse(localStorage.getItem('brood.chat.alpha')).process === undefined")
        .await;
    assert_eq!(offered(&mut page).await, kept);
    page.reload().await;
    page.until(r##"document.querySelector('#workspaces [data-name="alpha"]') !== null"##)
        .await;
    page.run(OPEN_CHAT).await;
    assert_eq!(offered(&mut page).await, kept);
    let initialized = controls_until(&home, &["initialize"], |_| true).await;
    assert_eq!(initialized.len(), 1, "{initialized:?}");
}

/// Verifies: OPS-programs-current-from-host-copies
#[tokio::test(flavor = "multi_thread")]
async fn a_new_chat_marks_the_models_of_the_last_chat_until_its_own_claude_code_names_them() {
    let (home, _, claude) = conversations("page-models-marked");
    speaking(&home, &claude);
    haiku_without_effort(&home);
    let served = Served::start_at(Fake::with(TWO), &claude, true, None, &home).await;
    let Some(mut page) = Page::open(&served, "models-marked").await else {
        return;
    };
    page.until(r##"document.querySelector('#workspaces [data-name="alpha"]') !== null"##)
        .await;
    page.run(OPEN_CHAT).await;
    let mark = "(document.getElementById('model-menu').showPopover(), \
                document.querySelector('#model-menu > .kept')?.textContent ?? null)";
    let close = "document.getElementById('model-menu').hidePopover()";
    prompt(&mut page, "Hello").await;
    page.until(&format!("{QUESTION} !== null")).await;
    page.run(&format!(
        "[...{QUESTION}.querySelectorAll('h5-button')].find((b) => b.textContent === 'Allow').click()"
    ))
    .await;
    page.until(
        "document.getElementById('history').textContent.includes('The folder holds one file.')",
    )
    .await;
    // The models its own Claude Code named carry no mark.
    assert_eq!(page.ask(mark).await, Ok(Value::Null));
    page.run(close).await;
    // A new chat offers them, marked as those of the chat before, also after a reload.
    prompt(&mut page, "/clear").await;
    page.until("JSON.parse(localStorage.getItem('brood.chat.alpha')).process === undefined")
        .await;
    assert_eq!(page.ask(mark).await, Ok(json!("From the last chat")));
    page.run(close).await;
    assert_eq!(
        offered(&mut page).await,
        json!(["Opus 5.6", "Haiku 4.5", "Default (Opus 5.6)", "Effort"])
    );
    page.reload().await;
    page.until(r##"document.querySelector('#workspaces [data-name="alpha"]') !== null"##)
        .await;
    page.run(OPEN_CHAT).await;
    assert_eq!(page.ask(mark).await, Ok(json!("From the last chat")));
    page.run(close).await;
    // Its own Claude Code names others, which replace them, unmarked.
    std::fs::write(
        home.join("models.json"),
        json!({ "models": [
            { "value": "default", "resolvedModel": "claude-sonnet-5-6", "displayName": "Default (recommended)" },
            { "value": "sonnet", "resolvedModel": "claude-sonnet-5-6", "displayName": "Sonnet 5.6" },
        ] })
        .to_string(),
    )
    .unwrap();
    prompt(&mut page, "Hello").await;
    page.until(
        "JSON.parse(localStorage.getItem('brood.chat.alpha')).models?.[1]?.value === 'sonnet'",
    )
    .await;
    assert_eq!(page.ask(mark).await, Ok(Value::Null));
    page.run(close).await;
    assert_eq!(
        offered(&mut page).await,
        json!([
            "Sonnet 5.6",
            "Default (Sonnet 5.6)",
            "Effort",
            "Restart Claude Code"
        ])
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn the_menus_offer_the_fixed_list_until_claude_code_names_models_and_keep_what_it_named() {
    let (home, _, claude) = conversations("page-models-read");
    speaking(&home, &claude);
    // An entry without a value or a name of text is left out; one that takes effort without
    // naming its levels takes each, and one that says nothing of effort takes the default alone.
    let models = json!({ "models": [
        { "value": "default", "resolvedModel": "claude-opus-5-6", "displayName": "Default (recommended)",
          "supportsEffort": true },
        { "value": "opus", "resolvedModel": "claude-opus-5-6", "displayName": "Opus 5.6",
          "supportsEffort": true, "supportedEffortLevels": ["low", "high"] },
        { "value": 7, "displayName": "Seven" },
        { "value": "nameless" },
        null,
        { "value": "claude-x-1", "displayName": "X 1" },
    ] });
    std::fs::write(home.join("models.json"), models.to_string()).unwrap();
    let served = Served::start_at(Fake::with(TWO), &claude, true, None, &home).await;
    let Some(mut page) = Page::open(&served, "models-read").await else {
        return;
    };
    page.until(r##"document.querySelector('#workspaces [data-name="alpha"]') !== null"##)
        .await;
    page.run(OPEN_CHAT).await;
    let every = json!(["Low", "Medium", "High", "Extra high", "Max", "Default"]);
    // Before any Claude Code answered, the fixed list.
    assert_eq!(
        offered(&mut page).await,
        json!([
            "Opus 5.5",
            "Fable 5.2",
            "Sonnet 5.5",
            "Haiku 5.5",
            "Default",
            "Effort"
        ])
    );
    assert_eq!(efforts(&mut page).await, every);
    prompt(&mut page, "Hello").await;
    page.until(&format!("{QUESTION} !== null")).await;
    let named = json!([
        "Opus 5.6",
        "X 1",
        "Default (Opus 5.6)",
        "Effort",
        "Restart Claude Code"
    ]);
    assert_eq!(offered(&mut page).await, named);
    assert_eq!(efforts(&mut page).await, every);
    // The page keeps each in the form the menus read it in.
    let kept = json!([
        { "value": "default", "displayName": "Default (recommended)",
          "resolvedModel": "claude-opus-5-6", "overflow": false, "efforts": null },
        { "value": "opus", "displayName": "Opus 5.6",
          "resolvedModel": "claude-opus-5-6", "overflow": false, "efforts": ["low", "high"] },
        { "value": "claude-x-1", "displayName": "X 1",
          "resolvedModel": "claude-x-1", "overflow": false, "efforts": [] },
    ]);
    let stored = "JSON.parse(localStorage.getItem('brood.chat.alpha')).models";
    assert_eq!(page.ask(stored).await, Ok(kept.clone()));
    prompt(&mut page, "/model opus").await;
    page.until(&format!("{SHOWN_MODEL} === 'Opus 5.6'")).await;
    assert_eq!(efforts(&mut page).await, json!(["Low", "High", "Default"]));
    prompt(&mut page, "/model claude-x-1").await;
    page.until(&format!("{SHOWN_MODEL} === 'X 1'")).await;
    assert_eq!(efforts(&mut page).await, json!(["Default"]));
    page.run(&format!(
        "[...{QUESTION}.querySelectorAll('h5-button')].find((b) => b.textContent === 'Allow').click()"
    ))
    .await;
    page.until(
        "document.getElementById('history').textContent.includes('The folder holds one file.')",
    )
    .await;
    // A Claude Code that names no models leaves those the last one named, still marked as theirs.
    std::fs::remove_file(home.join("models.json")).unwrap();
    // A dialog would stop the page; what it says shows on it.
    page.run("window.alert = (text) => document.body.append(`alert: ${text}`)")
        .await;
    prompt(&mut page, "/clear").await;
    page.until("JSON.parse(localStorage.getItem('brood.chat.alpha')).process === undefined")
        .await;
    prompt(&mut page, "Hello again").await;
    controls_until(&home, &["initialize"], |asked| asked.len() == 2).await;
    page.until(&format!("{QUESTION} !== null")).await;
    assert_eq!(offered(&mut page).await, named);
    assert_eq!(page.ask(stored).await, Ok(kept));
    let mark = "(document.getElementById('model-menu').showPopover(), \
                document.querySelector('#model-menu > .kept')?.textContent ?? null)";
    assert_eq!(page.ask(mark).await, Ok(json!("From the last chat")));
}

/// The models of a Claude Code that names Sonnet beside Opus, as one may after its account was
/// offered another model.
fn sonnet_offered_since(home: &std::path::Path) {
    let models = json!({ "models": [
        { "value": "default", "resolvedModel": "claude-opus-5-6", "displayName": "Default (recommended)",
          "supportsEffort": true, "supportedEffortLevels": ["low", "medium", "high"] },
        { "value": "opus", "resolvedModel": "claude-opus-5-6", "displayName": "Opus 5.6",
          "supportsEffort": true, "supportedEffortLevels": ["low", "medium", "high"] },
        { "value": "sonnet", "resolvedModel": "claude-sonnet-5-6", "displayName": "Sonnet 5.6",
          "supportsEffort": true, "supportedEffortLevels": ["low", "medium", "high"] },
    ] });
    std::fs::write(home.join("models.json"), models.to_string()).unwrap();
}

const MARK: &str = "(document.getElementById('model-menu').showPopover(), \
                    document.querySelector('#model-menu > .kept')?.textContent ?? null)";
const CLOSE_MODELS: &str = "document.getElementById('model-menu').hidePopover()";
const STORED_MODELS: &str =
    "JSON.parse(localStorage.getItem('brood.chat.alpha')).models.map((m) => m.value)";
const ALLOW: &str = "[...document.querySelector('#questions .question').querySelectorAll('h5-button')]\
                     .find((b) => b.textContent === 'Allow').click()";

/// Opens the page again, on the chat of `alpha`.
async fn reopened(page: &mut Page) {
    page.reload().await;
    page.until(r##"document.querySelector('#workspaces [data-name="alpha"]') !== null"##)
        .await;
    page.run(OPEN_CHAT).await;
}

#[tokio::test(flavor = "multi_thread")]
async fn a_page_that_attaches_to_a_running_claude_code_asks_it_for_its_models_again() {
    //! Verifies: API-chat-holds-one-restartable-claude G-34
    let (home, _, claude) = conversations("page-models-asked-anew");
    speaking(&home, &claude);
    haiku_without_effort(&home);
    let served = Served::start_at(Fake::with(TWO), &claude, true, None, &home).await;
    let Some(mut page) = Page::open(&served, "models-asked-anew").await else {
        return;
    };
    page.until(r##"document.querySelector('#workspaces [data-name="alpha"]') !== null"##)
        .await;
    page.run(OPEN_CHAT).await;
    prompt(&mut page, "Hello").await;
    page.until(&format!("{QUESTION} !== null")).await;
    // Chosen after Claude Code started, while its turn waits on the permission.
    prompt(&mut page, "/model opus").await;
    prompt(&mut page, "/effort high").await;
    prompt(&mut page, "/mode plan").await;
    controls_until(&home, &["set_permission_mode"], |asked| !asked.is_empty()).await;
    // Claude Code names others by now.
    sonnet_offered_since(&home);
    reopened(&mut page).await;
    page.until(&format!("{QUESTION} !== null")).await;
    page.until(&format!("{STORED_MODELS}.includes('sonnet')"))
        .await;
    assert_eq!(page.ask(MARK).await, Ok(Value::Null));
    page.run(CLOSE_MODELS).await;
    assert_eq!(
        offered(&mut page).await,
        json!([
            "Opus 5.6",
            "Sonnet 5.6",
            "Default (Opus 5.6)",
            "Effort",
            "Restart Claude Code"
        ])
    );
    // Pin: the options chosen stay chosen.
    page.until(&format!("{SHOWN_MODEL} === 'Opus 5.6High'"))
        .await;
    assert_eq!(
        page.ask("document.getElementById('chat-mode').textContent")
            .await,
        Ok(json!("Plan"))
    );
    page.run(ALLOW).await;
    page.until(
        "document.getElementById('chat').textContent.includes('The folder holds one file.')",
    )
    .await;
    let started = std::fs::read_to_string(home.join("started")).unwrap();
    assert_eq!(started.lines().count(), 1, "{started}");
}

#[tokio::test(flavor = "multi_thread")]
async fn a_running_claude_code_that_refuses_to_name_its_models_again_leaves_the_kept_ones() {
    //! Verifies: API-chat-holds-one-restartable-claude G-34
    let (home, _, claude) = conversations("page-models-not-asked-anew");
    speaking(&home, &claude);
    haiku_without_effort(&home);
    let served = Served::start_at(Fake::with(TWO), &claude, true, None, &home).await;
    let Some(mut page) = Page::open(&served, "models-not-asked-anew").await else {
        return;
    };
    page.until(r##"document.querySelector('#workspaces [data-name="alpha"]') !== null"##)
        .await;
    page.run(OPEN_CHAT).await;
    prompt(&mut page, "Hello").await;
    page.until(&format!("{QUESTION} !== null")).await;
    page.run(ALLOW).await;
    page.until(
        "document.getElementById('chat').textContent.includes('The folder holds one file.')",
    )
    .await;
    let kept = json!(["default", "opus", "haiku"]);
    let listed = json!([
        "Opus 5.6",
        "Haiku 4.5",
        "Default (Opus 5.6)",
        "Effort",
        "Restart Claude Code"
    ]);
    // One refuses the question, one names no models, and one refuses it where the chat's models
    // are marked as those of the chat before.
    sonnet_offered_since(&home);
    std::fs::write(home.join("refuses-initialize"), "").unwrap();
    for asked in [2, 3, 4] {
        if asked == 3 {
            std::fs::remove_file(home.join("refuses-initialize")).unwrap();
            std::fs::remove_file(home.join("models.json")).unwrap();
        }
        let mark = if asked == 4 {
            sonnet_offered_since(&home);
            std::fs::write(home.join("refuses-initialize"), "").unwrap();
            // Set as the next document loads, since the page leaving saves the chat it holds.
            let marked = "localStorage.setItem('brood.chat.alpha', JSON.stringify({ \
                          ...JSON.parse(localStorage.getItem('brood.chat.alpha')), modelsKept: true }))";
            page.call(
                "Page.addScriptToEvaluateOnNewDocument",
                json!({ "source": marked }),
            )
            .await;
            json!("From the last chat")
        } else {
            Value::Null
        };
        reopened(&mut page).await;
        controls_until(&home, &["initialize"], |a| a.len() == asked).await;
        assert_eq!(page.ask(STORED_MODELS).await, Ok(kept.clone()));
        assert_eq!(page.ask(MARK).await, Ok(mark));
        page.run(CLOSE_MODELS).await;
        assert_eq!(offered(&mut page).await, listed);
    }
    // The chat takes prompts as before, in the same Claude Code.
    prompt(&mut page, "Again").await;
    page.until(&format!("{QUESTION} !== null")).await;
    assert_eq!(page.ask(STORED_MODELS).await, Ok(kept));
    let started = std::fs::read_to_string(home.join("started")).unwrap();
    assert_eq!(started.lines().count(), 1, "{started}");
}

#[tokio::test(flavor = "multi_thread")]
async fn the_model_menu_restarts_claude_code_so_that_it_names_its_models_anew() {
    //! Verifies: API-chat-holds-one-restartable-claude G-34
    let (home, transcripts, claude) = conversations("page-models-restart");
    speaking(&home, &claude);
    haiku_without_effort(&home);
    // The conversation the stand-in names, which a restart resumes.
    let id = "44444444-4444-4444-8444-444444444444";
    std::fs::write(
        transcripts.join(format!("{id}.jsonl")),
        line(1, "user", "Said before") + "\n",
    )
    .unwrap();
    let served = Served::start_at(Fake::with(TWO), &claude, true, None, &home).await;
    let Some(mut page) = Page::open(&served, "models-restart").await else {
        return;
    };
    page.until(r##"document.querySelector('#workspaces [data-name="alpha"]') !== null"##)
        .await;
    page.run(OPEN_CHAT).await;
    let entry = "(document.getElementById('model-menu').showPopover(), \
                 document.getElementById('restart-entry')?.disabled ?? null)";
    // A chat that holds no Claude Code has nothing to restart.
    assert_eq!(page.ask(entry).await, Ok(Value::Null));
    page.run(CLOSE_MODELS).await;
    prompt(&mut page, "Hello").await;
    page.until(&format!("{QUESTION} !== null")).await;
    // Not while a permission question waits.
    assert_eq!(page.ask(entry).await, Ok(json!(true)));
    page.run(CLOSE_MODELS).await;
    page.run(ALLOW).await;
    page.until(
        "document.getElementById('chat').textContent.includes('The folder holds one file.')",
    )
    .await;
    // Nor while Remote Control runs.
    page.run("document.getElementById('remote').click()").await;
    page.until("document.getElementById('remote').pressed === true")
        .await;
    assert_eq!(page.ask(entry).await, Ok(json!(true)));
    page.run(CLOSE_MODELS).await;
    page.run("document.getElementById('remote').click()").await;
    page.until("document.getElementById('remote').pressed === false")
        .await;
    assert_eq!(page.ask(entry).await, Ok(json!(false)));
    page.run(CLOSE_MODELS).await;
    prompt(&mut page, "/model opus").await;
    prompt(&mut page, "/effort high").await;
    // The account offers another model by now.
    sonnet_offered_since(&home);
    page.run(
        "(document.getElementById('model-menu').showPopover(), \
              document.getElementById('restart-entry').click())",
    )
    .await;
    page.until(&format!("{STORED_MODELS}.includes('sonnet')"))
        .await;
    let started = std::fs::read_to_string(home.join("started")).unwrap();
    let lines: Vec<_> = started.lines().collect();
    assert_eq!(lines.len(), 2, "{started}");
    assert!(
        lines[1].contains(&format!("--resume {id}"))
            && lines[1].contains("--model opus --effort high --permission-mode acceptEdits"),
        "{started}"
    );
    assert_eq!(page.ask(MARK).await, Ok(Value::Null));
    page.run(CLOSE_MODELS).await;
    assert_eq!(
        offered(&mut page).await,
        json!([
            "Opus 5.6",
            "Sonnet 5.6",
            "Default (Opus 5.6)",
            "Effort",
            "Restart Claude Code"
        ])
    );
    // A start that fails says so, and the next prompt starts Claude Code again.
    std::fs::write(home.join("fails-start"), "").unwrap();
    page.run(
        "(document.getElementById('model-menu').showPopover(), \
              document.getElementById('restart-entry').click())",
    )
    .await;
    page.until("document.querySelector('#chat .message.error')?.textContent.includes('Claude Code ended with status 1')")
        .await;
    std::fs::remove_file(home.join("fails-start")).unwrap();
    prompt(&mut page, "Again").await;
    page.until(&format!("{QUESTION} !== null")).await;
    let started = std::fs::read_to_string(home.join("started")).unwrap();
    assert_eq!(started.lines().count(), 4, "{started}");
    // Nor while Claude Code works on a turn that asks nothing yet.
    page.run(ALLOW).await;
    page.until(&format!("{QUESTION} === null")).await;
    std::fs::write(home.join("holds-turn"), "").unwrap();
    prompt(&mut page, "Work on").await;
    page.until("document.getElementById('chat').textContent.includes('I work on it.')")
        .await;
    assert_eq!(page.ask(entry).await, Ok(json!(true)));
}

#[tokio::test(flavor = "multi_thread")]
async fn the_sidebar_is_as_wide_as_claude_s() {
    let (home, _, claude) = conversations("page-sidebar");
    let served = Served::start_at(Fake::with(TWO), &claude, true, None, &home).await;
    let Some(mut page) = Page::open(&served, "sidebar").await else {
        return;
    };
    page.until(r##"document.querySelector('#workspaces [data-name="alpha"]') !== null"##)
        .await;
    let width = |id: &str| format!("document.getElementById('{id}').getBoundingClientRect().width");
    // In a window wider than 64rem, as the page tests open it.
    assert_eq!(page.ask(&width("sidebar")).await, Ok(json!(288)));
    // In a window of 900 pixels too, inside the 64rem (1024 pixels) of the narrow block, where the
    // details keep their 16rem.
    page.call(
        "Emulation.setDeviceMetricsOverride",
        json!({ "width": 900, "height": 700, "deviceScaleFactor": 1, "mobile": false }),
    )
    .await;
    page.run(r##"document.querySelector('#workspaces [data-name="alpha"]').shadowRoot.querySelector('[part=main]').click()"##)
        .await;
    page.until(&format!("{} === 240", width("details"))).await;
    assert_eq!(page.ask(&width("sidebar")).await, Ok(json!(288)));
}

/// The controls the page draws itself, as it loads with a Workspace listed. Each control that moves
/// to facet lowers it; none raises it.
const OWN_CONTROLS: u64 = 5;

#[tokio::test(flavor = "multi_thread")]
async fn the_controls_of_the_web_ui_move_to_facet_and_none_is_added_of_its_own() {
    //! Verifies: ARC-web-ui-controls-from-facet
    let (home, _, claude) = conversations("page-own-controls");
    let served = Served::start_at(Fake::with(TWO), &claude, true, None, &home).await;
    let Some(mut page) = Page::open(&served, "own-controls").await else {
        return;
    };
    page.until(r##"document.querySelector('#workspaces [data-name="alpha"]') !== null"##)
        .await;
    // facet's controls lie in their shadow roots, which the query does not enter.
    let own = "document.querySelectorAll('button, input, select, textarea, [role=switch]').length";
    assert_eq!(
        page.ask(own).await,
        Ok(json!(OWN_CONTROLS)),
        "a control of the page's own came or went: one that moved to facet lowers OWN_CONTROLS"
    );
    // The icon of each section of the settings lies in facet's slot for it (facet's #57).
    assert_eq!(
        page.ask(
            "(() => { const e = [...document.querySelectorAll('.settings > .sections h5-entry')]; \
             return e.length > 0 && e.every((n) => n.querySelector('svg')?.assignedSlot?.name === 'icon'); })()"
        )
        .await,
        Ok(json!(true)),
        "the icon of a section of the settings lies outside facet's slot icon"
    );
    // An action that destroys takes facet's tone for it.
    assert_eq!(
        page.ask(
            "['#container-remove', '#remove-go', '#remove-workspace'].map((s) => { \
               const e = document.querySelector(s); return e.tone ?? e.dataset.tone; })"
        )
        .await,
        Ok(json!(["error", "error", "error"]))
    );
    // A state shows as facet's tag, its tone by the kind of state.
    assert_eq!(
        page.ask(
            r##"[document.querySelector('#workspaces [data-name="alpha"] .state'), document.getElementById('connection')]
                .map((t) => `${t.localName} ${t.getAttribute('tone')} ${t.textContent}`)"##
        )
        .await,
        Ok(json!(["h5-tag success running", "h5-tag success live"]))
    );
}

// Verifies: ARC-web-ui-controls-from-facet API-foreign-containers-started-stopped-removed
#[tokio::test(flavor = "multi_thread")]
async fn the_containers_of_a_compose_project_are_a_group_of_facets_list_that_records_its_fold() {
    let (home, _, claude) = conversations("page-container-groups");
    let fake = with_others();
    for c in fake.others.lock().unwrap().iter_mut() {
        if c.name == "db" || c.name == "old" {
            c.labels
                .insert("com.docker.compose.project".into(), "shop".into());
        }
    }
    let served = Served::start_at(fake, &claude, true, None, &home).await;
    let Some(mut page) = Page::open(&served, "container-groups").await else {
        return;
    };
    let group = "document.querySelector('#containers h5-entry-group[data-project=shop]')";
    page.until(&format!("{group} !== null")).await;
    // The project's containers are facet's entries in its group, the count of those running beside
    // its name.
    assert_eq!(
        page.ask(&format!(
            "[[...{group}.querySelectorAll('h5-entry')].map((e) => e.value), \
              {group}.querySelector('[slot=count]').textContent]"
        ))
        .await,
        Ok(json!([["id-db", "id-old"], "1/2 running"]))
    );
    // An entry's action shows its container, and the entry is current.
    let db = "document.querySelector('#containers h5-entry[value=id-db]')";
    page.run(&format!(
        "{db}.shadowRoot.querySelector('[part=main]').click()"
    ))
    .await;
    page.until(&format!(
        "{db}.current === true && !document.getElementById('container').hidden"
    ))
    .await;
    // Folded, the group marks that it holds the container shown, and the fold is kept.
    let heading = format!("{group}.shadowRoot.querySelector('[part~=heading]')");
    page.run(&format!("{heading}.click()")).await;
    page.until(&format!(
        "{heading}.getAttribute('part') === 'heading current'"
    ))
    .await;
    assert_eq!(
        page.ask("JSON.parse(localStorage.getItem('brood.folded')).includes('shop')")
            .await,
        Ok(json!(true))
    );
    page.run(&format!("{heading}.click()")).await;
    page.until("!JSON.parse(localStorage.getItem('brood.folded')).includes('shop')")
        .await;
}

// Verifies: ARC-web-ui-controls-from-facet API-volumes-networks-watched-read-only
#[tokio::test(flavor = "multi_thread")]
async fn the_containers_that_use_a_volume_are_facets_entries_and_brood_s_own_are_named() {
    let (home, _, claude) = conversations("page-volume-users");
    let served = Served::start_at(with_volumes_and_networks(), &claude, true, None, &home).await;
    let Some(mut page) = Page::open(&served, "volume-users").await else {
        return;
    };
    let volume = |name: &str| format!("document.querySelector('#volumes h5-entry[value={name}]')");
    let open = |name: &str| {
        format!(
            "{}.shadowRoot.querySelector('[part=main]').click()",
            volume(name)
        )
    };
    let users = "[[...document.querySelectorAll('#object-users h5-entry')].map((e) => e.value), \
                 document.getElementById('object-brood-users').textContent, \
                 document.getElementById('no-object-users').hidden]";
    page.until(&format!("{} !== null", volume("dc-projects")))
        .await;
    // Brood's own helper opens nothing, so it is named beside its tag.
    page.run(&open("dc-projects")).await;
    page.until("document.getElementById('object-title').textContent === 'dc-projects'")
        .await;
    assert_eq!(
        page.ask(users).await,
        Ok(json!([[], "brood-cloneBrood", true]))
    );
    // Another's container is facet's entry, whose action shows it.
    page.run(&open("shop_data")).await;
    page.until("document.getElementById('object-title').textContent === 'shop_data'")
        .await;
    assert_eq!(page.ask(users).await, Ok(json!([["id-db"], "", true])));
    page.run(
        "document.querySelector('#object-users h5-entry').shadowRoot.querySelector('[part=main]').click()",
    )
    .await;
    page.until("!document.getElementById('container').hidden && document.querySelector('#containers h5-entry[value=id-db]').current")
        .await;
}

/// Chooses `value` in facet's menu `menu`, which is open: a click on the item that stands for its
/// `<option>`.
fn choose(menu: &str, value: &str) -> String {
    format!(
        "{{ const m = document.getElementById('{menu}'); \
         const i = [...m.querySelectorAll(':scope > option')].findIndex((o) => o.value === '{value}'); \
         m.shadowRoot.querySelectorAll('[part~=option]')[i].click(); }}"
    )
}

/// Chooses the tab `value` in facet's tabs of a Workspace, as a click on it.
fn tab(value: &str) -> String {
    format!(
        "{{ const t = document.getElementById('tabs'); \
         const i = [...t.querySelectorAll(':scope > option')].findIndex((o) => o.value === '{value}'); \
         t.shadowRoot.querySelectorAll('[part~=tab]')[i].click(); }}"
    )
}

#[tokio::test(flavor = "multi_thread")]
async fn a_locked_workspace_keeps_its_tabs_and_a_running_one_shows_each() {
    //! Verifies: ARC-web-ui-controls-from-facet
    let (home, _, claude) = conversations("page-locked-tabs");
    let served = Served::start_at(Fake::with(TWO), &claude, true, None, &home).await;
    let Some(mut page) = Page::open(&served, "locked-tabs").await else {
        return;
    };
    let pick = |name: &str| {
        format!(
            r##"document.querySelector('#workspaces [data-name="{name}"]').shadowRoot.querySelector('[part=main]').click()"##
        )
    };
    let shown = "['terminal', 'claude', 'files', 'run']\
                 .filter((t) => !document.getElementById(`tab-${t}`).hidden).join()";
    page.until(r##"document.querySelector('#workspaces [data-name="beta"]') !== null"##)
        .await;
    // A Workspace that does not run: its tabs are facet's and disabled, and a click on one shows
    // no other.
    page.run(&pick("beta")).await;
    page.until("document.getElementById('tabs').disabled").await;
    assert_eq!(
        page.ask("document.getElementById('tabs').localName").await,
        Ok(json!("h5-tabs"))
    );
    page.run(&tab("files")).await;
    assert_eq!(
        page.ask("document.getElementById('tabs').value").await,
        Ok(json!("terminal"))
    );
    // One that runs: its tabs are enabled, and a click shows the tab chosen alone.
    page.run(&pick("alpha")).await;
    page.until("!document.getElementById('tabs').disabled")
        .await;
    page.run(&tab("files")).await;
    page.until(&format!("{shown} === 'files'")).await;
    page.run(&tab("terminal")).await;
    page.until(&format!("{shown} === 'terminal'")).await;
}

#[tokio::test(flavor = "multi_thread")]
async fn the_lists_and_tools_of_a_workspaces_tabs_are_facets() {
    //! Verifies: ARC-web-ui-controls-from-facet
    let folder = std::env::temp_dir().join(format!("brood-page-run-tools-{}", std::process::id()));
    std::fs::create_dir_all(folder.join(".vscode")).unwrap();
    std::fs::write(
        folder.join(".vscode/tasks.json"),
        r#"{ "tasks": [{ "label": "hello", "type": "shell", "command": "true" }] }"#,
    )
    .unwrap();
    let fake = Fake::with(TWO);
    *fake.folder.lock().unwrap() = Some(std::fs::canonicalize(&folder).unwrap());
    // The folder goes when the test ends, passed or failed.
    struct Gone(std::path::PathBuf);
    impl Drop for Gone {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }
    let _gone = Gone(folder.clone());
    let (home, _, claude) = conversations("page-run-tools");
    let served = Served::start_at(fake, &claude, true, None, &home).await;
    let Some(mut page) = Page::open(&served, "run-tools").await else {
        return;
    };
    page.until(r##"document.querySelector('#workspaces [data-name="alpha"]') !== null"##)
        .await;
    page.run(r##"document.querySelector('#workspaces [data-name="alpha"]').shadowRoot.querySelector('[part=main]').click()"##)
        .await;
    // The shell the page opens is a Session with its tools.
    page.until("document.querySelectorAll('#session-list .tool').length === 3")
        .await;
    page.run(&tab("run")).await;
    page.until("document.querySelector('#run-tasks .run-tools > *') !== null")
        .await;
    assert_eq!(
        page.ask(
            "[...document.querySelectorAll('#session-list .tool, #run-tasks .run-tools > *')]\
             .map((b) => b.localName)"
        )
        .await,
        Ok(json!([
            "h5-icon-button",
            "h5-icon-button",
            "h5-icon-button",
            "h5-icon-button"
        ]))
    );
    // The task is facet's entry, and its action shows it.
    let task = "document.querySelector('#run-tasks h5-entry')";
    page.run(&format!(
        "{task}.shadowRoot.querySelector('[part=main]').click()"
    ))
    .await;
    page.until(&format!(
        "{task}.current === true && document.getElementById('run-title').textContent === 'hello'"
    ))
    .await;
    // The files are facet's entries; a folder's action lists it.
    page.run(&tab("files")).await;
    let folder = "[...document.querySelectorAll('#entries h5-entry')].find((e) => e.textContent === '.vscode/')";
    page.until(&format!("{folder} !== undefined")).await;
    page.run(&format!(
        "{folder}.shadowRoot.querySelector('[part=main]').click()"
    ))
    .await;
    page.until(
        "[...document.querySelectorAll('#entries h5-entry')].some((e) => e.value.endsWith('/.vscode/tasks.json')) \
         && document.getElementById('crumbs').textContent.endsWith('.vscode')",
    )
    .await;
}

#[tokio::test(flavor = "multi_thread")]
async fn the_menu_of_a_workspace_offers_what_its_state_allows_however_it_opens() {
    let (home, _, claude) = conversations("page-menu-offers");
    let fake = Fake::with(TWO);
    let served = Served::start_at(fake.clone(), &claude, true, None, &home).await;
    let Some(mut page) = Page::open(&served, "menu-offers").await else {
        return;
    };
    // What the menu offers, read without opening it: the keys open it without a click.
    let offers =
        "['start-workspace', 'stop-workspace'].map((id) => document.getElementById(id).disabled)";
    let pick = |name: &str| {
        format!(
            r##"document.querySelector('#workspaces [data-name="{name}"]').shadowRoot.querySelector('[part=main]').click()"##
        )
    };
    page.until(r##"document.querySelector('#workspaces [data-name="beta"]') !== null"##)
        .await;
    // A Workspace that runs can stop and not start; one that does not, the other way round.
    page.run(&pick("alpha")).await;
    page.until(&format!("JSON.stringify({offers}) === '[true,false]'"))
        .await;
    page.run(&pick("beta")).await;
    page.until(&format!("JSON.stringify({offers}) === '[false,true]'"))
        .await;
    // A state that changes while the Workspace is selected changes what its menu offers.
    fake.set_state("beta", "running");
    page.until(&format!("JSON.stringify({offers}) === '[true,false]'"))
        .await;
}

/// The page of a question of `AskUserQuestion` that shows, and its rows.
const SHOWN: &str = "document.querySelector('#questions .question .page:not([hidden])')";

/// The row of the shown page whose label is `label`, or the row "Something else".
fn row(label: &str) -> String {
    format!(
        "[...{SHOWN}.querySelectorAll('[role=\"radio\"], [role=\"checkbox\"]')]\
         .find((r) => r.querySelector('.label').textContent === '{label}')"
    )
}

/// The button of the card that sends the answers.
const SEND: &str = "document.querySelector('#questions .question .send-answers')";

/// Opens the chat of `alpha` where Claude Code asks `questions` by `AskUserQuestion` for the first
/// prompt, and waits for the card. The server must outlive the page.
async fn asked(case: &str, questions: Value) -> Option<(Page, std::path::PathBuf, Served)> {
    let (home, _, claude) = conversations(case);
    speaking_with(
        &home,
        &claude,
        "AskUserQuestion",
        &json!({ "questions": questions }),
    );
    let served = Served::start_at(Fake::with(TWO), &claude, true, None, &home).await;
    let mut page = Page::open(&served, case).await?;
    page.until(r##"document.querySelector('#workspaces [data-name="alpha"]') !== null"##)
        .await;
    page.run(OPEN_CHAT).await;
    // A dialog would stop the page; what it says shows in the failure.
    page.run("window.alert = (text) => document.body.append(`alert: ${text}`)")
        .await;
    prompt(&mut page, "Ask me.").await;
    page.until(&format!("{SHOWN} !== null")).await;
    // While Claude Code waits, a badge says so.
    page.until(
        "document.querySelector('#questions .needs-input')?.textContent === 'Needs your input'",
    )
    .await;
    Some((page, home, served))
}

/// What Claude Code was answered, once it was.
async fn answered(page: &mut Page, home: &std::path::Path) -> Value {
    page.until(&format!("{QUESTION} === null")).await;
    // The badge goes with the card it stood under.
    page.until("document.querySelector('#questions .needs-input') === null")
        .await;
    wait::found("Claude Code got no answer", async || {
        let text = std::fs::read_to_string(home.join("answered")).ok()?;
        let answer: Value = serde_json::from_str(text.lines().next()?).unwrap();
        Some(answer["response"]["response"].clone())
    })
    .await
}

/// A key pressed and let go on what has the focus.
async fn press(page: &mut Page, key: &str) {
    let (code, text, number) = match key {
        "ArrowLeft" => (key.to_string(), String::new(), 37),
        "ArrowUp" => (key.to_string(), String::new(), 38),
        "ArrowRight" => (key.to_string(), String::new(), 39),
        "ArrowDown" => (key.to_string(), String::new(), 40),
        "Enter" => (key.to_string(), "\r".to_string(), 13),
        letter => (
            format!("Key{}", letter.to_uppercase()),
            letter.to_string(),
            u32::from(letter.to_uppercase().as_bytes()[0]),
        ),
    };
    for kind in ["keyDown", "keyUp"] {
        let text = if kind == "keyDown" { text.as_str() } else { "" };
        page.call(
            "Input.dispatchKeyEvent",
            json!({ "type": kind, "key": key, "code": code, "windowsVirtualKeyCode": number, "text": text }),
        )
        .await;
    }
}

/// The pointer moved to the middle of what `at` finds, and there pressed and let go where `click`.
async fn point(page: &mut Page, at: &str, click: bool) {
    let middle = format!(
        "(() => {{ const r = ({at}).getBoundingClientRect(); return [r.x + r.width / 2, r.y + r.height / 2]; }})()"
    );
    let xy = page.ask(&middle).await.unwrap();
    let (x, y) = (xy[0].as_f64().unwrap(), xy[1].as_f64().unwrap());
    let kinds: &[&str] = if click {
        &["mouseMoved", "mousePressed", "mouseReleased"]
    } else {
        &["mouseMoved"]
    };
    for kind in kinds {
        page.call(
            "Input.dispatchMouseEvent",
            json!({ "type": kind, "x": x, "y": y, "button": "left", "clickCount": 1 }),
        )
        .await;
    }
}

/// Shift and Tab pressed and let go: the focus goes back.
async fn back_tab(page: &mut Page) {
    for kind in ["keyDown", "keyUp"] {
        page.call(
            "Input.dispatchKeyEvent",
            json!({ "type": kind, "key": "Tab", "code": "Tab", "windowsVirtualKeyCode": 9, "modifiers": 8 }),
        )
        .await;
    }
}

fn two_questions() -> Value {
    json!([
        { "question": "Which database?", "header": "Store", "multiSelect": false, "options": [
            { "label": "Postgres", "description": "A server of its own" },
            { "label": "SQLite", "description": "A file" },
        ] },
        { "question": "Which port?", "header": "Port", "multiSelect": false, "options": [
            { "label": "5432", "description": "The usual one" },
            { "label": "8080", "description": "Another" },
        ] },
    ])
}

#[tokio::test(flavor = "multi_thread")]
async fn a_question_card_pages_between_its_questions_and_a_choice_moves_to_the_next() {
    //! Verifies: API-chat-holds-one-restartable-claude G-34
    let Some((mut page, home, _served)) = asked("ask-pages", two_questions()).await else {
        return;
    };
    let count = format!("{QUESTION}.querySelector('.pager .count').textContent");
    let asks = format!("{SHOWN}.querySelector('.ask').textContent");
    let previous = format!("{QUESTION}.querySelector('.pager [aria-label=\"Previous question\"]')");
    let next = format!("{QUESTION}.querySelector('.pager [aria-label=\"Next question\"]')");
    // One question shows at a time, with its header and its own label for the rows.
    page.until(&format!(
        "{count} === '1 of 2' && {asks} === 'Which database?' && {previous}.disabled && \
         {SHOWN}.querySelector('.header').textContent === 'Store' && \
         {SHOWN}.querySelector('[role=\"radiogroup\"]').ariaLabel === 'Which database?' && \
         {QUESTION}.querySelectorAll('.page:not([hidden])').length === 1"
    ))
    .await;
    page.run(&format!("{next}.click()")).await;
    page.until(&format!(
        "{count} === '2 of 2' && {asks} === 'Which port?' && {next}.disabled"
    ))
    .await;
    page.run(&format!("{previous}.click()")).await;
    page.until(&format!(
        "{count} === '1 of 2' && {asks} === 'Which database?'"
    ))
    .await;
    // A single choice moves on to the question not answered yet.
    page.run(&format!("{}.click()", row("SQLite"))).await;
    page.until(&format!("{count} === '2 of 2' && {asks} === 'Which port?'"))
        .await;
    page.run(&format!("{previous}.click()")).await;
    page.until(&format!(
        "{}.ariaChecked === 'true' && {}.ariaChecked === 'false' && \
         {}.querySelector('.letter').textContent === 'B'",
        row("SQLite"),
        row("Postgres"),
        row("SQLite")
    ))
    .await;
    page.run(&format!("{next}.click()")).await;
    page.run(&format!("{}.click()", row("8080"))).await;
    // All are answered, so it stays where it is.
    page.until(&format!(
        "{count} === '2 of 2' && {}.ariaChecked === 'true'",
        row("8080")
    ))
    .await;
    page.run(&format!("{SEND}.click()")).await;
    let response = answered(&mut page, &home).await;
    assert_eq!(response["behavior"], "allow", "{response}");
    assert_eq!(
        response["updatedInput"],
        json!({
            "questions": two_questions(),
            "answers": { "Which database?": "SQLite", "Which port?": "8080" },
        })
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn send_all_stays_disabled_until_every_question_has_an_answer_and_decline_denies() {
    //! Verifies: API-chat-holds-one-restartable-claude G-34
    let Some((mut page, home, _served)) = asked("ask-send-all", two_questions()).await else {
        return;
    };
    page.until(&format!(
        "{SEND}.textContent === 'Send all' && {SEND}.disabled"
    ))
    .await;
    page.run(&format!("{}.click()", row("Postgres"))).await;
    page.until(&format!(
        "{SHOWN}.querySelector('.ask').textContent === 'Which port?'"
    ))
    .await;
    assert_eq!(page.ask(&format!("{SEND}.disabled")).await, Ok(json!(true)));
    // A click on it sends nothing.
    page.run(&format!("{SEND}.click()")).await;
    page.run(&format!("{}.click()", row("5432"))).await;
    page.until(&format!("!{SEND}.disabled")).await;
    assert!(!home.join("answered").exists());
    // The user may still decline it all.
    page.run(&format!(
        "[...{QUESTION}.querySelectorAll('h5-button')].find((b) => b.textContent === 'Decline').click()"
    ))
    .await;
    let response = answered(&mut page, &home).await;
    assert_eq!(
        response,
        json!({ "behavior": "deny", "message": "The user declined it." })
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn something_else_becomes_a_field_whose_text_is_sent_in_place_of_a_choice() {
    //! Verifies: API-chat-holds-one-restartable-claude G-34
    let questions = json!([{ "question": "Which cache?", "header": "Cache", "multiSelect": false, "options": [
        { "label": "None", "description": "No cache" },
        { "label": "Memory", "description": "In the process" },
    ] }]);
    let Some((mut page, home, _served)) = asked("ask-else", questions.clone()).await else {
        return;
    };
    let field = format!("{SHOWN}.querySelector('.other + h5-field-text')");
    // One question has no pages, and its button sends it alone.
    page.until(&format!(
        "{SEND}.textContent === 'Send' && {QUESTION}.querySelector('.pager').hidden && \
         {}.querySelector('.letter').textContent === 'C' && {field}.hidden && !{field}.checkVisibility()",
        row("Something else")
    ))
    .await;
    page.run(&format!("{}.click()", row("Memory"))).await;
    page.until(&format!("!{SEND}.disabled")).await;
    page.run(&format!("{}.click()", row("Something else")))
        .await;
    // It takes the place of the choice, and waits for its text.
    page.until(&format!(
        "!{field}.hidden && document.activeElement === {field} && \
         {field}.ariaLabel === 'Something else: Which cache?' && \
         {}.ariaChecked === 'false' && {}.ariaChecked === 'true' && {SEND}.disabled",
        row("Memory"),
        row("Something else")
    ))
    .await;
    page.run(&format!(
        "{field}.value = ' Redis '; {field}.dispatchEvent(new Event('input', {{ bubbles: true }}))"
    ))
    .await;
    page.until(&format!("!{SEND}.disabled")).await;
    page.run(&format!("{SEND}.click()")).await;
    let response = answered(&mut page, &home).await;
    assert_eq!(
        response["updatedInput"],
        json!({ "questions": questions, "answers": { "Which cache?": "Redis" } })
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn a_multi_select_question_takes_several_options_and_something_else_beside_them() {
    //! Verifies: API-chat-holds-one-restartable-claude G-34
    let questions = json!([{ "question": "What runs?", "header": "Checks", "multiSelect": true, "options": [
        { "label": "Lint", "description": "" },
        { "label": "Test", "description": "" },
        { "label": "Build", "description": "" },
    ] }]);
    let Some((mut page, home, _served)) = asked("ask-multi", questions.clone()).await else {
        return;
    };
    page.until(&format!(
        "{SHOWN}.querySelector('[role=\"group\"]').ariaLabel === 'What runs?' && \
         {SHOWN}.querySelectorAll('[role=\"checkbox\"]').length === 4 && \
         {SHOWN}.querySelectorAll('[role=\"radio\"]').length === 0"
    ))
    .await;
    for label in ["Build", "Lint", "Test", "Test"] {
        page.run(&format!("{}.click()", row(label))).await;
    }
    page.run(&format!("{}.click()", row("Something else")))
        .await;
    let field = format!("{SHOWN}.querySelector('.other + h5-field-text')");
    page.until(&format!(
        "{}.ariaChecked === 'true' && {}.ariaChecked === 'true' && {}.ariaChecked === 'false' && \
         !{field}.hidden",
        row("Lint"),
        row("Build"),
        row("Test")
    ))
    .await;
    page.run(&format!(
        "{field}.value = 'Docs'; {field}.dispatchEvent(new Event('input', {{ bubbles: true }}))"
    ))
    .await;
    page.run(&format!("{SEND}.click()")).await;
    let response = answered(&mut page, &home).await;
    assert_eq!(
        response["updatedInput"],
        json!({ "questions": questions, "answers": { "What runs?": "Lint, Build, Docs" } })
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn the_letter_keys_choose_an_option_and_the_arrow_keys_page() {
    //! Verifies: API-chat-holds-one-restartable-claude G-34
    let Some((mut page, home, _served)) = asked("ask-keys", two_questions()).await else {
        return;
    };
    let asks = format!("{SHOWN}.querySelector('.ask').textContent");
    page.run(&format!("{QUESTION}.focus()")).await;
    press(&mut page, "ArrowRight").await;
    page.until(&format!("{asks} === 'Which port?'")).await;
    press(&mut page, "ArrowLeft").await;
    page.until(&format!("{asks} === 'Which database?'")).await;
    press(&mut page, "b").await;
    page.until(&format!("{asks} === 'Which port?'")).await;
    // The letter of "Something else" opens its field, where a letter is text.
    press(&mut page, "c").await;
    let field = format!("{SHOWN}.querySelector('.other + h5-field-text')");
    page.until(&format!("document.activeElement === {field}"))
        .await;
    press(&mut page, "a").await;
    page.until(&format!(
        "{field}.value === 'a' && {}.ariaChecked === 'false' && !{SEND}.disabled",
        row("5432")
    ))
    .await;
    page.run(&format!("{SEND}.click()")).await;
    let response = answered(&mut page, &home).await;
    assert_eq!(
        response["updatedInput"]["answers"],
        json!({ "Which database?": "SQLite", "Which port?": "a" })
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn the_focus_moves_into_the_next_question_and_its_rows_are_one_tab_stop() {
    //! Verifies: API-chat-holds-one-restartable-claude G-34
    let Some((mut page, home, _served)) = asked("ask-focus", two_questions()).await else {
        return;
    };
    let asks = format!("{SHOWN}.querySelector('.ask').textContent");
    let stops = format!("{SHOWN}.querySelectorAll('[role=\"radio\"][tabindex=\"0\"]').length");
    // A group of radio rows is one stop of Tab, as a group of radio buttons is.
    page.until(&format!("{stops} === 1")).await;
    page.run(&format!("{QUESTION}.focus()")).await;
    press(&mut page, "b").await;
    // The choice moves on, and the focus with it, into the next question's first row.
    page.until(&format!(
        "{asks} === 'Which port?' && document.activeElement === {} && {stops} === 1",
        row("5432")
    ))
    .await;
    // The arrow keys move the focus between the rows, and choose none.
    press(&mut page, "ArrowDown").await;
    page.until(&format!(
        "document.activeElement === {} && {}.ariaChecked === 'false' && \
         {SHOWN}.querySelector('[tabindex=\"0\"]') === {}",
        row("8080"),
        row("8080"),
        row("8080")
    ))
    .await;
    press(&mut page, "ArrowUp").await;
    page.until(&format!("document.activeElement === {}", row("5432")))
        .await;
    press(&mut page, "a").await;
    page.run(&format!("{SEND}.click()")).await;
    let response = answered(&mut page, &home).await;
    assert_eq!(
        response["updatedInput"]["answers"],
        json!({ "Which database?": "SQLite", "Which port?": "5432" })
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn the_pager_keeps_the_focus_where_it_is() {
    //! Verifies: API-chat-holds-one-restartable-claude G-34
    let mut three = two_questions();
    three.as_array_mut().unwrap().push(json!(
        { "question": "Which user?", "header": "User", "multiSelect": false, "options": [
            { "label": "root", "description": "" },
        ] }
    ));
    let Some((mut page, _home, _served)) = asked("ask-pager-focus", three).await else {
        return;
    };
    let count = format!("{QUESTION}.querySelector('.pager .count').textContent");
    let next = format!("{QUESTION}.querySelector('.pager [aria-label=\"Next question\"]')");
    page.run(&format!("{next}.focus()")).await;
    // Enter on › pages, and a second Enter pages again rather than choosing a row.
    press(&mut page, "Enter").await;
    page.until(&format!(
        "{count} === '2 of 3' && document.activeElement === {next}"
    ))
    .await;
    press(&mut page, "Enter").await;
    page.until(&format!(
        "{count} === '3 of 3' && {SHOWN}.querySelector('[aria-checked=\"true\"]') === null"
    ))
    .await;
    // › is disabled on the last page; the focus stays in the card, so the keys still act there.
    page.until(&format!(
        "{QUESTION}.contains(document.activeElement) && !document.activeElement.disabled"
    ))
    .await;
    press(&mut page, "ArrowLeft").await;
    page.until(&format!("{count} === '2 of 3'")).await;
}

#[tokio::test(flavor = "multi_thread")]
async fn enter_in_the_field_goes_on_to_the_open_question_and_sends_the_last() {
    //! Verifies: API-chat-holds-one-restartable-claude G-34
    let Some((mut page, home, _served)) = asked("ask-enter", two_questions()).await else {
        return;
    };
    let asks = format!("{SHOWN}.querySelector('.ask').textContent");
    let field = format!("{SHOWN}.querySelector('.other + h5-field-text')");
    page.run(&format!("{QUESTION}.focus()")).await;
    press(&mut page, "c").await;
    page.until(&format!("document.activeElement === {field}"))
        .await;
    press(&mut page, "m").await;
    press(&mut page, "Enter").await;
    // Enter in the field goes on to the question without an answer.
    page.until(&format!(
        "{asks} === 'Which port?' && document.activeElement === {}",
        row("5432")
    ))
    .await;
    press(&mut page, "c").await;
    page.until(&format!("document.activeElement === {field}"))
        .await;
    press(&mut page, "x").await;
    assert!(!home.join("answered").exists());
    // Where every question has an answer, it sends them.
    press(&mut page, "Enter").await;
    let response = answered(&mut page, &home).await;
    assert_eq!(
        response["updatedInput"]["answers"],
        json!({ "Which database?": "m", "Which port?": "x" })
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn something_else_keeps_its_text_when_it_is_chosen_off_and_on_again() {
    //! Verifies: API-chat-holds-one-restartable-claude G-34
    let questions = json!([{ "question": "What runs?", "header": "Checks", "multiSelect": true, "options": [
        { "label": "Lint", "description": "" },
    ] }]);
    let Some((mut page, home, _served)) = asked("ask-else-kept", questions.clone()).await else {
        return;
    };
    let field = format!("{SHOWN}.querySelector('.other + h5-field-text')");
    let other = row("Something else");
    page.run(&format!("{other}.click()")).await;
    page.run(&format!(
        "{field}.value = 'Docs'; {field}.dispatchEvent(new Event('input', {{ bubbles: true }}))"
    ))
    .await;
    page.until(&format!("!{SEND}.disabled")).await;
    // A stray click chooses it off: its text no longer counts, and comes back with it.
    page.run(&format!("{other}.click()")).await;
    page.until(&format!("{field}.hidden && {SEND}.disabled"))
        .await;
    page.run(&format!("{other}.click()")).await;
    page.until(&format!(
        "!{field}.hidden && {field}.value === 'Docs' && !{SEND}.disabled"
    ))
    .await;
    page.run(&format!("{SEND}.click()")).await;
    let response = answered(&mut page, &home).await;
    assert_eq!(
        response["updatedInput"],
        json!({ "questions": questions, "answers": { "What runs?": "Docs" } })
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn an_ended_conversation_goes_on_and_a_running_one_goes_on_in_a_copy() {
    //! Verifies: API-conversations-listed-by-transcript G-35
    let (home, transcripts, claude) = conversations("page-resume");
    speaking(&home, &claude);
    for id in [FIRST, SECOND] {
        let said = line(1, "user", &format!("Said in {id}"));
        std::fs::write(transcripts.join(format!("{id}.jsonl")), said + "\n").unwrap();
    }
    // Another Claude Code runs the second one.
    std::fs::write(
        home.join("agents.json"),
        format!(r#"[{{ "sessionId": "{SECOND}", "pid": 1 }}]"#),
    )
    .unwrap();
    let served = Served::start_at(Fake::with(TWO), &claude, true, None, &home).await;
    let Some(mut page) = Page::open(&served, "resume").await else {
        return;
    };
    page.until(r##"document.querySelector('#workspaces [data-name="alpha"]') !== null"##)
        .await;
    page.run(OPEN_CHAT).await;
    let started = || std::fs::read_to_string(home.join("started")).unwrap_or_default();
    let open = async |page: &mut Page, id: &str| {
        page.run(OPEN_MENU).await;
        let entry = format!(r#"document.querySelector('#conversations-menu [title="{id}"]')"#);
        page.until(&format!("{entry} !== null")).await;
        page.run(&format!("{entry}.click()")).await;
        page.until(&format!(
            "document.getElementById('history').textContent.includes('Said in {id}')"
        ))
        .await;
    };

    // A dialog would stop the page; what it says shows in the failure.
    page.run("window.alert = (text) => document.body.append(`alert: ${text}`); window.confirm = () => true")
        .await;
    open(&mut page, SECOND).await;
    let copy = "[...document.querySelectorAll('#chat-state h5-button')]\
                .find((b) => b.textContent === 'Go on in a copy')";
    page.until(&format!("{copy} !== undefined")).await;
    // Until the user asks for the copy, the chat takes no prompt for it.
    assert_eq!(
        page.ask("document.getElementById('send').disabled").await,
        Ok(json!(true))
    );
    page.run(&format!("{copy}.click()")).await;
    prompt(&mut page, "And now?").await;
    page.until(&format!("{QUESTION} !== null")).await;
    let first = started();
    assert!(
        first.contains(&format!("--resume {SECOND} --fork-session")),
        "{first}"
    );

    open(&mut page, FIRST).await;
    prompt(&mut page, "And now?").await;
    page.until(&format!("{QUESTION} !== null")).await;
    let all = started();
    let second = all.lines().nth(1).unwrap_or_default();
    assert!(
        second.contains(&format!("--resume {FIRST}")) && !second.contains("--fork-session"),
        "{all}"
    );
}

/// A conversation that no transcript in the Workspace names, as one of an earlier container.
const GONE: &str = "66666666-6666-4666-8666-666666666666";
const ANEW: &str = "The earlier conversation was not found; a new one began.";
const CHOSEN: &str = r#"{ "model": "sonnet", "effort": "high", "mode": "plan" }"#;

/// Opens the page of `served` on the chat of `alpha`, which the page kept with the conversation
/// `GONE` and the options `CHOSEN`.
async fn kept_with_gone(served: &Served, case: &str) -> Option<Page> {
    let mut page = Page::open(served, case).await?;
    page.until(r##"document.querySelector('#workspaces [data-name="alpha"]') !== null"##)
        .await;
    page.run(&format!(
        r#"localStorage.setItem("brood.chat.alpha", JSON.stringify({{
            form: 2, conversation: "{GONE}", messages: [], options: {CHOSEN} }}))"#
    ))
    .await;
    page.reload().await;
    page.until(r##"document.querySelector('#workspaces [data-name="alpha"]') !== null"##)
        .await;
    page.run(OPEN_CHAT).await;
    // A dialog would stop the page; what it says shows in the failure.
    page.run("window.alert = (text) => document.body.append(`alert: ${text}`); window.confirm = () => true")
        .await;
    Some(page)
}

const STATE: &str = "document.getElementById('chat-state').textContent";

#[tokio::test(flavor = "multi_thread")]
async fn a_chat_whose_conversation_is_gone_begins_a_new_one_with_its_options() {
    //! Verifies: API-chat-holds-one-restartable-claude API-conversations-listed-by-transcript
    //! Verifies: G-34 G-35
    let (home, _, claude) = conversations("page-gone");
    speaking(&home, &claude);
    let served = Served::start_at(Fake::with(TWO), &claude, true, None, &home).await;
    let Some(mut page) = kept_with_gone(&served, "gone").await else {
        return;
    };
    prompt(&mut page, "And now?").await;
    page.until(
        "document.getElementById('history').textContent.includes('I look at the folder first.')",
    )
    .await;
    let started = std::fs::read_to_string(home.join("started")).unwrap_or_default();
    assert!(!started.contains("--resume"), "{started}");
    assert!(
        started.contains("--model sonnet --effort high --permission-mode plan"),
        "{started}"
    );
    page.until(&format!("{STATE}.includes('{ANEW}')")).await;
    let kept = page
        .ask("JSON.parse(localStorage.getItem('brood.chat.alpha')).options")
        .await;
    assert_eq!(kept, Ok(serde_json::from_str::<Value>(CHOSEN).unwrap()));
}

#[tokio::test(flavor = "multi_thread")]
async fn remote_control_of_a_chat_whose_conversation_is_gone_begins_a_new_one() {
    //! Verifies: API-chat-holds-one-restartable-claude G-34
    let (home, _, claude) = conversations("page-gone-remote");
    speaking(&home, &claude);
    let served = Served::start_at(Fake::with(TWO), &claude, true, None, &home).await;
    let Some(mut page) = kept_with_gone(&served, "gone-remote").await else {
        return;
    };
    page.until("!document.getElementById('remote').disabled")
        .await;
    // facet's toggle shows the state Claude Code reports: off before, on once it is on.
    assert_eq!(
        page.ask("document.getElementById('remote').pressed").await,
        Ok(json!(false))
    );
    // The click itself turns nothing on: the toggle waits for Claude Code.
    assert_eq!(
        page.ask("(() => { const r = document.getElementById('remote'); r.click(); return r.pressed; })()")
            .await,
        Ok(json!(false))
    );
    page.until(&format!(
        "{STATE}.includes('Remote Control is on') && {STATE}.includes('{ANEW}') \
         && document.getElementById('remote').pressed"
    ))
    .await;
    let started = std::fs::read_to_string(home.join("started")).unwrap_or_default();
    assert!(!started.contains("--resume"), "{started}");
}

#[tokio::test(flavor = "multi_thread")]
async fn an_ended_conversation_warns_of_a_claude_code_of_its_own_also_without_a_login() {
    //! Verifies: API-chat-holds-one-restartable-claude
    let (home, transcripts, claude) = conversations("page-foreign");
    speaking(&home, &claude);
    std::fs::write(
        transcripts.join(format!("{FIRST}.jsonl")),
        line(1, "user", &format!("Said in {FIRST}")) + "\n",
    )
    .unwrap();
    // A Workspace without the host's logins: a Claude Code in its own terminal may still write.
    let fake = Fake::with(TWO);
    fake.containers.lock().unwrap()[0]
        .labels
        .insert("brood.logins".into(), "none".into());
    let served = Served::start_at(fake, &claude, true, None, &home).await;
    let Some(mut page) = Page::open(&served, "foreign").await else {
        return;
    };
    page.until(r##"document.querySelector('#workspaces [data-name="alpha"]') !== null"##)
        .await;
    page.run(OPEN_CHAT).await;
    page.run(OPEN_MENU).await;
    let entry = format!(r#"document.querySelector('#conversations-menu [title="{FIRST}"]')"#);
    page.until(&format!("{entry} !== null")).await;
    page.run(&format!("{entry}.click()")).await;
    let copy = "[...document.querySelectorAll('#chat-state h5-button')]\
                .find((b) => b.textContent === 'Go on in a copy')";
    page.until(&format!("{copy} !== undefined")).await;
    let said = page
        .ask("document.getElementById('chat-state').textContent")
        .await
        .unwrap();
    let said = said.as_str().unwrap();
    assert!(said.contains("terminal"), "{said}");
    assert!(!said.contains("host"), "{said}");
    // It warns and does not block: the conversation is ended.
    assert_eq!(
        page.ask("document.getElementById('send').disabled").await,
        Ok(json!(false))
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn a_chat_that_could_not_read_its_list_begins_anew_once_claude_code_finds_no_conversation() {
    //! Verifies: API-chat-holds-one-restartable-claude API-conversations-listed-by-transcript
    //! Verifies: G-34 G-35
    use std::os::unix::fs::PermissionsExt;
    let (home, transcripts, claude) = conversations("page-gone-unknown");
    speaking(&home, &claude);
    // A folder of transcripts that cannot be read fails the list; its mode comes back however the
    // test ends, so that the next run can remove it.
    struct Unreadable(std::path::PathBuf);
    impl Drop for Unreadable {
        fn drop(&mut self) {
            let _ = std::fs::set_permissions(&self.0, std::fs::Permissions::from_mode(0o755));
        }
    }
    std::fs::set_permissions(&transcripts, std::fs::Permissions::from_mode(0o000)).unwrap();
    let _unreadable = Unreadable(transcripts);
    let served = Served::start_at(Fake::with(TWO), &claude, true, None, &home).await;
    let Some(mut page) = kept_with_gone(&served, "gone-unknown").await else {
        return;
    };
    let copy = "[...document.querySelectorAll('#chat-state h5-button')]\
                .find((b) => b.textContent === 'Go on in a copy')";
    page.until(&format!("{copy} !== undefined")).await;
    page.run(&format!("{copy}.click()")).await;
    prompt(&mut page, "And now?").await;
    page.until(
        "document.getElementById('history').textContent.includes('I look at the folder first.')",
    )
    .await;
    let all = std::fs::read_to_string(home.join("started")).unwrap_or_default();
    let tried: Vec<_> = all.lines().collect();
    assert_eq!(tried.len(), 2, "{all}");
    assert!(tried[0].contains(&format!("--resume {GONE}")), "{all}");
    assert!(!tried[1].contains("--resume"), "{all}");
    page.until(&format!("{STATE}.includes('{ANEW}')")).await;
    assert_eq!(
        page.ask("JSON.parse(localStorage.getItem('brood.chat.alpha')).conversation")
            .await,
        Ok(json!("44444444-4444-4444-8444-444444444444"))
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn about_in_the_menu_says_what_brood_is_and_names_the_version_of_brood_serve() {
    //! Verifies: API-ui-through-local-http-api
    let (home, _, claude) = conversations("page-about");
    let served = Served::start_at(Fake::with(TWO), &claude, true, None, &home).await;
    let Some(mut page) = Page::open(&served, "about").await else {
        return;
    };
    page.until(
        "document.getElementById('open-about') !== null && document.readyState === 'complete'",
    )
    .await;
    page.run("document.getElementById('app-menu-button').click()")
        .await;
    page.until("document.getElementById('app-menu').open").await;
    // The menu is facet's: the choice is its item, which stands for the <option> About.
    page.run(&choose("app-menu", "open-about")).await;
    let version = format!("brood serve {}", env!("CARGO_PKG_VERSION"));
    page.until(&format!(
        "document.getElementById('about').open \
         && document.getElementById('about-version').textContent === {version:?}"
    ))
    .await;
    let text = page
        .ask("document.getElementById('about').textContent")
        .await
        .unwrap();
    let text = text.as_str().unwrap();
    assert!(text.contains("Dev Containers side by side"), "{text}");
    // Each dialog of the page is facet's, and so is each action of this one
    // (ARC-web-ui-controls-from-facet §1).
    assert_eq!(
        page.ask(
            "['about', 'folder-chooser', 'rebuild', 'remove', 'picture', 'settings'] \
                  .map((id) => document.getElementById(id).localName) \
                  .concat(document.querySelector('#about [slot=actions]').localName)"
        )
        .await,
        Ok(json!([
            "h5-dialog",
            "h5-dialog",
            "h5-dialog",
            "h5-dialog",
            "h5-dialog",
            "h5-dialog",
            "h5-button"
        ]))
    );
    assert!(
        !page
            .ask("document.getElementById('app-menu').open")
            .await
            .unwrap()
            .as_bool()
            .unwrap(),
        "the menu stays open behind the dialog"
    );
    page.run("document.getElementById('about-close').click()")
        .await;
    page.until("!document.getElementById('about').open").await;
}

#[tokio::test(flavor = "multi_thread")]
async fn the_telemetry_of_the_workspaces_is_set_apart_from_that_of_claude_code() {
    //! Verifies: OPS-one-collector-shown-per-signal G-40 G-41
    let (home, _, claude) = conversations("page-telemetry");
    let served = Served::start_at(Fake::with(TWO), &claude, true, None, &home).await;
    let Some(mut page) = Page::open(&served, "telemetry").await else {
        return;
    };
    page.until(
        "document.getElementById('open-settings') !== null && document.readyState === 'complete'",
    )
    .await;
    page.run("document.getElementById('open-settings').click()")
        .await;
    let keys = |section: &str| {
        format!(
            "JSON.stringify([...document.querySelectorAll('#settings-{section} [data-host-setting]')]\
             .map((c) => c.dataset.hostSetting))"
        )
    };
    let telemetry = page.ask(&keys("telemetry")).await.unwrap();
    let own = page.ask(&keys("claude")).await.unwrap();
    assert_eq!(telemetry.as_str().unwrap().matches("telemetry.").count(), 6);
    assert!(!telemetry.as_str().unwrap().contains("claude."));
    assert_eq!(
        own.as_str().unwrap().matches("\"claude.telemetry").count(),
        4
    );

    // While it is off, the section of Claude Code says that nothing there has an effect.
    let note = "document.querySelector('#settings-claude [data-telemetry-note]')";
    page.until(&format!("{note}.textContent.includes('Telemetry is off')"))
        .await;
    let file = home.join(".config/brood/settings.json");
    for (key, value) in [
        ("telemetry.otlp", "http://localhost:4318"),
        ("claude.telemetryLogInterval", "2000"),
    ] {
        page.run(&format!(
            r#"(() => {{
                const control = document.querySelector('[data-host-setting="{key}"]');
                control.value = "{value}";
                control.dispatchEvent(new Event("change"));
            }})()"#
        ))
        .await;
    }
    page.until(&format!("{note}.hidden")).await;
    let kept = || std::fs::read_to_string(&file).is_ok_and(|t| t.contains("2000"));
    wait::until("the last change was not kept", async || kept()).await;
    let kept: Value = serde_json::from_str(&std::fs::read_to_string(&file).unwrap()).unwrap();
    assert_eq!(kept["claude.telemetryLogInterval"], json!(2000));
}

#[tokio::test(flavor = "multi_thread")]
async fn the_telemetry_section_tells_whether_each_signal_arrives() {
    //! Verifies: OPS-one-collector-shown-per-signal G-41
    let (home, _, claude) = conversations("page-export");
    let served = Served::start_at(Fake::with(TWO), &claude, true, None, &home).await;
    let Some(mut page) = Page::open(&served, "export").await else {
        return;
    };
    page.until(
        "document.getElementById('open-settings') !== null && document.readyState === 'complete'",
    )
    .await;
    page.run("document.getElementById('open-settings').click()")
        .await;
    page.run("document.querySelector('[data-settings-section=telemetry]').shadowRoot.querySelector('[part=main]').click()")
        .await;
    let rows = |of: &str| {
        format!(
            "[...document.querySelectorAll('#export-status [data-signal]')].map((r) => r.{of}).join('|')"
        )
    };
    let states = rows("dataset.state");
    page.until(&format!("{states} === 'off|off|off'")).await;
    let name = |url: &str| {
        format!(
            r#"(() => {{
                const control = document.querySelector('[data-host-setting="telemetry.otlp"]');
                control.value = "{url}";
                control.dispatchEvent(new Event("change"));
            }})()"#
        )
    };
    // The metrics go out once a minute, the others within seconds.
    let (url, _) = super::collector().await;
    page.run(&name(&url)).await;
    page.until(&format!("{states} === 'waiting|arrives|arrives'"))
        .await;
    // Each signal's state stands on the line of its switch
    // (OPS-one-collector-shown-per-signal §10).
    let said = rows("textContent.replace(/\\s+/g, ' ').trim()");
    page.until(&format!(
        "{said}.startsWith('Send metrics Nothing sent yet to {url}/v1/metrics|Send logs Arrives at {url}/v1/logs')"
    ))
    .await;
    let switches = "[...document.querySelectorAll('#export-status [data-signal]')]\
                    .every((r) => r.querySelector('h5-switch') && r.querySelector('[data-said]'))";
    assert_eq!(page.ask(switches).await, Ok(json!(true)));
    page.run(&name(&format!("http://127.0.0.1:{}", super::free_port())))
        .await;
    page.until(&format!("{states} === 'waiting|fails|fails'"))
        .await;
    page.until("/^Fails at .*last at .*: .+/.test(document.querySelectorAll('#export-status [data-said]')[1].textContent)")
        .await;
    // A signal switched off is off for `brood serve` too.
    page.run("document.querySelector('[data-host-setting=\"telemetry.logs\"]').click()")
        .await;
    page.until(&format!("{states} === 'waiting|off|fails'"))
        .await;

    // A collector that `--otlp` names takes no change, and the section says so.
    let fixed = "document.getElementById('export-fixed').hidden";
    assert_eq!(page.ask(fixed).await, Ok(json!(true)));
    let served = Served::start_at(Fake::with(TWO), &claude, true, Some(&url), &home).await;
    let Some(mut page) = Page::open(&served, "export-fixed").await else {
        return;
    };
    page.until(
        "document.getElementById('open-settings') !== null && document.readyState === 'complete'",
    )
    .await;
    page.run("document.getElementById('open-settings').click()")
        .await;
    page.run("document.querySelector('[data-settings-section=telemetry]').shadowRoot.querySelector('[part=main]').click()")
        .await;
    page.until(&format!(
        "!{fixed} && document.getElementById('export-follows').hidden"
    ))
    .await;
}

#[tokio::test(flavor = "multi_thread")]
async fn a_choice_is_a_menu_or_segments_of_the_page_and_sets_what_its_select_holds() {
    //! Verifies: API-settings-file-with-program-keys SEC-logins-host-or-none-chosen
    let (home, _, claude) = conversations("page-picks");
    let served = Served::start_at(Fake::with(TWO), &claude, true, None, &home).await;
    let Some(mut page) = Page::open(&served, "picks").await else {
        return;
    };
    page.until("document.readyState === 'complete'").await;
    // No control of the browser's own is left, and each setting that is on or off is a switch.
    let own = "[...document.querySelectorAll('select')].filter((s) => !s.hidden).length";
    assert_eq!(page.ask(own).await, Ok(json!(0)));
    let boxes =
        "document.querySelectorAll('#settings h5-checkbox, #settings input[type=checkbox]').length";
    assert_eq!(page.ask(boxes).await, Ok(json!(0)));

    // Claude Code's own setting stands in its section, and no section of the chat is left.
    let placed =
        "document.querySelector('#settings-claude [data-setting=promptSuggestions]') !== null";
    assert_eq!(page.ask(placed).await, Ok(json!(true)));
    // Why a setting of the host takes no change describes its control, unless the control is a
    // switch in the label that holds the note.
    let described = "[...document.querySelectorAll('#settings [data-host-setting]')] \
                     .filter((c) => c.localName !== 'h5-switch').every((c) => \
                     document.getElementById(c.getAttribute('aria-describedby'))?.localName === 'small')";
    assert_eq!(page.ask(described).await, Ok(json!(true)));
    // The theme's segments are icons alone, each named by its option's label, which facet shows
    // as the segment's tooltip (facet's ADR 031).
    let themes = "[...document.querySelector('[data-setting=theme]').shadowRoot \
                  .querySelectorAll('[part~=segment]')] \
                  .map((s) => `${s.ariaLabel}/${s.dataset.tooltip}`).join()";
    assert_eq!(
        page.ask(themes).await,
        Ok(json!("As the system/As the system,Light/Light,Dark/Dark"))
    );
    let chat = "document.querySelector('[data-settings-section=chat]') === null";
    assert_eq!(page.ask(chat).await, Ok(json!(true)));
    // The form of a trusted source ends with its button, after both logins.
    let last = "(() => { const trust = document.querySelector('#add-trusted [type=submit]'); \
                return ['trusted-claude', 'trusted-gh'].every((id) => \
                document.getElementById(id).compareDocumentPosition(trust) \
                & Node.DOCUMENT_POSITION_FOLLOWING); })()";
    assert_eq!(page.ask(last).await, Ok(json!(true)));

    let file = home.join(".config/brood/settings.json");
    // A value of `null` waits for the key to be gone.
    let kept = async |key: &str, value: Value| {
        let mut text = String::new();
        let held = wait::within(WAIT, async || {
            text = std::fs::read_to_string(&file).unwrap_or_default();
            let kept = serde_json::from_str::<Value>(&text).ok()?;
            (kept[key] == value).then_some(())
        })
        .await;
        assert!(held.is_some(), "{key} was not kept as {value}: {text}");
    };

    page.run("document.getElementById('open-settings').click()")
        .await;
    // A few options stand side by side, as facet's segmented button: the arrow keys choose the
    // next one, as in a group of radio buttons.
    page.run("document.querySelector('[data-settings-section=telemetry]').shadowRoot.querySelector('[part=main]').click()")
        .await;
    // A setting of the host takes a change only once the API answered it.
    let protocol = "[data-host-setting=\"telemetry.protocol\"]";
    page.until(&format!("!document.querySelector('{protocol}').disabled"))
        .await;
    page.run(&format!("document.querySelector('{protocol}').focus()"))
        .await;
    press(&mut page, "ArrowRight").await;
    press(&mut page, "ArrowRight").await;
    kept("telemetry.protocol", json!("grpc")).await;

    // Each login is a switch of its own, and no section offers a profile.
    page.run("document.querySelector('[data-settings-section=claude]').shadowRoot.querySelector('[part=main]').click()")
        .await;
    let offered = "document.querySelector('#settings [data-add-profile], #settings [data-login-source]') === null \
                   && ['claude', 'github'].every((s) => \
                   !document.getElementById(`settings-${s}`).textContent.includes('Profile'))";
    assert_eq!(page.ask(offered).await, Ok(json!(true)));
    // Switched off, the one login goes and the other stays.
    page.until("!document.querySelector('[data-login-switch=claude]').disabled")
        .await;
    // Each switch is set as the user leaves it: a reading of the settings still on its way, from
    // the change before, may show the switch as it was until it arrives.
    let switch = |program: &str, on: bool| {
        format!(
            "(() => {{ const s = document.querySelector('[data-login-switch={program}]'); \
             s.checked = {on}; s.dispatchEvent(new Event('change')); }})()"
        )
    };
    page.run(&switch("claude", false)).await;
    kept("logins.claude", json!("off")).await;
    // The section of GitHub offers `logins.gh` as a choice of three, and leaves `logins.claude`.
    page.run("document.querySelector('[data-settings-section=github]').shadowRoot.querySelector('[part=main]').click()")
        .await;
    let gh = "[data-host-setting=\"logins.gh\"]";
    assert_eq!(
        page.ask(&format!(
            "[...document.querySelectorAll('{gh} option')].map((o) => o.value).join() + ':' \
             + document.querySelector('{gh}').value"
        ))
        .await,
        Ok(json!("auto,on,off:auto"))
    );
    page.run(&format!("document.querySelector('{gh}').focus()"))
        .await;
    press(&mut page, "ArrowRight").await;
    press(&mut page, "ArrowRight").await;
    kept("logins.gh", json!("off")).await;
    kept("logins.claude", json!("off")).await;
    page.run("document.querySelector('[data-settings-section=claude]').shadowRoot.querySelector('[part=main]').click()")
        .await;
    page.run(&switch("claude", true)).await;
    kept("logins.claude", Value::Null).await;
    kept("logins.gh", json!("off")).await;
    // The section's reset takes `logins.claude` back, and leaves GitHub's.
    page.run(&switch("claude", false)).await;
    kept("logins.claude", json!("off")).await;
    page.run("document.getElementById('reset-settings').click()")
        .await;
    kept("logins.claude", Value::Null).await;
    kept("logins.gh", json!("off")).await;

    // The start tells them.
    page.run("document.getElementById('close-settings').click()")
        .await;
    page.run("document.getElementById('new').click()").await;
    page.until(
        "document.getElementById('logins-note').textContent === \
         'Claude Code gets the login of this host, and GitHub gets no login.'",
    )
    .await;
    // The start's choice of git is facet's select, at the value of the settings.
    let select = "document.getElementById('start-git')";
    assert_eq!(
        page.ask(&format!("[{select}.localName, {select}.value]"))
            .await,
        Ok(json!(["h5-select", "host"]))
    );

    // A trusted source gives each program its own login, once the user confirms it.
    page.run("document.getElementById('open-settings').click()")
        .await;
    page.run("document.querySelector('[data-settings-section=sources]').shadowRoot.querySelector('[part=main]').click()")
        .await;
    // A new entry presets gh's login by its host: given for github.com alone.
    let preset = |source: &str| {
        format!(
            "(() => {{ const f = document.getElementById('trusted-source'); f.value = {source:?}; \
             f.dispatchEvent(new Event('input')); \
             return document.getElementById('trusted-gh').value; }})()"
        )
    };
    assert_eq!(
        page.ask(&preset("GitHub.com/me/*")).await,
        Ok(json!("host"))
    );
    assert_eq!(
        page.ask(&preset("gitlab.com/me/*")).await,
        Ok(json!("none"))
    );
    assert_eq!(
        page.ask(&preset("github.com.evil.example/me")).await,
        Ok(json!("none"))
    );
    // The user has been in the field: once trusted, the form starts anew and shows no problem.
    page.run("document.getElementById('trusted-source').focus(); document.activeElement.blur()")
        .await;
    page.run(
        "window.confirm = (text) => { window.confirmed = text; return true; }; \
         document.getElementById('trusted-source').value = 'example.com/me/*'; \
         document.getElementById('trusted-claude').value = 'none'; \
         document.getElementById('trusted-gh').value = 'host'; \
         document.getElementById('add-trusted').requestSubmit()",
    )
    .await;
    page.until("document.querySelectorAll('#trusted-sources li').length === 1")
        .await;
    page.until("confirmed.includes(\"the host's own login of GitHub\")")
        .await;
    page.until(
        "(() => { const f = document.getElementById('trusted-source'); \
         return f.value === '' && f.shadowRoot.querySelector('[part=support]').textContent \
         === f.getAttribute('supporting') && document.getElementById('trusted-claude').value === 'host' \
         && document.getElementById('trusted-gh').value === 'none'; })()",
    )
    .await;
    let text = std::fs::read_to_string(&file).unwrap();
    let kept: Value = serde_json::from_str(&text).unwrap();
    assert_eq!(kept["logins.trusted"]["example.com/me/*"], "host:gh");
}

#[tokio::test(flavor = "multi_thread")]
async fn the_scheme_and_colours_kept_hold_before_the_settings_module_runs() {
    let (home, _, claude) = conversations("page-colours-first");
    let served = Served::start_at(Fake::with(TWO), &claude, true, None, &home).await;
    let Some(mut page) = Page::open(&served, "colours-first").await else {
        return;
    };
    page.until("document.readyState === 'complete'").await;
    page.run(
        "localStorage.setItem('brood.settings', JSON.stringify({ theme: 'dark', colors: 'cobalt' }))",
    )
    .await;
    // Without the module of the settings, what the page shows comes from its head alone.
    page.call("Network.enable", json!({})).await;
    page.call(
        "Network.setBlockedURLs",
        json!({ "urls": ["*/settings.js"] }),
    )
    .await;
    page.reload().await;
    // The module did not run: app.js imports it, so none of facet's components is defined.
    assert_eq!(
        page.ask("customElements.get('h5-switch') === undefined")
            .await,
        Ok(json!(true))
    );
    assert_eq!(
        page.ask(
            "[document.documentElement.dataset.theme, document.documentElement.dataset.h5Theme]"
        )
        .await,
        Ok(json!(["dark", "cobalt"]))
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn the_colours_are_a_preset_of_facet_kept_in_the_browser() {
    //! Verifies: ARC-web-ui-controls-from-facet
    let (home, _, claude) = conversations("page-colours");
    let served = Served::start_at(Fake::with(TWO), &claude, true, None, &home).await;
    let Some(mut page) = Page::open(&served, "colours").await else {
        return;
    };
    page.until(
        "document.getElementById('open-settings') !== null && document.readyState === 'complete'",
    )
    .await;
    let root = "document.documentElement";
    let select = "document.querySelector('[data-setting=colors]')";
    // Without a choice, facet's baseline holds: no preset is set on the page.
    assert_eq!(
        page.ask(&format!("{root}.dataset.h5Theme ?? null")).await,
        Ok(json!(null))
    );
    assert_eq!(
        page.ask(&format!("{select}.value")).await,
        Ok(json!("baseline"))
    );
    // Each choice but the baseline is a preset that facet's themes.css sets on the root.
    let presets = format!(
        "[...{select}.querySelectorAll('option')].map((o) => o.value) \
         .filter((v) => v !== 'baseline').every((v) => [...document.styleSheets] \
         .some((sheet) => [...sheet.cssRules].some((rule) => \
           rule.selectorText === `:root[data-h5-theme=\"${{v}}\"]`)))"
    );
    assert_eq!(page.ask(&presets).await, Ok(json!(true)));
    let background = "getComputedStyle(document.body).backgroundColor";
    // The baseline's background under Light, the scheme the steps below end in, whatever the
    // system's.
    let theme = "document.querySelector('[data-setting=theme]')";
    page.run(&format!(
        "{theme}.value = 'light'; {theme}.dispatchEvent(new Event('change'))"
    ))
    .await;
    let baseline = page.ask(background).await.unwrap();

    // A preset chosen colours the page and is kept in the browser.
    page.run(&format!(
        "{select}.value = 'cobalt'; {select}.dispatchEvent(new Event('change'))"
    ))
    .await;
    assert_eq!(
        page.ask(&format!("{root}.dataset.h5Theme")).await,
        Ok(json!("cobalt"))
    );
    assert_eq!(
        page.ask("JSON.parse(localStorage.getItem('brood.settings')).colors")
            .await,
        Ok(json!("cobalt"))
    );
    assert_ne!(page.ask(background).await.unwrap(), baseline);

    // It holds after a reload, and the scheme chosen holds under it, whatever the order of the
    // style sheets.
    page.reload().await;
    page.until(&format!("{root}.dataset.h5Theme === 'cobalt'"))
        .await;
    for scheme in ["dark", "light"] {
        page.run(&format!(
            "{theme}.value = '{scheme}'; {theme}.dispatchEvent(new Event('change'))"
        ))
        .await;
        assert_eq!(
            page.ask("getComputedStyle(document.documentElement).colorScheme")
                .await,
            Ok(json!(scheme))
        );
    }

    // The baseline chosen again takes the preset off.
    page.run(&format!(
        "{select}.value = 'baseline'; {select}.dispatchEvent(new Event('change'))"
    ))
    .await;
    assert_eq!(
        page.ask(&format!("{root}.dataset.h5Theme ?? null")).await,
        Ok(json!(null))
    );
    assert_eq!(page.ask(background).await.unwrap(), baseline);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_quick_second_click_in_the_settings_sends_what_it_shows() {
    //! Verifies: API-settings-file-with-program-keys
    let (home, _, claude) = conversations("page-second-click");
    let served = Served::start_at(Fake::with(TWO), &claude, true, None, &home).await;
    let Some(mut page) = Page::open(&served, "second-click").await else {
        return;
    };
    page.until(
        "document.getElementById('open-settings') !== null && document.readyState === 'complete'",
    )
    .await;
    // The page's first reading of the settings has answered once a switch can be changed.
    let switch = "document.querySelector('[data-host-setting=\"start.claude\"]')";
    page.until(&format!("!{switch}.disabled")).await;
    // Each reading of the settings waits, while `holding`, until the test lets it go; `answered`
    // counts those the dialog has had, once what it does with each has run. A change goes at once.
    page.run(
        "window.held = []; window.answered = 0; window.holding = false; const asked = window.fetch; \
         window.fetch = (url, options) => { \
           if (!String(url).endsWith('/api/v1/settings') || (options?.method ?? 'GET') !== 'GET') \
             return asked(url, options); \
           const going = holding ? new Promise((go) => held.push(go)) : Promise.resolve(); \
           return going.then(() => asked(url, options)).then((response) => { \
             const json = response.json.bind(response); \
             response.json = () => json().then((body) => { setTimeout(() => answered++); return body; }); \
             return response; \
           }); \
         }",
    )
    .await;
    // The reading of the opened dialog has answered before the test holds any.
    page.run("document.getElementById('open-settings').click()")
        .await;
    page.run("document.querySelector('[data-settings-section=claude]').shadowRoot.querySelector('[part=main]').click()")
        .await;
    page.until("answered === 1").await;
    page.run("answered = 0; holding = true").await;
    let was = page.ask(&format!("{switch}.checked")).await.unwrap();
    let was = was.as_bool().unwrap();

    // Two clicks before the reading after the first answers: the switch stays as the second left
    // it, and a third click turns it from there.
    page.run(&format!("{switch}.click()")).await;
    page.until("held.length === 1").await;
    page.run(&format!("{switch}.click()")).await;
    page.run("held[0]()").await;
    page.until("answered === 1").await;
    assert_eq!(page.ask(&format!("{switch}.checked")).await, Ok(json!(was)));
    page.run(&format!("{switch}.click()")).await;
    page.run("holding = false; held.forEach((go) => go())")
        .await;
    kept_when(&home, |kept| kept["start.claude"] == json!(!was)).await;
    // Each click's reading has answered.
    page.until(&format!("answered === 3 && {switch}.checked === {}", !was))
        .await;

    // The same for a choice of segments: the second value picked holds.
    page.run("document.querySelector('[data-settings-section=github]').shadowRoot.querySelector('[part=main]').click()")
        .await;
    let gh = "document.querySelector('[data-host-setting=\"logins.gh\"]')";
    let picked = format!("{gh}.value");
    page.until(&format!("{picked} === 'auto'")).await;
    page.run("held = []; answered = 0; holding = true").await;
    // From the first of auto, on, and off, the left arrow goes round to off, then to on.
    page.run(&format!("{gh}.focus()")).await;
    press(&mut page, "ArrowLeft").await;
    page.until("held.length === 1").await;
    press(&mut page, "ArrowLeft").await;
    page.run("held[0]()").await;
    page.until("answered === 1").await;
    assert_eq!(page.ask(&picked).await, Ok(json!("on")));
    page.run("holding = false; held.forEach((go) => go())")
        .await;
    kept_when(&home, |kept| kept["logins.gh"] == "on").await;
    page.until(&format!("answered === 2 && {picked} === 'on'"))
        .await;

    // A change refused: the control shows what the API holds, and why.
    page.run("document.querySelector('[data-settings-section=claude]').shadowRoot.querySelector('[part=main]').click()")
        .await;
    let field = "document.querySelector('[data-host-setting=\"claude.dataFolder\"]')";
    page.run(&format!(
        "{field}.value = 'not/absolute'; {field}.dispatchEvent(new Event('change'))"
    ))
    .await;
    page.until(&format!(
        "document.getElementById('settings-error').textContent !== '' && {field}.value === ''"
    ))
    .await;
    let file = home.join(".config/brood/settings.json");
    let text = std::fs::read_to_string(&file).unwrap();
    let kept: Value = serde_json::from_str(&text).unwrap();
    assert!(kept["claude.dataFolder"].is_null(), "{kept}");
}

#[tokio::test(flavor = "multi_thread")]
async fn a_reading_of_the_settings_leaves_a_field_the_user_is_typing_in() {
    //! Verifies: API-settings-file-with-program-keys
    let (home, _, claude) = conversations("page-typing");
    let served = Served::start_at(Fake::with(TWO), &claude, true, None, &home).await;
    let Some(mut page) = Page::open(&served, "typing").await else {
        return;
    };
    page.until(
        "document.getElementById('open-settings') !== null && document.readyState === 'complete'",
    )
    .await;
    let switch = "document.querySelector('[data-host-setting=\"start.claude\"]')";
    page.until(&format!("!{switch}.disabled")).await;
    // Each reading of the settings waits, while `holding`, until the test lets it go; `answered`
    // counts those the dialog has had, once what it does with each has run. A change goes at once,
    // and `sent` keeps the body of each. `asked` is the browser's own `fetch`.
    page.run(
        "window.held = []; window.answered = 0; window.holding = false; window.sent = []; \
         window.asked = window.fetch; \
         window.fetch = (url, options) => { \
           if (options?.method === 'PATCH') sent.push(String(options.body)); \
           if (!String(url).endsWith('/api/v1/settings') || (options?.method ?? 'GET') !== 'GET') \
             return asked(url, options); \
           const going = holding ? new Promise((go) => held.push(go)) : Promise.resolve(); \
           return going.then(() => asked(url, options)).then((response) => { \
             const json = response.json.bind(response); \
             response.json = () => json().then((body) => { setTimeout(() => answered++); return body; }); \
             return response; \
           }); \
         }",
    )
    .await;
    page.run("document.getElementById('open-settings').click()")
        .await;
    page.run("document.querySelector('[data-settings-section=claude]').shadowRoot.querySelector('[part=main]').click()")
        .await;
    page.until("answered === 1").await;
    page.run("answered = 0; holding = true").await;
    let field = "document.querySelector('[data-host-setting=\"claude.dataFolder\"]')";
    // The user types into the field while the reading after a change of another key is on its
    // way: what they typed stays once it answers.
    page.run(&format!("{switch}.click()")).await;
    page.until("held.length === 1").await;
    page.run(&format!(
        "{field}.focus(); {field}.value = '/typed'; {field}.dispatchEvent(new Event('input'))"
    ))
    .await;
    page.run("held[0]()").await;
    page.until("answered === 1").await;
    assert_eq!(
        page.ask(&format!("{field}.value")).await,
        Ok(json!("/typed"))
    );
    page.run("holding = false").await;

    // Its own change refused: the field shows what the API holds, and why.
    page.run(&format!(
        "{field}.value = 'not/absolute'; {field}.dispatchEvent(new Event('input')); \
         {field}.dispatchEvent(new Event('change'))"
    ))
    .await;
    page.until(&format!(
        "document.getElementById('settings-error').textContent !== '' && {field}.value === ''"
    ))
    .await;

    // Left without a change, the field shows what the API holds, here a value set meanwhile by
    // another client of the API. Until then the reading of another key's change leaves it.
    page.run(&format!(
        "{field}.focus(); {field}.value = '/typed'; {field}.dispatchEvent(new Event('input'))"
    ))
    .await;
    page.run(
        "asked('/api/v1/settings', { method: 'PATCH', headers: { 'Content-Type': 'application/json' }, \
           body: JSON.stringify({ 'claude.dataFolder': '/srv/elsewhere' }) }) \
         .then((r) => { if (!r.ok) throw new Error(`refused with ${r.status}`); })",
    )
    .await;
    page.run(&format!("answered = 0; {switch}.click()")).await;
    page.until("answered === 1").await;
    assert_eq!(
        page.ask(&format!("{field}.value")).await,
        Ok(json!("/typed"))
    );
    page.run(&format!("{field}.dispatchEvent(new Event('blur'))"))
        .await;
    assert_eq!(
        page.ask(&format!("{field}.value")).await,
        Ok(json!("/srv/elsewhere"))
    );

    // The section's Reset takes back what is typed, too.
    page.run(&format!(
        "{field}.value = '/typed-again'; {field}.dispatchEvent(new Event('input')); \
         document.getElementById('reset-settings').click()"
    ))
    .await;
    page.until(&format!(
        "document.getElementById('settings-error').textContent === '' && {field}.value === ''"
    ))
    .await;
    // The Reset reached the host, and no change the page sent held what was only typed.
    kept_when(&home, |kept| kept["claude.dataFolder"].is_null()).await;
    let typed = page
        .ask("sent.some((body) => body.includes('/typed'))")
        .await;
    assert_eq!(typed, Ok(json!(false)));
}

/// The settings file of `home`, once `holds` says it holds what a change wrote.
async fn kept_when(home: &std::path::Path, holds: impl Fn(&Value) -> bool) -> Value {
    let file = home.join(".config/brood/settings.json");
    let mut kept = Value::Null;
    let held = wait::within(wait::HANG, async || {
        kept = serde_json::from_str(&std::fs::read_to_string(&file).ok()?).unwrap();
        holds(&kept).then(|| kept.clone())
    })
    .await;
    held.unwrap_or_else(|| panic!("the settings never held it: {kept}"))
}

#[tokio::test(flavor = "multi_thread")]
async fn the_section_of_git_adds_changes_and_removes_git_profiles_and_chooses_the_default() {
    //! Verifies: SEC-git-config-in-a-volume API-settings-file-with-program-keys
    let (home, _, claude) = conversations("page-git-section");
    std::fs::create_dir_all(home.join(".config/brood")).unwrap();
    std::fs::write(
        home.join(".config/brood/settings.json"),
        r#"{ "start.gh": false, "logins.gh": "off",
             "git.profiles": { "play": { "name": "Me", "email": "me@play" } } }"#,
    )
    .unwrap();
    // A container of alpha names the git profile play.
    let fake = Fake::with(TWO);
    fake.containers.lock().unwrap()[0]
        .labels
        .insert("brood.git".into(), "play".into());
    let served = Served::start_at(fake, &claude, true, None, &home).await;
    let Some(mut page) = Page::open(&served, "git-section").await else {
        return;
    };
    page.until(
        "document.getElementById('open-settings') !== null && document.readyState === 'complete'",
    )
    .await;
    page.run("document.getElementById('open-settings').click()")
        .await;
    // GitHub's section holds no setting of git, and git's section is one of its own.
    assert_eq!(
        page.ask(
            "document.getElementById('settings-github').querySelector('[data-host-setting^=\"git.\"], #git-profile') === null"
        )
        .await,
        Ok(json!(true))
    );
    page.run("document.querySelector('[data-settings-section=git]').shadowRoot.querySelector('[part=main]').click()")
        .await;
    // The section says that a change reaches a Workspace at its next start
    // (SEC-git-config-in-a-volume §18).
    assert_eq!(
        page.ask(
            "document.getElementById('settings-git').textContent.includes('reaches a Workspace at its next start')"
        )
        .await,
        Ok(json!(true))
    );
    let default = "document.getElementById('git-default')";
    page.until(&format!(
        "!{default}.disabled && [...{default}.querySelectorAll('option')].map((o) => o.value).join() === 'host,none,play'"
    ))
    .await;
    page.until("document.getElementById('git-profiles').textContent.includes('Me <me@play>')")
        .await;
    // A git profile added is kept in git.profiles, and the keys of the other sections as they were.
    let fill = |id: &str, name: &str, email: &str, key: &str| {
        format!(
            "(() => {{ const f = (n, v) => {{ document.getElementById(`git-profile-${{n}}`).value = v; }}; \
             f('id', {id:?}); f('name', {name:?}); f('email', {email:?}); f('key', {key:?}); \
             document.getElementById('git-profile').requestSubmit(); }})()"
        )
    };
    // The user goes through each field first: a field left empty shows that it is required, and a
    // form sent and started anew shows that of none.
    page.run(
        "['id', 'name', 'email', 'key'].forEach((n) => document.getElementById(`git-profile-${n}`).focus()); \
         document.activeElement.blur()",
    )
    .await;
    let shown = "[...document.querySelectorAll('#git-profile h5-field-text')].map((f) => \
                 f.shadowRoot.querySelector('[part=support]').textContent).join('|')";
    page.until(&format!("{shown}.includes('Required field')"))
        .await;
    let supporting = "[...document.querySelectorAll('#git-profile h5-field-text')].map((f) => \
                      f.getAttribute('supporting') ?? '').join('|')";
    page.run(&fill(
        "work",
        "Me",
        "me@work",
        "ssh-ed25519 AAAAC3NzaC1lZDI1NTE5AAAAIExample",
    ))
    .await;
    let kept = kept_when(&home, |kept| kept["git.profiles"].get("work").is_some()).await;
    assert_eq!(
        kept["git.profiles"]["work"],
        json!({ "name": "Me", "email": "me@work", "signingKey": "ssh-ed25519 AAAAC3NzaC1lZDI1NTE5AAAAIExample" })
    );
    assert_eq!(kept["start.gh"], json!(false));
    assert_eq!(kept["logins.gh"], json!("off"));
    assert_eq!(kept["git.profiles"]["play"]["email"], json!("me@play"));
    page.until(&format!("{shown} === {supporting}")).await;
    // A new git profile reaches a Workspace by its volume at its next start, so no file is written
    // for it on the host (SEC-git-config-in-a-volume §17).
    assert!(!home.join(".config/brood/git/work").exists());
    // The new git profile is a choice of git.default, which the menu sets.
    page.until(&format!(
        "[...{default}.querySelectorAll('option')].some((o) => o.value === 'work')"
    ))
    .await;
    page.run(&format!(
        "{default}.value = 'work'; {default}.dispatchEvent(new Event('change'))"
    ))
    .await;
    kept_when(&home, |kept| kept["git.default"] == json!("work")).await;
    // Edit changes one, and its name stays.
    page.run(
        "[...document.querySelectorAll('#git-profiles li')].find((li) => li.textContent.startsWith('work ')).querySelector('h5-button').click()",
    )
    .await;
    page.until("document.getElementById('git-profile-id').shadowRoot.querySelector('input').readOnly && document.getElementById('git-profile-email').value === 'me@work'")
        .await;
    page.run(
        "document.getElementById('git-profile-name').value = 'Other'; document.getElementById('git-profile').requestSubmit()",
    )
    .await;
    let kept = kept_when(&home, |kept| {
        kept["git.profiles"]["work"]["name"] == json!("Other")
    })
    .await;
    assert_eq!(kept["git.profiles"]["work"]["email"], json!("me@work"));
    // Adding one of a name there is already is refused, and changes it not.
    let error = "document.getElementById('settings-error').textContent";
    page.run(&fill("play", "Thief", "x@x", "")).await;
    page.until(&format!("{error}.includes('play is there already')"))
        .await;
    let kept = kept_when(&home, |_| true).await;
    assert_eq!(kept["git.profiles"]["play"]["name"], json!("Me"));
    // A name of a git profile is 1 to 32 of a-z, 0-9, and -, beginning with a letter
    // (SEC-git-config-in-a-volume §3): another is refused at the field, and the form is not sent:
    // a valid form fires `submit` within `requestSubmit()`.
    page.run(
        "window.submitted = 0; \
         document.getElementById('git-profile').addEventListener('submit', () => submitted++)",
    )
    .await;
    page.run(&fill("Work!", "Me", "x@x", "")).await;
    assert_eq!(page.ask("submitted").await, Ok(json!(0)));
    assert_eq!(
        page.ask("document.getElementById('git-profile-id').matches(':invalid')")
            .await,
        Ok(json!(true))
    );
    // A git profile in use stays, and the page says what names it.
    let remove = |id: &str| {
        format!(
            "[...document.querySelectorAll('#git-profiles li')].find((li) => li.textContent.startsWith('{id} ')).querySelectorAll('h5-button')[1].click()"
        )
    };
    page.run(&remove("play")).await;
    page.until(&format!(
        "{error}.includes(\"'play'\") && {error}.includes(\"'alpha'\")"
    ))
    .await;
    page.run(&remove("work")).await;
    page.until(&format!(
        "{error}.includes(\"'work'\") && {error}.includes('git.default')"
    ))
    .await;
    let kept = kept_when(&home, |_| true).await;
    assert_eq!(kept["git.profiles"].as_object().unwrap().len(), 2);
}

#[tokio::test(flavor = "multi_thread")]
async fn the_start_form_offers_each_choice_of_git_and_names_one_only_where_the_user_chose() {
    //! Verifies: SEC-git-config-in-a-volume G-31
    let (home, _, claude) = conversations("page-start-git");
    std::fs::create_dir_all(home.join(".config/brood")).unwrap();
    std::fs::write(
        home.join(".config/brood/settings.json"),
        r#"{ "git.default": "work", "git.profiles": {
             "work": { "name": "Me", "email": "me@work" }, "play": { "name": "Me", "email": "me@play" } } }"#,
    )
    .unwrap();
    let served = Served::start_at(Fake::with(TWO), &claude, true, None, &home).await;
    let Some(mut page) = Page::open(&served, "start-git").await else {
        return;
    };
    page.until(r#"document.getElementById("new") !== null && document.readyState === "complete""#)
        .await;
    page.run("window.sent = []; WebSocket.prototype.send = function (text) { sent.push(JSON.parse(text)); }")
        .await;
    page.run(r#"document.getElementById("new").click()"#).await;
    // It offers the host's, none, and each git profile, and stands at git.default.
    let choice = "document.getElementById('start-git')";
    page.until(&format!(
        "[...{choice}.querySelectorAll('option')].map((o) => o.value).join() === 'host,none,play,work' && {choice}.value === 'work'"
    ))
    .await;
    let shown = "document.getElementById('start-git').checkVisibility()";
    assert_eq!(page.ask(shown).await, Ok(json!(true)));
    // A Git URL is offered it alike.
    page.run(
        "(() => { const f = document.getElementById('clone-from'); f.value = 'https://example.com/me/app.git'; f.dispatchEvent(new Event('input')); })()",
    )
    .await;
    assert_eq!(page.ask(shown).await, Ok(json!(true)));
    page.run(
        "(() => { const f = document.getElementById('clone-from'); f.value = ''; f.dispatchEvent(new Event('input')); })()",
    )
    .await;
    let folder = |name: &str| {
        let path = home.join(name);
        std::fs::create_dir_all(&path).unwrap();
        format!(
            "(() => {{ const f = document.getElementById('folder'); f.value = {:?}; \
             f.dispatchEvent(new Event('input')); }})()",
            path.display().to_string()
        )
    };
    let sent_last = "sent.filter((m) => m.source).at(-1)";
    let sent_count = "sent.filter((m) => m.source).length";
    // Unchanged, the start names no git, and git.default decides; chosen, it names the choice.
    for (name, chosen) in [
        ("untouched", None),
        ("chosen", Some("play")),
        // After a start that chose, the next names none again until the user chooses.
        ("untouched-after", None),
        ("back", Some("work")),
    ] {
        let before = page.ask(sent_count).await.unwrap();
        page.run(r#"document.getElementById("new").click()"#).await;
        page.run(&folder(name)).await;
        if let Some(chosen) = chosen {
            // Chosen as the user does: the select opens on a click, and a click on an option
            // chooses it.
            page.run(&format!(
                "{{ const c = {choice}; c.shadowRoot.querySelector('[part~=field]').click(); \
                 const i = [...c.querySelectorAll('option')].findIndex((o) => o.value === '{chosen}'); \
                 c.shadowRoot.getElementById(`option-${{i}}`).click(); }}"
            ))
            .await;
            page.until(&format!("{choice}.value === '{chosen}'")).await;
        }
        page.run(r#"document.getElementById("start").requestSubmit()"#)
            .await;
        page.until(&format!("{sent_count} > {before}")).await;
        let named = page.ask(&format!("{sent_last}.git ?? null")).await.unwrap();
        let expected = match chosen {
            Some("play") => json!("play"),
            _ => Value::Null,
        };
        assert_eq!(named, expected, "{name}");
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn the_folder_git_urls_are_cloned_into_is_chosen_among_the_hosts_folders() {
    //! Verifies: API-host-folders-listed-by-name API-settings-file-with-program-keys
    let (home, _, claude) = conversations("page-clone-into");
    let into = home.join("clones");
    std::fs::create_dir_all(&into).unwrap();
    let served = Served::start_at(Fake::with(TWO), &claude, true, None, &home).await;
    let Some(mut page) = Page::open(&served, "clone-into").await else {
        return;
    };
    page.until(
        "document.getElementById('open-settings') !== null && document.readyState === 'complete'",
    )
    .await;
    page.run("document.getElementById('open-settings').click()")
        .await;
    page.run("document.querySelector('[data-settings-section=sources]').shadowRoot.querySelector('[part=main]').click()")
        .await;
    let field = "document.querySelector('[data-host-setting=\"start.cloneInto\"]')";
    page.until(&format!("!{field}.disabled")).await;
    page.run(&format!(
        "{field}.value = {:?}; document.getElementById('choose-clone-into').click()",
        into.display().to_string()
    ))
    .await;
    // It opens at the folder typed, and takes the one chosen as if it were typed.
    page.until(
        "document.getElementById('folder-chooser').open && \
         !document.getElementById('chooser-choose').disabled && \
         document.getElementById('chooser-crumbs').textContent.endsWith('clones')",
    )
    .await;
    // The path is facet's breadcrumbs; its part before the last lists the folder above, and the
    // folder's entry leads back.
    let parent = into.parent().unwrap().display().to_string();
    assert_eq!(
        page.ask(
            "[...document.getElementById('chooser-crumbs').querySelectorAll('option')].at(-2).value"
        )
        .await,
        Ok(json!(parent))
    );
    page.run(
        "[...document.getElementById('chooser-crumbs').shadowRoot\
           .querySelectorAll('button[part~=part]')].at(-1).click()",
    )
    .await;
    page.until(&format!(
        "[...document.getElementById('chooser-crumbs').querySelectorAll('option')].at(-1).value \
         === {parent:?}"
    ))
    .await;
    page.run(
        "[...document.querySelectorAll('#chooser-folders h5-entry')]\
           .find((e) => e.textContent === 'clones/').shadowRoot.querySelector('[part=main]').click()",
    )
    .await;
    page.until("document.getElementById('chooser-crumbs').textContent.endsWith('clones')")
        .await;
    // A folder without folders gives the focus to the choice of it.
    page.until("document.activeElement?.id === 'chooser-choose'")
        .await;
    page.run("document.getElementById('chooser-choose').click()")
        .await;
    page.until("!document.getElementById('folder-chooser').open")
        .await;
    let kept = kept_when(&home, |kept| !kept["start.cloneInto"].is_null()).await;
    assert_eq!(kept["start.cloneInto"], json!(into.display().to_string()));
    assert_eq!(
        page.ask("document.getElementById('settings').open").await,
        Ok(json!(true))
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn the_settings_show_each_topic_in_a_section_of_its_own_with_only_its_keys() {
    //! Verifies: API-settings-file-with-program-keys OPS-claude-data-kept-per-workspace
    let (home, _, claude) = conversations("page-topics");
    let served = Served::start_at(Fake::with(TWO), &claude, true, None, &home).await;
    let (status, _, body) = served
        .get("/api/v1/settings", &[("Authorization", &served.bearer())])
        .await;
    assert_eq!(status, 200);
    let answer: Value = serde_json::from_slice(&body).unwrap();
    // Each topic with its keys, as the table of API-settings-file-with-program-keys §2 names them.
    let expected = json!({
        "claude": ["claude.dataFolder", "claude.telemetry", "claude.telemetryLogInterval",
                   "claude.telemetryRepository", "claude.telemetryTraces", "logins.claude",
                   "start.claude"],
        "github": ["logins.gh", "start.gh"],
        "git": ["git.default", "git.profiles"],
        "sources": ["logins.trusted", "start.cloneInto"],
        "telemetry": ["telemetry.logs", "telemetry.metricInterval", "telemetry.metrics",
                      "telemetry.otlp", "telemetry.protocol", "telemetry.traces"],
    });
    // The API answers the same topics.
    for setting in answer["settings"].as_array().unwrap() {
        let topic = setting["topic"].as_str().unwrap();
        let keys = expected[topic].as_array().unwrap();
        assert!(keys.contains(&setting["key"]), "{setting}");
    }
    let Some(mut page) = Page::open(&served, "topics").await else {
        return;
    };
    page.until(
        "document.getElementById('open-settings') !== null && document.readyState === 'complete'",
    )
    .await;
    page.run("document.getElementById('open-settings').click()")
        .await;
    let field = "document.querySelector('[data-host-setting=\"claude.dataFolder\"]')";
    page.until(&format!("!{field}.disabled")).await;
    // The keys each section offers, by its controls.
    let shown = page
        .ask(
            "Object.fromEntries(['claude', 'github', 'git', 'sources', 'telemetry'].map((topic) => \
             [topic, [...document.querySelectorAll(`#settings-${topic} [data-host-setting], \
             #settings-${topic} [data-key]`)].map((c) => c.dataset.hostSetting ?? c.dataset.key) \
             .sort()]))",
        )
        .await
        .unwrap();
    assert_eq!(shown, expected);
    // The section of GitHub says what it gives.
    page.run("document.querySelector('[data-settings-section=github]').shadowRoot.querySelector('[part=main]').click()")
        .await;
    let scope = page
        .ask("document.getElementById('settings-github-scope').textContent")
        .await
        .unwrap();
    let scope = scope.as_str().unwrap();
    assert!(
        scope.contains("only gh's login and its installation"),
        "{scope}"
    );
    // The data folder of Claude Code is set in its section.
    page.run("document.querySelector('[data-settings-section=claude]').shadowRoot.querySelector('[part=main]').click()")
        .await;
    let folder = home.join("claude-data").display().to_string();
    page.run(&format!(
        "{field}.value = {folder:?}; {field}.dispatchEvent(new Event('change'))"
    ))
    .await;
    let kept = kept_when(&home, |kept| !kept["claude.dataFolder"].is_null()).await;
    assert_eq!(kept["claude.dataFolder"], json!(folder));
}

#[tokio::test(flavor = "multi_thread")]
async fn the_chat_shows_the_images_of_prompts_and_results_and_the_files_handed_over() {
    //! Verifies: API-uploads-written-into-workspace G-34
    let (home, transcripts, claude) = conversations("page-images");
    std::fs::write(home.join("agents.json"), "[]").unwrap();
    const DOT: &str = "iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR42mNk+M9QDwADhgGAWjR9awAAAABJRU5ErkJggg==";
    let uploads = home.join(".brood/uploads");
    std::fs::create_dir_all(&uploads).unwrap();
    let image = uploads.join("17-a shot#1.png");
    let decoded = std::process::Command::new("sh")
        .args(["-c", r#"printf %s "$1" | base64 -d >"$2""#, "_", DOT])
        .arg(&image)
        .status()
        .unwrap();
    assert!(decoded.success());
    let notes = uploads.join("18-notes.txt");
    std::fs::write(&notes, "Some notes.").unwrap();
    let marked = uploads.join("19-notes.md");
    std::fs::write(&marked, "# Notes\n\nMarked notes.").unwrap();
    let [image, notes, marked] = [&image, &notes, &marked].map(|p| p.display().to_string());
    let of = |n: usize, role: &str, content: Value| {
        json!({
            "type": role, "uuid": format!("line-{n}"), "timestamp": format!("2026-12-20T00:{n:02}:00.000Z"),
            "message": { "role": role, "content": content },
        })
        .to_string()
    };
    let used = |id: &str, name: &str, input: Value| json!([{ "type": "tool_use", "id": id, "name": name, "input": input }]);
    let gave = |id: &str, content: Value| json!([{ "type": "tool_result", "tool_use_id": id, "content": content }]);
    let png = |kind: &str| json!({ "type": "image", "source": { "type": "base64", "media_type": kind, "data": DOT } });
    let gone = "/brood-none/gone.png";
    const TALL: &str = "page-images-tall.png";
    let lines = [
        line(
            1,
            "user",
            &format!("Look at this.\n\nAttached files:\n- {image}\n- {notes}\n- {marked}"),
        ),
        of(
            2,
            "assistant",
            used("read", "Read", json!({ "file_path": "/x.png" })),
        ),
        of(
            3,
            "user",
            gave("read", json!([png("image/png"), png("image/svg+xml")])),
        ),
        of(
            4,
            "assistant",
            used(
                "send",
                "SendUserFile",
                json!({ "files": [image, gone], "caption": "Two shots" }),
            ),
        ),
        of(5, "user", gave("send", json!("2 files delivered"))),
        // Three at once, by a name in the Workspace's folder, each larger than 1 MiB.
        of(
            6,
            "assistant",
            used(
                "tall",
                "SendUserFile",
                json!({ "files": [TALL, TALL, TALL] }),
            ),
        ),
        of(7, "user", gave("tall", json!("3 files delivered"))),
    ];
    std::fs::write(
        transcripts.join(format!("{FIRST}.jsonl")),
        lines.join("\n") + "\n",
    )
    .unwrap();
    let served = Served::start_at(Fake::with(TWO), &claude, true, None, &home).await;
    let Some(mut page) = Page::open(&served, "images").await else {
        return;
    };
    page.until(r##"document.querySelector('#workspaces [data-name="alpha"]') !== null"##)
        .await;
    let drawn = page
        .ask(
            "(() => { const c = document.createElement('canvas'); [c.width, c.height] = [600, 340]; \
             c.getContext('2d').fillRect(0, 0, 600, 340); return c.toDataURL().split(',')[1]; })()",
        )
        .await
        .unwrap();
    let tall = super::scratch().join("work").join(TALL);
    let made = std::process::Command::new("sh")
        .args([
            "-c",
            r#"printf %s "$1" | base64 -d >"$2" && head -c 2000000 /dev/zero >>"$2""#,
            "_",
        ])
        .arg(drawn.as_str().unwrap())
        .arg(&tall)
        .status()
        .unwrap();
    assert!(made.success());
    page.run(OPEN_CHAT).await;
    page.run(OPEN_MENU).await;
    let entry = format!(r#"document.querySelector('#conversations-menu [title="{FIRST}"]')"#);
    page.until(&format!("{entry} !== null")).await;
    page.run(&format!("{entry}.click()")).await;

    // The chat stays at its end while they load, and where the reader scrolled up, it stays there.
    page.until(
        "[...document.querySelectorAll('.message.sent img')].filter((i) => i.naturalHeight === 340).length === 3",
    )
    .await;
    let left = "(() => { const c = document.getElementById('chat'); return c.scrollHeight - c.scrollTop - c.clientHeight; })()";
    page.until(&format!("{left} < 2")).await;
    // One that took its room and is not loaded yet, when an answer is drawn: the end stays in view.
    page.run(
        "document.querySelector('.message.sent:last-child').style.paddingBottom = '400px'; \
         document.dispatchEvent(new Event('visibilitychange')); \
         document.querySelector('.message.sent:last-child img').dispatchEvent(new Event('load'))",
    )
    .await;
    page.until(&format!("{left} < 2")).await;
    const UP: &str = "document.getElementById('chat').scrollTop -= 180;";
    const LOADED: &str =
        "document.querySelector('.message.sent:last-child img').dispatchEvent(new Event('load'));";
    const FRAMES: &str =
        "new Promise((done) => requestAnimationFrame(() => requestAnimationFrame(done)))";
    let to_end = format!("document.getElementById('chat').scrollTop = 1e6; {FRAMES}");
    page.run(UP).await;
    page.run(&format!("{FRAMES}.then(() => {{ {LOADED} }})"))
        .await;
    assert_eq!(page.ask(&format!("{left} > 170")).await, Ok(json!(true)));
    // Also where the image loads before the page hears of the scrolling, and where the chat is
    // drawn before that.
    page.run(&to_end).await;
    page.until(&format!("{left} < 2")).await;
    page.run(&format!("{UP} {LOADED}")).await;
    assert_eq!(page.ask(&format!("{left} > 170")).await, Ok(json!(true)));
    page.run(&to_end).await;
    page.until(&format!("{left} < 2")).await;
    // The 30 ms are those of `draw` in app.js.
    page.run(&format!(
        "(() => {{ const later = window.setTimeout; \
         window.setTimeout = (f, ms, ...rest) => later(ms !== 30 ? f : () => {{ \
           window.setTimeout = later; {UP} f(); window.drawnAfterScroll = true; }}, ms, ...rest); }})()"
    ))
    .await;
    // Asked for again, as a drawing that was due before goes by the timer of before.
    page.until(
        "window.drawnAfterScroll === true || \
         (document.dispatchEvent(new Event('visibilitychange')), false)",
    )
    .await;
    assert_eq!(page.ask(&format!("{left} > 170")).await, Ok(json!(true)));

    // The prompt shows its image, its other file by name, and not their paths.
    let shown =
        |at: &str| format!("[...document.querySelectorAll('{at} img')].map((i) => i.naturalWidth)");
    page.until(&format!(
        "JSON.stringify({}) === '[1]'",
        shown("#history .message.user")
    ))
    .await;
    assert_eq!(
        page.ask("document.querySelector('#history .message.user').innerText.split(/\\n+/)")
            .await,
        Ok(json!(["Look at this.", "notes.txt", "notes.md"]))
    );
    // What was handed over stands in the chat itself, and a file that is gone by its name.
    page.until(&format!(
        "JSON.stringify({}) === '[1]' && \
         document.querySelector('.message.sent').innerText.split(/\\n+/).join() === 'Two shots,gone.png'",
        shown(".message.sent:not(:last-child)")
    ))
    .await;
    // A line opened at the end of the chat stays in view when the chat is drawn again.
    page.run(&to_end).await;
    page.until(&format!("{left} < 2")).await;
    page.run(
        "[...document.querySelectorAll('.step summary')].at(-1).click(); \
         document.querySelector('.message.sent:last-child').style.paddingBottom = '1000px'; \
         document.querySelector('.message.sent:last-child img').dispatchEvent(new Event('load'))",
    )
    .await;
    assert_eq!(page.ask(&format!("{left} > 300")).await, Ok(json!(true)));

    // The result of a tool shows the image it holds, and no other kind.
    // The browser loads an image only near the view, so the reader scrolls to it.
    page.run(
        "document.querySelector('.step summary').click(); \
         document.querySelector('.step').scrollIntoView()",
    )
    .await;
    page.until(&format!(
        "JSON.stringify({}) === '[1]' && \
         document.querySelector('.step .result pre').textContent === '[image]'",
        shown(".step .result")
    ))
    .await;
    page.run("document.querySelector('.step .picture').click()")
        .await;
    page.until("document.getElementById('picture').open && document.querySelector('#picture img').naturalWidth === 1")
        .await;
    page.run("document.querySelector('#picture img').click()")
        .await;
    page.until("!document.getElementById('picture').open").await;
    // Any other file opens beside the chat.
    page.run("document.querySelector('.message.user .file').click()")
        .await;
    page.until("document.getElementById('preview-body').textContent.includes('Some notes.')")
        .await;
    // Markdown shows rendered, and its source with facet's segment beside the first.
    page.run("document.querySelectorAll('.message.user .file')[1].click()")
        .await;
    page.until("document.getElementById('preview-body').textContent.includes('Marked notes.')")
        .await;
    assert_eq!(
        page.ask("document.querySelector('#preview-body h1')?.textContent ?? null")
            .await,
        Ok(json!("Notes"))
    );
    page.run(
        "document.getElementById('preview-views').shadowRoot \
         .querySelectorAll('[part~=segment]')[1].click()",
    )
    .await;
    page.until("document.getElementById('preview-body').textContent.includes('# Notes')")
        .await;

    // The page takes facet's typeface, also for its headings.
    page.until(
        "[...document.fonts].some((f) => f.family.includes('Inter') && f.status === 'loaded')",
    )
    .await;
    assert_eq!(
        page.ask("[...document.querySelectorAll('body, h1, h2, button')].every((n) => getComputedStyle(n).fontFamily.startsWith('Inter'))")
            .await,
        Ok(json!(true))
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn the_headings_beside_a_preview_are_facets_entry_list_with_one_stop_of_the_tab_key() {
    //! Verifies: ARC-web-ui-controls-from-facet
    let (home, transcripts, claude) = conversations("page-outline");
    std::fs::write(home.join("agents.json"), "[]").unwrap();
    let uploads = home.join(".brood/uploads");
    std::fs::create_dir_all(&uploads).unwrap();
    let long = "A line of text.\n\n".repeat(60);
    let headings = |n: usize| {
        (1..=n)
            .map(|i| format!("## Part {i}\n\nText.\n\n"))
            .collect::<String>()
    };
    let files = [
        (
            "20-outline.md",
            format!("# Notes\n\n{long}## First\n\n{long}### Deep\n\n{long}## Second\n\n{long}"),
        ),
        ("21-one.md", "# One\n\nOne heading alone.".to_string()),
        ("22-long.md", headings(200)),
        ("23-many.md", headings(1001)),
    ]
    .map(|(name, text)| {
        let path = uploads.join(name);
        std::fs::write(&path, text).unwrap();
        path.display().to_string()
    });
    let text = format!("Read these.\n\nAttached files:\n- {}", files.join("\n- "));
    std::fs::write(
        transcripts.join(format!("{FIRST}.jsonl")),
        line(1, "user", &text) + "\n",
    )
    .unwrap();
    let served = Served::start_at(Fake::with(TWO), &claude, true, None, &home).await;
    let Some(mut page) = Page::open(&served, "outline").await else {
        return;
    };
    page.until(r##"document.querySelector('#workspaces [data-name="alpha"]') !== null"##)
        .await;
    page.run(OPEN_CHAT).await;
    page.run(OPEN_MENU).await;
    let entry = format!(r#"document.querySelector('#conversations-menu [title="{FIRST}"]')"#);
    page.until(&format!("{entry} !== null")).await;
    page.run(&format!("{entry}.click()")).await;
    page.until("document.querySelectorAll('.message.user .file').length === 4")
        .await;
    const OPEN: &str = "document.querySelectorAll('.message.user .file')";
    page.run(&format!("{OPEN}[0].click()")).await;
    page.until("document.querySelectorAll('#preview-body h1, #preview-body h2, #preview-body h3').length === 4")
        .await;

    // Each heading is an entry of facet's list, at its level; the one read now is current.
    const ENTRIES: &str = "[...document.querySelectorAll('#preview-outline h5-entry')]";
    let current = format!("{ENTRIES}.findIndex((e) => e.current === 'location')");
    assert_eq!(
        page.ask(&format!("{ENTRIES}.map((e) => [e.textContent, e.level])"))
            .await,
        Ok(json!([
            ["Notes", 1],
            ["First", 2],
            ["Deep", 3],
            ["Second", 2]
        ]))
    );
    assert_eq!(
        page.ask("document.querySelector('#preview-outline h5-entry-list').roving")
            .await,
        Ok(json!(true))
    );
    page.until(&format!("{current} === 0")).await;
    // A stroke on the rail for each, and the list over it unseen until the pointer or the focus.
    const STROKES: &str =
        "[...document.querySelectorAll('#preview-outline .rail span')].map((s) => s.className)";
    const SHOWN: &str =
        "getComputedStyle(document.querySelector('#preview-outline .headings')).opacity === '1'";
    assert_eq!(page.ask(STROKES).await, Ok(json!(["now", "", "", ""])));
    assert_eq!(page.ask(SHOWN).await, Ok(json!(false)));

    // The Tab key reaches the list at the current entry alone, and the arrows the others.
    let focused = format!("{ENTRIES}.indexOf(document.activeElement)");
    page.run("document.getElementById('preview-body').focus()")
        .await;
    back_tab(&mut page).await;
    assert_eq!(page.ask(&focused).await, Ok(json!(0)));
    assert_eq!(page.ask(SHOWN).await, Ok(json!(true)));
    press(&mut page, "ArrowDown").await;
    press(&mut page, "ArrowDown").await;
    assert_eq!(page.ask(&focused).await, Ok(json!(2)));
    // An entry chosen goes to its heading, becomes current, and gives the focus back to the text.
    press(&mut page, "Enter").await;
    page.until(&format!(
        "{current} === 2 && document.activeElement.id === 'preview-body'"
    ))
    .await;
    let top = "(() => { const b = document.getElementById('preview-body'); \
               const h = document.querySelector('#preview-body h3'); \
               return Math.abs(h.getBoundingClientRect().top - b.getBoundingClientRect().top) < 30; })()";
    assert_eq!(page.ask(top).await, Ok(json!(true)));
    assert_eq!(
        page.ask(STROKES).await,
        Ok(json!(["read", "read", "now", ""]))
    );
    assert_eq!(page.ask(SHOWN).await, Ok(json!(false)));

    // The pointer on the rail opens the list; a click in it closes it until the pointer leaves.
    const RAIL: &str = "document.querySelector('#preview-outline .rail')";
    point(&mut page, RAIL, false).await;
    page.until(SHOWN).await;
    point(
        &mut page,
        "document.querySelectorAll('#preview-outline h5-entry')[1]",
        true,
    )
    .await;
    page.until(&format!("{current} === 1")).await;
    assert_eq!(page.ask(SHOWN).await, Ok(json!(false)));
    point(
        &mut page,
        "document.querySelector('#preview-body p')",
        false,
    )
    .await;
    point(&mut page, RAIL, false).await;
    page.until(SHOWN).await;
    point(
        &mut page,
        "document.querySelector('#preview-body p')",
        false,
    )
    .await;
    page.until(&format!("!({SHOWN})")).await;
    // Below the rail, in the outline's column, the pointer opens nothing.
    let below = page
        .ask("(() => { const r = document.getElementById('preview-outline').getBoundingClientRect(); \
              return [r.x + r.width / 2, r.bottom - 10]; })()")
        .await
        .unwrap();
    page.call(
        "Input.dispatchMouseEvent",
        json!({ "type": "mouseMoved", "x": below[0], "y": below[1] }),
    )
    .await;
    assert_eq!(
        page.ask("document.getElementById('preview-outline').matches(':hover')")
            .await,
        Ok(json!(true))
    );
    assert_eq!(page.ask(SHOWN).await, Ok(json!(false)));
    // A list closed by a click opens again once the pointer went down the column and back.
    point(&mut page, RAIL, false).await;
    page.until(SHOWN).await;
    point(
        &mut page,
        "document.querySelectorAll('#preview-outline h5-entry')[1]",
        true,
    )
    .await;
    assert_eq!(page.ask(SHOWN).await, Ok(json!(false)));
    page.call(
        "Input.dispatchMouseEvent",
        json!({ "type": "mouseMoved", "x": below[0], "y": below[1] }),
    )
    .await;
    point(&mut page, RAIL, false).await;
    page.until(SHOWN).await;
    point(
        &mut page,
        "document.querySelector('#preview-body p')",
        false,
    )
    .await;
    page.until(&format!("!({SHOWN})")).await;

    // Scrolled to its end, the text's last heading is the current one, and Tab reaches it.
    page.run(
        "{ const b = document.getElementById('preview-body'); b.scrollTop = b.scrollHeight; }",
    )
    .await;
    page.until(&format!("{current} === 3")).await;
    page.run("document.getElementById('preview-body').focus()")
        .await;
    back_tab(&mut page).await;
    assert_eq!(page.ask(&focused).await, Ok(json!(3)));

    // A place the arrows reached in one file's outline is no stop of the next file's, though the
    // heading read now is the first in both.
    page.run("{ const b = document.getElementById('preview-body'); b.focus(); b.scrollTop = 0; }")
        .await;
    page.until(&format!("{current} === 0")).await;
    back_tab(&mut page).await;
    press(&mut page, "ArrowDown").await;
    press(&mut page, "ArrowDown").await;
    assert_eq!(page.ask(&focused).await, Ok(json!(2)));
    page.run("document.getElementById('preview-body').focus()")
        .await;
    page.run(&format!("{OPEN}[2].click()")).await;
    page.until(&format!("{ENTRIES}.length === 200")).await;
    page.until(&format!("{current} === 0")).await;
    page.run("document.getElementById('preview-body').focus()")
        .await;
    back_tab(&mut page).await;
    assert_eq!(page.ask(&focused).await, Ok(json!(0)));

    // A long list opens at the heading read now.
    page.run(
        "{ const b = document.getElementById('preview-body'); b.focus(); b.scrollTop = b.scrollHeight; }",
    )
    .await;
    page.until(&format!("{current} === 199")).await;
    point(&mut page, RAIL, false).await;
    page.until(SHOWN).await;
    assert_eq!(
        page.ask(
            "(() => { const l = document.querySelector('#preview-outline .headings').getBoundingClientRect(); \
             const e = document.querySelector('#preview-outline h5-entry[current]').getBoundingClientRect(); \
             return e.top >= l.top && e.bottom <= l.bottom; })()"
        )
        .await,
        Ok(json!(true))
    );
    point(
        &mut page,
        "document.querySelector('#preview-body p')",
        false,
    )
    .await;

    // One heading needs no outline, and more than a thousand find no room.
    page.run(&format!("{OPEN}[1].click()")).await;
    page.until(
        "document.getElementById('preview-body').textContent.includes('One heading alone.')",
    )
    .await;
    assert_eq!(
        page.ask("document.getElementById('preview-outline').hidden")
            .await,
        Ok(json!(true))
    );
    page.run(&format!("{OPEN}[3].click()")).await;
    page.until("document.querySelectorAll('#preview-body h2').length === 1001")
        .await;
    assert_eq!(
        page.ask("document.getElementById('preview-outline').hidden")
            .await,
        Ok(json!(true))
    );
}

/// A server of its own on the loopback, which answers as `app` says, and its address.
async fn fixture(app: axum::Router) -> String {
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let address = listener.local_addr().unwrap().to_string();
    tokio::spawn(async move { axum::serve(listener, app).await });
    address
}

/// A route that answers `body` as a page once `after` has passed.
fn page_after(after: Duration, body: &'static str) -> axum::routing::MethodRouter {
    axum::routing::get(move || async move {
        tokio::time::sleep(after).await;
        axum::response::Html(body)
    })
}

/// What a page test that waits in vain says, with a page `wait` of one second.
async fn failure_of(address: &str, case: &str, expression: &str) -> Option<String> {
    use futures_util::FutureExt;
    let mut page = Page::open_url(&format!("http://{address}/"), case).await?;
    page.wait = Duration::from_secs(1);
    let failed = std::panic::AssertUnwindSafe(page.until(expression))
        .catch_unwind()
        .await
        .expect_err("the expression never holds");
    let said = failed.downcast_ref::<String>().cloned();
    Some(said.unwrap_or_else(|| failed.downcast_ref::<&str>().unwrap().to_string()))
}

#[tokio::test(flavor = "multi_thread")]
async fn a_page_test_that_waits_in_vain_shows_what_the_browser_logged() {
    let body = "<p>loaded</p><script>throw new Error('broken as it loads')</script>";
    let address = fixture(axum::Router::new().route("/", page_after(Duration::ZERO, body))).await;
    let Some(said) = failure_of(&address, "thrown", "window.never === true").await else {
        return;
    };
    assert!(said.contains("never true:"), "{said}");
    assert!(said.contains("broken as it loads"), "{said}");
}

#[tokio::test(flavor = "multi_thread")]
async fn a_page_test_that_waits_in_vain_names_each_request_without_an_answer() {
    let body = "<p>loaded</p><script>fetch('/api/v1/hangs')</script>";
    let app = axum::Router::new()
        .route("/", page_after(Duration::ZERO, body))
        .route(
            "/api/v1/hangs",
            axum::routing::get(std::future::pending::<()>),
        );
    let address = fixture(app).await;
    let Some(said) = failure_of(&address, "unanswered", "window.never === true").await else {
        return;
    };
    assert!(said.contains("never true:"), "{said}");
    assert!(
        said.contains(&format!("http://{address}/api/v1/hangs")),
        "{said}"
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn a_page_test_waits_for_its_server_to_answer_and_not_for_a_time() {
    let body = "<p id=\"there\">loaded</p>";
    let late = page_after(Duration::from_secs(3), body);
    let address = fixture(axum::Router::new().route("/", late)).await;
    let Some(mut page) = Page::open_url(&format!("http://{address}/"), "late").await else {
        return;
    };
    page.wait = Duration::from_secs(1);
    page.until("document.getElementById('there') !== null")
        .await;
}

/// A page of its own that loads `conversations.js` of the web UI, and `tools.js` it imports, as
/// they are, and holds what it exports as `window.conversations`.
fn reader() -> axum::Router {
    let script = |name: &'static str| {
        axum::routing::get(move || async move {
            let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
                .join("web")
                .join(name);
            let body = std::fs::read_to_string(path).unwrap();
            (
                [(axum::http::header::CONTENT_TYPE, "text/javascript")],
                body,
            )
        })
    };
    let body = r#"<script type="module">
        import * as conversations from "/conversations.js";
        window.conversations = conversations;
    </script>"#;
    axum::Router::new()
        .route("/", page_after(Duration::ZERO, body))
        .route("/conversations.js", script("conversations.js"))
        .route("/tools.js", script("tools.js"))
}

/// Whether `actual` holds what `expected` names: each key of an object, and each item of a list of
/// the same length.
fn holds(actual: &Value, expected: &Value) -> bool {
    match (actual, expected) {
        (Value::Object(actual), Value::Object(expected)) => expected
            .iter()
            .all(|(key, value)| actual.get(key).is_some_and(|a| holds(a, value))),
        (Value::Array(actual), Value::Array(expected)) => {
            actual.len() == expected.len() && actual.iter().zip(expected).all(|(a, e)| holds(a, e))
        }
        _ => actual == expected,
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn the_chat_reads_each_line_of_both_dialects_of_claude_code_as_its_table_says() {
    //! Verifies: API-chat-holds-one-restartable-claude API-conversations-listed-by-transcript
    //! Verifies: G-34 G-35
    // Each row holds lines of Claude Code, in its transcript or in its live output, and what the
    // chat shows of them: the messages `spoken` reads of each line, as `grouped` puts them
    // together. A row names what it must show of a message, and need not name all of it. Each line
    // of a row must be of a kind the chat knows, so that a row that shows nothing is not passed by
    // a line it skips unread.
    let table: Value = serde_json::from_str(include_str!("lines.json")).unwrap();
    let address = fixture(reader()).await;
    let Some(mut page) = Page::open_url(&format!("http://{address}/"), "lines").await else {
        return;
    };
    page.until("window.conversations !== undefined").await;
    let shown = page
        .ask(&format!(
            "(() => {{ const {{ spoken, grouped, messagesOf }} = window.conversations; \
             return {table}.map((row) => ({{ \
               known: messagesOf(row.lines.map((line) => JSON.stringify(line)).join('\\n')).known, \
               shows: grouped(row.lines.flatMap((line) => \
                 spoken(line, row.from ? Date.parse(row.from) : null))) }})); }})()"
        ))
        .await
        .unwrap();
    let rows = table.as_array().unwrap();
    assert!(!rows.is_empty());
    let wrong: Vec<String> = rows
        .iter()
        .zip(shown.as_array().unwrap())
        .filter(|(row, read)| {
            read["known"] != json!(row["lines"].as_array().unwrap().len())
                || !holds(&read["shows"], &row["shows"])
        })
        .map(|(row, read)| {
            format!(
                "{}:\n  knows     {} of {} lines\n  shows     {}\n  must show {}",
                row["about"],
                read["known"],
                row["lines"].as_array().unwrap().len(),
                read["shows"],
                row["shows"]
            )
        })
        .collect();
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

#[tokio::test(flavor = "multi_thread")]
async fn the_dialog_to_remove_asks_about_claude_codes_data_and_keeps_it_at_first() {
    //! Verifies: OPS-claude-data-kept-per-workspace
    let (home, _, claude) = conversations("page-remove");
    let data = home.join(".local/share/brood/claude");
    let folder = data.join("alpha");
    for name in ["alpha", "beta"] {
        std::fs::create_dir_all(data.join(name).join("projects")).unwrap();
        std::fs::write(
            data.join(format!("{name}.brood-source")),
            format!("/src/{name}\n"),
        )
        .unwrap();
    }
    let fake = Fake::with(&[
        ("alpha", "/src/alpha", "exited"),
        ("beta", "/src/beta", "exited"),
        ("gamma", "/src/gamma", "exited"),
    ]);
    for (i, name) in ["alpha", "beta"].into_iter().enumerate() {
        let label = data.join(name).display().to_string();
        let labels = &mut fake.containers.lock().unwrap()[i].labels;
        labels.insert("brood.claudeData".into(), label);
    }
    let served = Served::start_at(fake.clone(), &claude, true, None, &home).await;
    let Some(mut page) = Page::open(&served, "remove").await else {
        return;
    };
    let gone = |name: &str| {
        let containers = fake.containers.lock().unwrap();
        !containers.iter().any(|c| c.id == format!("id-{name}"))
    };
    for (name, keep) in [("alpha", true), ("beta", false)] {
        let item = format!(r##"document.querySelector('#workspaces [data-name="{name}"]')"##);
        page.until(&format!("{item} !== null")).await;
        page.run(&format!(
            "{item}.shadowRoot.querySelector('[part=main]').click()"
        ))
        .await;
        page.until(&format!(
            "document.getElementById('title').textContent === '{name}'"
        ))
        .await;
        page.run("document.getElementById('menu-button').click()")
            .await;
        page.run("document.getElementById('remove-workspace').click()")
            .await;
        page.until("document.getElementById('remove').open").await;
        let text = page
            .ask("document.getElementById('remove').textContent")
            .await
            .unwrap();
        let shown = data.join(name).display().to_string();
        assert!(text.as_str().unwrap().contains(&shown), "{text}");
        // Keeping is preset.
        let kept = page
            .ask("document.getElementById('remove-keep').checked")
            .await
            .unwrap();
        assert_eq!(kept, json!(true));
        if !keep {
            page.run("document.getElementById('remove-keep').click()")
                .await;
        }
        page.run("document.getElementById('remove-go').click()")
            .await;
        // The folder goes after the container, and its record after the folder, so the test
        // waits for all three.
        let record = data.join(format!("{name}.brood-source"));
        let settled = || gone(name) && data.join(name).exists() == keep && record.exists() == keep;
        wait::within(wait::HANG, async || settled().then_some(())).await;
        assert!(gone(name), "{name}");
        let left = data.join(name).exists();
        assert_eq!(left, keep, "{name}");
        assert_eq!(record.exists(), keep);
    }
    assert!(folder.join("projects").is_dir());
    // A container without the label has no folder to ask about.
    let item = r##"document.querySelector('#workspaces [data-name="gamma"]')"##;
    page.until(&format!("{item} !== null")).await;
    page.run(&format!(
        "{item}.shadowRoot.querySelector('[part=main]').click()"
    ))
    .await;
    page.until("document.getElementById('title').textContent === 'gamma'")
        .await;
    page.run("document.getElementById('menu-button').click()")
        .await;
    page.run("document.getElementById('remove-workspace').click()")
        .await;
    page.until("document.getElementById('remove').open").await;
    let hidden = page
        .ask("document.getElementById('remove-data').hidden")
        .await
        .unwrap();
    assert_eq!(hidden, json!(true));
}
