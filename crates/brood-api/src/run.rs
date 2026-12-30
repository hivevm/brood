//! Runs a Workspace's VS Code tasks and launch configurations without a debugger, as `brood task`,
//! `brood launch`, and the web UI's tab `Run` do (API-vscode-runs-with-guessed-uri). The files are
//! read by `brood_devcontainer::vscode`; here their commands run through the Brood Server.

use std::collections::HashMap;
use std::future::Future;
use std::pin::Pin;

use brood_client::{Connection, ProcessEvent};
use brood_core::opener::Opener;
use brood_core::vscode::{self, Input, Launch, LaunchKind, Runnables, Task, TaskKind, Variables};
use regex::Regex;

/// The most of each file that is read.
const MAX_FILE: usize = 1024 * 1024;

/// Reads `.vscode/tasks.json` and `.vscode/launch.json` of the Workspace's `folder`; a file that is
/// missing holds nothing (§1).
pub async fn load(connection: &mut Connection, folder: &str) -> Result<Runnables, String> {
    let mut read = async |file: &str| {
        match connection
            .read_file_up_to(&format!("{folder}/{file}"), MAX_FILE)
            .await
        {
            Ok(bytes) => Ok(bytes.map(|b| String::from_utf8_lossy(&b).into_owned())),
            // §1: "A file that is missing holds nothing."
            Err(e) if e.is_not_found() => Ok(None),
            Err(e) => Err(format!("{file}: {e}")),
        }
    };
    let mut runnables = Runnables::default();
    if let Some(text) = read(vscode::TASKS_FILE).await? {
        let (tasks, inputs) = vscode::read_tasks(&text)?;
        runnables.tasks = tasks;
        runnables.inputs = inputs;
    }
    if let Some(text) = read(vscode::LAUNCH_FILE).await? {
        let (launches, compounds, inputs) = vscode::read_launch(&text)?;
        runnables.launches = launches;
        runnables.compounds = compounds;
        for input in inputs {
            if !runnables.inputs.iter().any(|i| i.id == input.id) {
                runnables.inputs.push(input);
            }
        }
    }
    Ok(runnables)
}

/// The environment of the Workspace's login shell, which `${env:NAME}` reads (§6).
pub async fn environment(
    connection: &mut Connection,
    folder: &str,
) -> Result<HashMap<String, String>, String> {
    // `env -0` where it is, else `env`, whose values then hold no line break.
    for (argv, separator) in [(vec!["env", "-0"], 0u8), (vec!["env"], b'\n')] {
        let argv: Vec<String> = argv.into_iter().map(String::from).collect();
        let mut process = connection
            .run_in_login_shell(&argv, &[], folder)
            .await
            .map_err(|e| e.to_string())?;
        let mut out = Vec::new();
        let status = loop {
            match process.next().await.map_err(|e| e.to_string())? {
                Some(ProcessEvent::Stdout(data)) => out.extend(data),
                Some(ProcessEvent::Stderr(_)) => {}
                Some(ProcessEvent::Exit(status)) => break status.as_shell_status(),
                Some(ProcessEvent::TakenOver) | None => break -1,
            }
        };
        if status == 0 {
            return Ok(out
                .split(|b| *b == separator)
                .filter_map(|entry| {
                    let entry = String::from_utf8_lossy(entry);
                    let (k, v) = entry.split_once('=')?;
                    Some((k.to_string(), v.to_string()))
                })
                .collect());
        }
    }
    Err("the Workspace's environment could not be read, so ${env:...} is refused".into())
}

/// `text` without the escapes of colour and cursor a program prints to a terminal, as VS Code
/// matches a line.
fn plain(text: &str) -> String {
    static ESCAPES: std::sync::OnceLock<Regex> = std::sync::OnceLock::new();
    ESCAPES
        .get_or_init(|| Regex::new("\x1b\\[[0-9;?]*[ -/]*[@-~]|\x1b[()][A-Za-z0-9]").unwrap())
        .replace_all(text, "")
        .into_owned()
}

/// How long a background task gets to be ready; it runs on after it, and the run goes on.
const READY_WITHIN: std::time::Duration = std::time::Duration::from_secs(120);

/// The shell a task's command line runs in: the Workspace's user's, as `SHELL` names it, else
/// `sh` (§2).
fn shell_of(values: &Values<'_>) -> String {
    values
        .env
        .get("SHELL")
        .filter(|s| s.starts_with('/'))
        .cloned()
        .unwrap_or_else(|| "sh".into())
}

/// Refuses an unclosed variable in `texts`, and every variable Brood does not interpret, before
/// anything runs (API-vscode-runs-with-guessed-uri §6).
fn refuse_unknown(texts: &[String]) -> Result<(), String> {
    if let Some(refusal) = texts.iter().find_map(|t| vscode::unclosed_variable(t)) {
        return Err(refusal);
    }
    let unknown: Vec<String> = texts
        .iter()
        .flat_map(|t| vscode::unknown_variables(t))
        .collect();
    match unknown.first() {
        None => Ok(()),
        Some(name) => Err(vscode::refusal(name)),
    }
}

/// The texts of the task `label` and of what it depends on, whose variables a run substitutes.
fn task_texts(runnables: &Runnables, label: &str) -> Vec<String> {
    let mut texts = Vec::new();
    let mut seen: Vec<String> = Vec::new();
    let mut next = vec![label.to_string()];
    while let Some(label) = next.pop() {
        if seen.contains(&label) {
            continue;
        }
        if let Some(task) = vscode::find_task(&runnables.tasks, &label) {
            texts.extend(task.texts().into_iter().map(String::from));
            next.extend(task.depends_on.iter().cloned());
        }
        seen.push(label);
    }
    texts
}

/// A command ready to run: its words, its variables, its folder, and, for a background task, the
/// line it is ready at.
#[derive(Clone, Debug)]
pub struct Run {
    pub label: String,
    pub argv: Vec<String>,
    pub env: Vec<(String, String)>,
    pub cwd: String,
    pub background: bool,
    /// The background task's `endsPattern`; `None` counts it ready at its first line.
    pub ready_at: Option<Regex>,
    /// What could not be read, such as an `endsPattern` of a form `regex` does not read.
    pub notes: Vec<String>,
}

/// The values of the variables, with the inputs asked through `ask` once each (§6).
pub struct Values<'a> {
    folder: String,
    env: HashMap<String, String>,
    inputs: Vec<Input>,
    answers: HashMap<String, String>,
    ask: &'a (dyn Fn(&Input) -> Result<String, String> + Send + Sync),
    /// The tasks run to their end or ready in this run, which a second `dependsOn` reuses.
    done: Vec<String>,
}

impl<'a> Values<'a> {
    /// The values for the Workspace's `folder` and its environment `env`: an input that
    /// `answers` holds is not asked.
    pub fn new(
        folder: String,
        env: HashMap<String, String>,
        inputs: Vec<Input>,
        answers: HashMap<String, String>,
        ask: &'a (dyn Fn(&Input) -> Result<String, String> + Send + Sync),
    ) -> Self {
        Self {
            folder,
            env,
            inputs,
            answers,
            ask,
            done: Vec::new(),
        }
    }

    /// `text` with its variables substituted.
    pub fn substitute(&mut self, text: &str) -> Result<String, String> {
        let env = self.env.clone();
        let env = move |name: &str| env.get(name).cloned();
        let (inputs, answers, ask) = (&self.inputs, &mut self.answers, self.ask);
        let mut input = |id: &str| -> Result<String, String> {
            if let Some(answer) = answers.get(id) {
                return Ok(answer.clone());
            }
            let input = inputs
                .iter()
                .find(|i| i.id == id)
                .ok_or_else(|| format!("no input '{id}' is named in inputs"))?;
            let answer = ask(input)?;
            answers.insert(id.to_string(), answer.clone());
            Ok(answer)
        };
        let folder = self.folder.clone();
        vscode::substitute(
            text,
            &mut Variables {
                folder: &folder,
                env: &env,
                input: &mut input,
            },
        )
    }

    fn all(&mut self, texts: &[String]) -> Result<Vec<String>, String> {
        texts.iter().map(|t| self.substitute(t)).collect()
    }

    fn folder_of(&mut self, cwd: Option<&String>) -> Result<String, String> {
        match cwd {
            None => Ok(self.folder.clone()),
            Some(cwd) => {
                let cwd = self.substitute(cwd)?;
                Ok(if cwd.starts_with('/') {
                    cwd
                } else {
                    format!("{}/{cwd}", self.folder)
                })
            }
        }
    }

    fn env_of(&mut self, env: &[(String, String)]) -> Result<Vec<(String, String)>, String> {
        env.iter()
            .map(|(k, v)| Ok((k.clone(), self.substitute(v)?)))
            .collect()
    }
}

/// The command of `task`, its variables substituted (§2).
fn task_run(task: &Task, values: &mut Values<'_>) -> Result<Run, String> {
    let argv = match &task.kind {
        TaskKind::Shell { command, args } => {
            let line = vscode::shell_line(&values.substitute(command)?, &values.all(args)?);
            vec![shell_of(values), "-c".to_string(), line]
        }
        TaskKind::Nothing => vec!["true".to_string()],
        TaskKind::Extension(kind) => {
            return Err(format!(
                "the task '{}' is of type '{kind}', which a VS Code extension runs; brood runs \
                 shell, process, cargo, and npm tasks",
                task.label
            ));
        }
        TaskKind::Process { command, args } => {
            let mut argv = vec![values.substitute(command)?];
            argv.extend(values.all(args)?);
            argv
        }
        TaskKind::Cargo { command, args } => {
            let mut argv = vec!["cargo".to_string(), values.substitute(command)?];
            argv.extend(values.all(args)?);
            argv
        }
        TaskKind::Npm { script } => vec!["npm".into(), "run".into(), values.substitute(script)?],
    };
    let mut notes = Vec::new();
    // A background task is named in its command, so that a run reuses its own Session alone.
    let argv = if task.background {
        let mut named = vec!["env".to_string(), format!("BROOD_TASK={}", task.label)];
        named.extend(argv);
        named
    } else {
        argv
    };
    if task.background && task.ends_pattern.is_none() {
        notes.push(format!(
            "'{}' has no endsPattern brood reads; it counts as ready at its first line",
            task.label
        ));
    }
    let ready_at = match &task.ends_pattern {
        Some(pattern) => match Regex::new(pattern) {
            Ok(regex) => Some(regex),
            Err(_) => {
                notes.push(format!(
                    "the endsPattern of '{}' is a regular expression brood does not read; the \
                     task counts as ready at its first line",
                    task.label
                ));
                None
            }
        },
        None => None,
    };
    Ok(Run {
        label: task.label.clone(),
        argv,
        env: values.env_of(&task.env)?,
        cwd: values.folder_of(task.cwd.as_ref())?,
        background: task.background,
        ready_at,
        notes,
    })
}

/// Where the output of what runs before the main command goes: a line of brood's own, or a part
/// of a command's output on its stream.
pub trait Report: Send + Sync {
    fn note(&self, line: &str);
    fn output(&self, data: &[u8], error: bool);
    /// A line on what `dispatch` started, opened, or did not run, for a caller that shows it as
    /// it comes; `Started` holds the same.
    fn told(&self, _line: &str) {}
    /// The Session of a main command, as soon as it started; `Started` holds the same once
    /// `dispatch` is through.
    fn started(&self, _session: u64) {}
    /// Called once a compound's configurations started; `dispatch` waits for their addresses
    /// until each opened or what this returns ends. By default it ends at once, as the API
    /// answers: each configuration's watcher runs on and opens its address on its own.
    fn waiting(&self) -> Pin<Box<dyn Future<Output = ()> + Send + '_>> {
        Box::pin(std::future::ready(()))
    }
}

/// What a run names: a task, a launch configuration, or a compound (§7).
#[derive(Clone, Copy, Debug)]
pub enum Target<'a> {
    Task(&'a str),
    Launch(&'a str),
    Compound(&'a str),
}

/// What `dispatch` started: the Sessions, the URLs opened, the notes, and the main command where
/// the caller runs it attached.
#[derive(Default)]
pub struct Started {
    pub sessions: Vec<u64>,
    pub opened: Vec<String>,
    pub notes: Vec<String>,
    pub attach: Option<(Run, Option<ServerReady>)>,
}

/// Runs `target` after what it needs first, as `brood task`, `brood launch`, and the API do
/// (§7). With `attach`, the main command of a task or a launch configuration is left to the
/// caller, which runs it attached; otherwise it runs detached. A background task runs detached
/// until it is ready. A compound runs each of its configurations detached, each with a detached
/// watcher that opens the address of its `serverReadyAction` (§5); it then waits for each
/// address, or for its Session to end, until `Report::waiting` ends.
pub async fn dispatch(
    connection: &Connection,
    runnables: &Runnables,
    target: Target<'_>,
    attach: bool,
    values: &mut Values<'_>,
    report: &dyn Report,
    opener: &Opener,
) -> Result<Started, String> {
    let mut started = Started::default();
    let (names, compound) = match target {
        Target::Task(label) => {
            let main = prepare_task(connection, runnables, label, values, report).await?;
            for note in &main.notes {
                report.told(note);
            }
            started.notes.extend(main.notes.clone());
            if main.background {
                started
                    .sessions
                    .push(start_background(connection, &main, report).await?);
            } else if attach {
                started.attach = Some((main, None));
            } else {
                let id = start_detached(connection, &main).await?;
                report.started(id);
                started.sessions.push(id);
            }
            return Ok(started);
        }
        Target::Launch(name) => (vec![name.to_string()], false),
        // §4: a compound launches each of its configurations.
        Target::Compound(compound) => (
            runnables
                .compounds
                .iter()
                .find(|c| c.name == compound)
                .ok_or_else(|| format!("no compound is named '{compound}'"))?
                .configurations
                .clone(),
            true,
        ),
    };
    // Each watcher is spawned detached, so that it outlives the caller's wait, a client that
    // went away, and an error of a later configuration.
    let mut watching = Vec::new();
    for name in &names {
        match prepare_launch(connection, runnables, name, values, report).await? {
            Launched::Run(main, ready) if attach && !compound => {
                started.attach = Some((main, ready));
            }
            Launched::Run(main, ready) => {
                let id = start_detached(connection, &main).await?;
                report.started(id);
                report.told(&format!("'{name}' runs on as Session {id}"));
                started.sessions.push(id);
                if let Some(ready) = ready {
                    let watch = tokio::spawn(open_when_ready(
                        connection.clone_handle(),
                        id,
                        ready,
                        opener.clone(),
                    ));
                    if compound {
                        watching.push(watch);
                    }
                }
            }
            Launched::Open(url) => {
                report.told(&format!("opening {url}"));
                if let Err(e) = opener(&url) {
                    report.told(&e);
                    started.notes.push(e);
                }
                started.opened.push(url);
            }
            Launched::NotRun(note) => {
                let named = format!("{name}: {note}");
                report.told(if compound { &named } else { &note });
                started.notes.push(named);
            }
        }
    }
    // §7: `brood launch` waits for each serverReadyAction of a compound to open its address, or
    // for its Session to end; the caller may end the wait, and the Sessions and watchers run on.
    // The API answers at once, as the default of `waiting` ends at once.
    if !watching.is_empty() {
        tokio::select! {
            biased;
            _ = report.waiting() => {}
            _ = async {
                for watch in watching {
                    let _ = watch.await;
                }
            } => {}
        }
    }
    Ok(started)
}

/// Watches the Session `id` and opens the URL of the first line `ready` matches, on the host
/// (§5).
pub async fn open_when_ready(
    mut connection: Connection,
    id: u64,
    ready: ServerReady,
    opener: Opener,
) {
    let Ok(mut process) = connection.watch_process(id).await else {
        return;
    };
    let mut lines = crate::lines::Lines::default();
    while let Ok(Some(event)) = process.next().await {
        let (data, error) = match event {
            ProcessEvent::Stdout(data) => (data, false),
            ProcessEvent::Stderr(data) => (data, true),
            _ => return,
        };
        if let Some(url) = lines.push(&data, error).iter().find_map(|l| ready.url(l)) {
            let _ = opener(&url);
            return;
        }
    }
}

/// Runs what `label` needs before it: its dependencies, at once or in sequence, each to its end
/// or, in the background, until it is ready (§2, §3). Returns the task itself, unrun.
async fn prepare_task(
    connection: &Connection,
    runnables: &Runnables,
    label: &str,
    values: &mut Values<'_>,
    report: &dyn Report,
) -> Result<Run, String> {
    let task = vscode::find_task(&runnables.tasks, label)
        .ok_or_else(|| format!("no task is labelled '{label}'"))?;
    refuse_unknown(&task_texts(runnables, label))?;
    let mut seen = vec![label.to_string()];
    run_dependencies(connection, runnables, &task, values, report, &mut seen).await?;
    task_run(&task, values)
}

/// Runs `task` and what it depends on: to its end, or in the background until it is ready.
async fn run_whole(
    connection: &Connection,
    runnables: &Runnables,
    task: &Task,
    values: &mut Values<'_>,
    report: &dyn Report,
    seen: &mut Vec<String>,
) -> Result<(), String> {
    if values.done.contains(&task.label) {
        return Ok(());
    }
    run_dependencies(connection, runnables, task, values, report, seen).await?;
    let run = task_run(task, values)?;
    for note in &run.notes {
        report.note(note);
    }
    if run.background {
        let id = start_background(connection, &run, report).await?;
        report.note(&format!(
            "'{}' runs in the background as Session {id}",
            run.label
        ));
    } else {
        let status = run_to_end(connection, &run, report).await?;
        if status != 0 {
            return Err(format!("'{}' ended with {status}", run.label));
        }
    }
    values.done.push(task.label.clone());
    Ok(())
}

async fn run_dependencies(
    connection: &Connection,
    runnables: &Runnables,
    task: &Task,
    values: &mut Values<'_>,
    report: &dyn Report,
    seen: &mut Vec<String>,
) -> Result<(), String> {
    // The dependencies run one after another, each to its end or until it is ready, so that the
    // inputs are asked one at a time (§2).
    for name in &task.depends_on {
        if seen.contains(name) {
            return Err(format!("'{}' depends on '{name}' in a circle", task.label));
        }
        let dependency = vscode::find_task(&runnables.tasks, name).ok_or_else(|| {
            format!(
                "'{}' depends on '{name}', which no task is labelled",
                task.label
            )
        })?;
        seen.push(name.clone());
        Box::pin(run_whole(
            connection,
            runnables,
            &dependency,
            values,
            report,
            seen,
        ))
        .await?;
        seen.pop();
    }
    Ok(())
}

/// Runs `run` bound to the call, its output reported, and returns its exit status.
async fn run_to_end(
    connection: &Connection,
    run: &Run,
    report: &dyn Report,
) -> Result<i32, String> {
    report.note(&format!("running '{}'", run.label));
    let mut connection = connection.clone_handle();
    let mut process = connection
        .run_in_login_shell(&run.argv, &run.env, &run.cwd)
        .await
        .map_err(|e| e.to_string())?;
    process
        .control()
        .close_stdin()
        .await
        .map_err(|e| e.to_string())?;
    loop {
        match process.next().await.map_err(|e| e.to_string())? {
            Some(ProcessEvent::Stdout(data)) => report.output(&data, false),
            Some(ProcessEvent::Stderr(data)) => report.output(&data, true),
            Some(ProcessEvent::Exit(status)) => return Ok(status.as_shell_status()),
            Some(ProcessEvent::TakenOver) | None => return Err("the command was cut off".into()),
        }
    }
}

/// Starts the background task `run` as a Session and returns its id once it is ready: once a line
/// matches its `endsPattern`, or at its first line. A Session of the same command that runs
/// already is reused, and counts as ready (§3).
async fn start_background(
    connection: &Connection,
    run: &Run,
    report: &dyn Report,
) -> Result<u64, String> {
    let mut connection = connection.clone_handle();
    let sessions = connection.sessions().await.map_err(|e| e.to_string())?;
    if let Some(running) = sessions
        .iter()
        .find(|s| s.kind == "process" && s.exit.is_none() && s.command == run.argv)
    {
        report.note(&format!(
            "'{}' runs already as Session {}",
            run.label, running.id
        ));
        return Ok(running.id);
    }
    report.note(&format!("starting '{}' in the background", run.label));
    let mut process = connection
        .run_session(&run.argv, &run.env, &run.cwd, true)
        .await
        .map_err(|e| e.to_string())?;
    let id = process.id().ok_or("the background task got no Session")?;
    process
        .control()
        .close_stdin()
        .await
        .map_err(|e| e.to_string())?;
    let mut lines = crate::lines::Lines::default();
    let deadline = tokio::time::Instant::now() + READY_WITHIN;
    loop {
        let event = match tokio::time::timeout_at(deadline, process.next()).await {
            Ok(event) => event.map_err(|e| e.to_string())?,
            Err(_) => {
                report.note(&format!(
                    "'{}' printed no ready line within {} seconds; it runs on as Session {id}",
                    run.label,
                    READY_WITHIN.as_secs()
                ));
                process.detach().await;
                return Ok(id);
            }
        };
        let (data, error) = match event {
            Some(ProcessEvent::Stdout(data)) => (data, false),
            Some(ProcessEvent::Stderr(data)) => (data, true),
            Some(ProcessEvent::Exit(status)) => {
                return Err(format!(
                    "'{}' ended with {} before it was ready",
                    run.label,
                    status.as_shell_status()
                ));
            }
            Some(ProcessEvent::TakenOver) | None => {
                return Err(format!("'{}' was cut off before it was ready", run.label));
            }
        };
        report.output(&data, error);
        let ready = lines
            .push(&data, error)
            .iter()
            .any(|line| match &run.ready_at {
                Some(regex) => regex.is_match(&plain(line)),
                None => true,
            });
        if ready {
            process.detach().await;
            return Ok(id);
        }
    }
}

/// Starts `main` as a process Session that runs on without a client, and returns its id.
async fn start_detached(connection: &Connection, main: &Run) -> Result<u64, String> {
    let mut connection = connection.clone_handle();
    let process = connection
        .run_session(&main.argv, &main.env, &main.cwd, true)
        .await
        .map_err(|e| e.to_string())?;
    let id = process.id().ok_or("the command got no Session")?;
    process
        .control()
        .close_stdin()
        .await
        .map_err(|e| e.to_string())?;
    process.detach().await;
    Ok(id)
}

/// What a launch configuration comes to, once its `preLaunchTask` ran (§4).
enum Launched {
    /// A command to run, with the URL its output opens where `serverReadyAction` asks.
    Run(Run, Option<ServerReady>),
    /// A URL for the host's browser.
    Open(String),
    /// A type Brood does not run, named.
    NotRun(String),
}

/// The URL a line of a launched program's output opens (§5).
#[derive(Clone, Debug)]
pub struct ServerReady {
    pattern: Regex,
    /// `None` where `uriFormat` is unset (§5).
    uri_format: Option<String>,
}

impl ServerReady {
    /// The URL `line` opens, where it matches: `%s` takes the pattern's first group, or the
    /// whole match where it has none. Without a `uriFormat`, a port opens
    /// `http://localhost:<port>` and any other capture opens as it stands, as in VS Code.
    pub fn url(&self, line: &str) -> Option<String> {
        let line = plain(line);
        let captures = self.pattern.captures(&line)?;
        let value = captures
            .get(1)
            .or_else(|| captures.get(0))
            .map(|m| m.as_str())
            .unwrap_or_default();
        let format = match &self.uri_format {
            Some(format) => format.as_str(),
            None if !value.is_empty() && value.bytes().all(|b| b.is_ascii_digit()) => {
                "http://localhost:%s"
            }
            None => "%s",
        };
        Some(format.replace("%s", value))
    }
}

/// Runs the `preLaunchTask` of the configuration `name` and returns what it comes to (§4).
async fn prepare_launch(
    connection: &Connection,
    runnables: &Runnables,
    name: &str,
    values: &mut Values<'_>,
    report: &dyn Report,
) -> Result<Launched, String> {
    let launch = runnables
        .launches
        .iter()
        .find(|l| l.name == name)
        .ok_or_else(|| format!("no launch configuration is named '{name}'"))?
        .clone();
    let mut texts: Vec<String> = launch.texts().into_iter().map(String::from).collect();
    if let Some(label) = &launch.pre_launch_task {
        texts.extend(task_texts(runnables, label));
    }
    refuse_unknown(&texts)?;
    if let Some(label) = &launch.pre_launch_task {
        let task = vscode::find_task(&runnables.tasks, label)
            .ok_or_else(|| format!("its preLaunchTask '{label}' is labelled by no task"))?;
        let mut seen = vec![label.clone()];
        run_whole(connection, runnables, &task, values, report, &mut seen).await?;
    }
    launched(connection, &launch, values, report).await
}

async fn launched(
    connection: &Connection,
    launch: &Launch,
    values: &mut Values<'_>,
    report: &dyn Report,
) -> Result<Launched, String> {
    let server_ready = match &launch.server_ready {
        Some(ready) if ready.opens => Some(ServerReady {
            pattern: Regex::new(&ready.pattern).map_err(|e| {
                format!(
                    "the serverReadyAction pattern of '{}' is no regular expression brood reads: \
                     {e}",
                    launch.name
                )
            })?,
            uri_format: ready
                .uri_format
                .as_deref()
                .map(|format| values.substitute(format))
                .transpose()?,
        }),
        Some(ready) => {
            report.note(&format!(
                "serverReadyAction '{}' of '{}' is not run; brood opens a browser alone",
                ready.action, launch.name
            ));
            None
        }
        None => None,
    };
    let args = values.all(&launch.args)?;
    let env = values.env_of(&launch.env)?;
    let cwd = values.folder_of(launch.cwd.as_ref())?;
    let run = |argv: Vec<String>| Run {
        label: launch.name.clone(),
        argv,
        env: env.clone(),
        cwd: cwd.clone(),
        background: false,
        ready_at: None,
        notes: Vec::new(),
    };
    match &launch.kind {
        LaunchKind::Program(program) => {
            let mut argv = vec![values.substitute(program)?];
            argv.extend(args);
            Ok(Launched::Run(run(argv), server_ready))
        }
        LaunchKind::Command(command) => {
            let line = values.substitute(command)?;
            Ok(Launched::Run(
                run(vec![shell_of(values), "-c".into(), line]),
                server_ready,
            ))
        }
        LaunchKind::Url(url) => Ok(Launched::Open(values.substitute(url)?)),
        LaunchKind::NotRun => Ok(Launched::NotRun(format!(
            "a configuration of type '{}' runs under a debugger alone; brood ran its preLaunchTask",
            launch.kind_name
        ))),
        LaunchKind::Cargo {
            args: cargo_args,
            name,
            kind,
        } => {
            let executable = build(
                connection,
                &values.all(cargo_args)?,
                &cwd,
                &env,
                name.as_deref(),
                kind.as_deref(),
                report,
            )
            .await?;
            let mut argv = vec![executable];
            argv.extend(args);
            Ok(Launched::Run(run(argv), server_ready))
        }
    }
}

/// Runs `cargo` with `args` and its messages in JSON, and returns the executable it built that
/// `name` and `kind` filter, the last one where several pass (§4).
async fn build(
    connection: &Connection,
    args: &[String],
    cwd: &str,
    env: &[(String, String)],
    name: Option<&str>,
    kind: Option<&str>,
    report: &dyn Report,
) -> Result<String, String> {
    let mut argv = vec!["cargo".to_string()];
    argv.extend(args.iter().cloned());
    if !args.iter().any(|a| a.starts_with("--message-format")) {
        argv.push("--message-format=json-render-diagnostics".into());
    }
    report.note(&format!("building: {}", argv.join(" ")));
    let mut connection = connection.clone_handle();
    let mut process = connection
        .run_in_login_shell(&argv, env, cwd)
        .await
        .map_err(|e| e.to_string())?;
    process
        .control()
        .close_stdin()
        .await
        .map_err(|e| e.to_string())?;
    let mut lines = crate::lines::Lines::default();
    let mut executables: Vec<String> = Vec::new();
    let status = loop {
        match process.next().await.map_err(|e| e.to_string())? {
            Some(ProcessEvent::Stdout(data)) => {
                for line in lines.push(&data, false) {
                    if let Some(found) = artifact(&line, name, kind)
                        && !executables.contains(&found)
                    {
                        executables.push(found);
                    }
                }
            }
            Some(ProcessEvent::Stderr(data)) => report.output(&data, true),
            Some(ProcessEvent::Exit(status)) => break status.as_shell_status(),
            Some(ProcessEvent::TakenOver) | None => return Err("the build was cut off".into()),
        }
    };
    if status != 0 {
        return Err(format!("cargo ended with {status}"));
    }
    // As CodeLLDB: one executable, or the filter tells which.
    match executables.as_slice() {
        [one] => Ok(one.clone()),
        [] => Err("cargo built no executable the configuration's filter names".into()),
        many => Err(format!(
            "cargo built {} executables, which cargo.filter of the configuration tells apart: {}",
            many.len(),
            many.join(", ")
        )),
    }
}

/// The executable of a `compiler-artifact` message, where `name` and `kind` pass it.
fn artifact(line: &str, name: Option<&str>, kind: Option<&str>) -> Option<String> {
    let message: serde_json::Value = serde_json::from_str(line).ok()?;
    if message.get("reason")?.as_str()? != "compiler-artifact" {
        return None;
    }
    let target = message.get("target")?;
    if let Some(name) = name
        && target.get("name")?.as_str()? != name
    {
        return None;
    }
    if let Some(kind) = kind
        && !target
            .get("kind")?
            .as_array()?
            .iter()
            .any(|k| k.as_str() == Some(kind))
    {
        return None;
    }
    message.get("executable")?.as_str().map(String::from)
}

/// The inputs the task `label` asks, with those of what it depends on.
pub fn task_inputs(runnables: &Runnables, label: &str) -> Vec<String> {
    let texts = task_texts(runnables, label);
    vscode::inputs_in(texts.iter().map(String::as_str))
}

/// The inputs the configuration `name` asks, with those of its `preLaunchTask`.
pub fn launch_inputs(runnables: &Runnables, name: &str) -> Vec<String> {
    let Some(launch) = runnables.launches.iter().find(|l| l.name == name) else {
        return Vec::new();
    };
    let mut ids = vscode::inputs_in(launch.texts());
    if let Some(task) = &launch.pre_launch_task {
        for id in task_inputs(runnables, task) {
            if !ids.contains(&id) {
                ids.push(id);
            }
        }
    }
    ids
}

#[cfg(test)]
mod tests {
    //! Verifies: API-vscode-runs-with-guessed-uri G-23
    use super::*;

    #[test]
    fn the_inputs_of_a_run_are_those_of_the_texts_it_substitutes() {
        let (tasks, _) = vscode::read_tasks(
            r#"{ "tasks": [
              { "label": "pre ${input:label}", "type": "shell", "command": "echo ${input:command}",
                "options": { "env": { "${input:key}": "${input:value}" } } } ] }"#,
        )
        .unwrap();
        let (launches, _, _) = vscode::read_launch(
            r#"{ "configurations": [
              { "name": "web ${input:name}", "type": "chrome", "request": "launch",
                "url": "http://localhost:${input:port}", "preLaunchTask": "pre ${input:label}",
                "serverReadyAction": { "pattern": "${input:pattern}", "uriFormat": "${input:uri}",
                  "action": "openExternally" } } ] }"#,
        )
        .unwrap();
        let runnables = Runnables {
            tasks,
            launches,
            ..Runnables::default()
        };
        // §6: a name, a label, a key, or a pattern is not substituted, so it asks nothing.
        assert_eq!(
            task_inputs(&runnables, "pre ${input:label}"),
            ["command", "value"]
        );
        assert_eq!(
            launch_inputs(&runnables, "web ${input:name}"),
            ["port", "uri", "command", "value"]
        );
    }

    #[test]
    fn server_ready_takes_the_first_group_or_the_whole_match() {
        let ready = ServerReady {
            pattern: Regex::new("localhost:([0-9]+)").unwrap(),
            uri_format: Some("http://localhost:%s".into()),
        };
        assert_eq!(
            ready.url("  ➜  Local:   http://localhost:5173/").as_deref(),
            Some("http://localhost:5173")
        );
        assert_eq!(ready.url("building"), None);
        let whole = ServerReady {
            pattern: Regex::new("https?://\\S+").unwrap(),
            uri_format: Some("%s".into()),
        };
        assert_eq!(
            whole.url("ready at http://0.0.0.0:8080").as_deref(),
            Some("http://0.0.0.0:8080")
        );
        // Without a uriFormat, a captured URL opens as it stands and a port on localhost.
        let unset = ServerReady {
            pattern: Regex::new("(https?://\\S+|[0-9]+)$").unwrap(),
            uri_format: None,
        };
        assert_eq!(
            unset.url("catalog: http://localhost:3001/").as_deref(),
            Some("http://localhost:3001/")
        );
        assert_eq!(
            unset.url("listening on port 3001").as_deref(),
            Some("http://localhost:3001")
        );
    }

    #[test]
    fn a_cargo_message_names_the_executable_its_filter_passes() {
        let message = |name: &str, kind: &str, exe: &str| {
            serde_json::json!({
                "reason": "compiler-artifact",
                "target": { "name": name, "kind": [kind] },
                "executable": exe
            })
            .to_string()
        };
        let line = message("app", "bin", "/w/target/debug/app");
        assert_eq!(
            artifact(&line, Some("app"), Some("bin")).as_deref(),
            Some("/w/target/debug/app")
        );
        assert_eq!(artifact(&line, Some("other"), None), None);
        assert_eq!(artifact(&line, None, Some("lib")), None);
        let library = serde_json::json!({
            "reason": "compiler-artifact", "target": { "name": "x", "kind": ["lib"] }, "executable": null
        })
        .to_string();
        assert_eq!(artifact(&library, None, None), None);
        assert_eq!(artifact(r#"{"reason":"build-finished"}"#, None, None), None);
    }

    #[test]
    fn a_task_comes_to_its_command_with_its_variables_and_folder() {
        let (tasks, inputs) = vscode::read_tasks(
            r#"{ "tasks": [
              { "label": "dev", "type": "shell", "command": "bun", "args": ["run", "${input:script}"],
                "options": { "cwd": "web", "env": { "HOME_COPY": "${env:HOME}" } }, "isBackground": true,
                "problemMatcher": { "background": { "endsPattern": "(?!)ready" } } },
              { "label": "p", "type": "process", "command": "cargo", "args": ["test"] }
            ], "inputs": [ { "id": "script", "type": "promptString" } ] }"#,
        )
        .unwrap();
        let ask = |input: &Input| Ok(format!("asked-{}", input.id));
        let mut values = Values {
            folder: "/workspaces/app".into(),
            env: HashMap::from([("HOME".to_string(), "/home/vscode".to_string())]),
            inputs,
            answers: HashMap::new(),
            ask: &ask,
            done: Vec::new(),
        };
        let run = task_run(&tasks[0], &mut values).unwrap();
        // A background task is named in its command; without SHELL the line runs in `sh`.
        assert_eq!(
            run.argv,
            ["env", "BROOD_TASK=dev", "sh", "-c", "bun run asked-script"]
        );
        assert_eq!(run.cwd, "/workspaces/app/web");
        assert_eq!(
            run.env,
            [("HOME_COPY".to_string(), "/home/vscode".to_string())]
        );
        assert!(run.background);
        // A lookahead is no expression `regex` reads: the task is ready at its first line.
        assert!(run.ready_at.is_none());
        assert_eq!(run.notes.len(), 1);
        let run = task_run(&tasks[1], &mut values).unwrap();
        assert_eq!(run.argv, ["cargo", "test"]);
        assert_eq!(run.cwd, "/workspaces/app");
        // The user's shell runs a command line where SHELL names it.
        values.env.insert("SHELL".into(), "/bin/bash".into());
        let run = task_run(&tasks[0], &mut values).unwrap();
        assert_eq!(&run.argv[2..4], ["/bin/bash", "-c"]);
    }
}
