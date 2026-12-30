# API-vscode-runs-with-guessed-uri: Brood runs a Workspace's VS Code tasks and launch configurations without a debugger, from a subset it reads with VS Code's aliases

- **Status:** 🟢 accepted
- **Date:** 2026-12-30
- **Deciders:** Brood maintainers
- **Applies to:** `crates/brood-devcontainer/`, `crates/brood-api/`, `crates/brood-cli/`, the commands `brood task` and `brood launch`, the web UI
- **Supersedes:** [API-vscode-runs-with-aliases](API-vscode-runs-with-aliases.md)

## Context

The maintainer's projects keep how they build and start in `.vscode/tasks.json` and
`.vscode/launch.json`. In VS Code a launch configuration first runs its `preLaunchTask`, such as a
Vite server in the background. It then starts the program, and opens the host's browser once the
output names its address (`serverReadyAction`). Outside VS Code a user types each command again.
Brood runs a Workspace's task or launch configuration as a process Session, without a debugger,
from the command line and the UI (G-23). It opens the host's browser where the output matches
`serverReadyAction` (G-29).

Most of the projects' launch configurations debug a Rust program built by `cargo`, through the
CodeLLDB extension's `cargo` key. Others run a command in a terminal (`node-terminal`), or open a
URL in Chrome. Debugging needs an extension's debug adapter and an editor to show its breakpoints.
Running the same program needs neither. An editor or a debugger of Brood's own is a non-goal of
the specification.

A background task tells VS Code it is ready by its problem matcher's `background.endsPattern`.
VS Code reuses a background task that runs already.

VS Code reads names it keeps for older files beside the documented ones: the launch types
`pwa-chrome` and `pwa-msedge` for `chrome` and `msedge`, the variable `${workspaceRoot}` for
`${workspaceFolder}`, and `${/}` for `${pathSeparator}`. Launch files written by older versions
of VS Code or its templates still carry them. Brood reads them as VS Code does.

Brood refuses a `${` that no `}` closes before anything runs, as it refuses an unknown variable.

Where `serverReadyAction` has no `uriFormat`, VS Code guesses it from what the pattern captured. A
capture of digits alone is a port and opens `http://localhost:<port>`. Any other capture, such as
a whole address, opens as it stands. The earlier decision put `http://localhost:` before every
capture. A program that printed `http://localhost:3001/` then opened
`http://localhost:http://localhost:3001/`.

A process Session outlives its call
([API-sessions-resume-where-stopped §2](API-sessions-resume-where-stopped.md)), and the host's
browser opens through
[API-host-browser-opened-on-request §1](API-host-browser-opened-on-request.md).

## Decision

We will run a Workspace's VS Code tasks and launch configurations without a debugger, from the
subset described here, each as a process Session.

1. **Reading.** Brood reads `.vscode/tasks.json` and `.vscode/launch.json` of the Workspace's
   folder through its Brood Server, with comments and trailing commas allowed. A file that is
   missing holds nothing. A key outside this subset is ignored, and a value of a key in it that
   Brood cannot use is refused by name. The keys of an entry's `linux` block stand over its own.
2. **Tasks.** A task of type `shell` runs its `command` and quoted `args` in the user's shell, as
   `SHELL` names it in the login shell, else `sh`. One of type `process` runs its `command` with its
   `args`. Each reads `options.cwd` and `options.env`. `dependsOn` runs first, one task after
   another, each to its end or until it is ready, and each once in a run. A task without a command
   of its own gathers what it depends on. A task of type `cargo` runs `cargo <command> <args>`, and
   one of type `npm` runs `npm run <script>`. Without a `label`, such a task is named `cargo:
   <command>` or `npm: <script>`. A label of that form that no task names runs as such a task.
3. **Background.** A task with `isBackground` is ready once a line, its escapes of colour taken
   out, matches its problem matcher's `background.endsPattern`. Where it has none, it is ready at
   its first line, which is named. A task not ready within 2 minutes runs on, and the run goes
   on with a note. Its command names its label, and a Session of that command that runs already
   is reused, and counts as ready.
4. **Launch.** A configuration first runs its `preLaunchTask`. Then:
   - `lldb` with `cargo` runs `cargo` with its `args` and JSON messages, and runs the executable
     the build reports, filtered by `cargo.filter`. Several that pass the filter are refused, as
     CodeLLDB refuses them. With `program`, it runs that program.
   - `node-terminal` runs its `command`.
   - `chrome` and `msedge`, and their aliases `pwa-chrome` and `pwa-msedge`, open their `url` on
     the host.
   - Any other type runs its `preLaunchTask` alone, and names the type as not run.

   `args`, `cwd`, and `env` apply where the type has them. A `compounds` entry launches each of
   its configurations.
5. **Server ready.** Where `serverReadyAction.action` is `openExternally` or `debugWithChrome`,
   the first line that matches its `pattern` opens its `uriFormat` on the host. `%s` takes the
   pattern's first group. Without a `uriFormat`, a capture of digits alone opens
   `http://localhost:%s`, and any other capture opens as it stands. `startDebugging` is named as
   not run.
6. **Variables.** Brood substitutes these variables:
   - `${workspaceFolder}`, its alias `${workspaceRoot}`, and `${workspaceFolderBasename}`;
   - `${env:NAME}`, from the Workspace's environment;
   - `${input:id}`, from `inputs` of type `promptString` or `pickString`, asked of the user;
   - `${pathSeparator}` and its short form `${/}`.

   Any other variable is refused by name before anything runs. An unclosed `${`, one that no `}`
   closes, is refused by its text before anything runs, too.
7. **Commands and UI.** `brood task [<label>]` and `brood launch [<name>]` list what there is
   without an argument. With one, they run it attached, as `brood exec` does. A background task
   that is needed first runs detached. The web UI lists both in a tab `Run`, and runs one as a
   process Session it shows. A compound runs each configuration detached:
   - `brood launch` waits for each configuration's `serverReadyAction`;
   - the API answers once each configuration started, and waits for none;
   - each configuration opens its address on its own, once its output matches.

**Out of scope:**

- debugging: breakpoints, attach, and the debug adapters of extensions;
- problem matchers beyond `background.endsPattern`;
- `.code-workspace` files, and the tasks and launch keys of `settings.json`;
- other task types of extensions than `cargo` and `npm`.

## Latitude

The quoting of a `shell` task's `args` follows VS Code's for `bash`: an argument with a space that
is not quoted already is quoted, and any other goes as it is.

## Alternatives considered

- **Run VS Code's own task runner** — it lives in the editor, which Brood does not start.
- **Refuse an unclosed `${` when a run reaches its text** — an earlier reading did so. A dependency
  before that text had run by then; the maintainer chose to refuse it before anything runs.
- **Run `dependsOn` at once, as VS Code does** — two dependencies would ask their inputs at the
  same time, and a failure of one would leave the other running. A dependency that runs in the
  background is ready before the next starts, so a dev server still runs beside the program.
- **Forward a debug port to a VS Code on the host** — a debugger on the host needs the sources at
  the same paths, and the maintainer chose against it.
- **Refuse the aliases** — an earlier decision named a subset without them, though the code read
  them from the start; the design revision of 2026-12-08 found the gap. A launch file that runs in
  VS Code would be refused by Brood for a name VS Code reads alike.
- **`http://localhost:%s` for every capture without a `uriFormat`** — the earlier decision. It
  broke the URL of a pattern that captures a whole address, which VS Code opens as it stands.
- **Translate every task type of every extension** — each needs its extension's rules; `cargo`
  and `npm` cover the projects.

## Sources / Prior art

These are the documents as known; the links were not opened again for this record, but for the
source of VS Code's extension, which was read on 2026-12-30.

- VS Code, *Tasks* and *Variables reference* — <https://code.visualstudio.com/docs/editor/tasks>,
  <https://code.visualstudio.com/docs/editor/variables-reference>.
- VS Code, *Debugging*, `serverReadyAction` —
  <https://code.visualstudio.com/docs/editor/debugging>.
- VS Code, the extension `debug-server-ready`, `openExternalWithString` —
  <https://github.com/microsoft/vscode/blob/main/extensions/debug-server-ready/src/extension.ts>.
- CodeLLDB, *Cargo support* — <https://github.com/vadimcn/codelldb/blob/master/MANUAL.md>.

## Consequences

- Positive: a project starts in Brood as its maintainer starts it in VS Code.
- Positive: a dev server started first runs on as a Session, and its port is forwarded.
- Negative / trade-offs: a regular expression that Rust's `regex` crate does not read, such as
  one with a lookahead, is refused by name. The task then counts as ready at its first line.
- Negative / trade-offs: a configuration of Java, or of another debugger, runs its task alone.

## Enforcement

Unit tests of `brood-devcontainer` in `src/vscode.rs` read each part of the subset, substitute the
variables, and refuse an unknown one and an unclosed one. They read each alias:
`${workspaceRoot}`, `${/}`, `pwa-chrome`, and `pwa-msedge`. A unit test in `src/vars.rs` cuts a
text into its pieces, an unclosed `${` among them, and joins them to the text again. Tests of
`brood-api` in `src/run.rs` and `tests/api.rs` use a Brood Server of the test's own. They run a
task with its dependencies and a background task. They refuse an unknown and an unclosed variable
before a dependency runs. They launch a `node-terminal` and a `cargo` configuration, and open the
URL of `serverReadyAction`, with a `uriFormat` and without one. The unit tests in
`crates/brood-api/src/lines.rs` cut a process's output into the lines that
`background.endsPattern` and `serverReadyAction` match, a line split across chunks included.
Each cites this ADR with a `Verifies:` marker.

**Not mechanically decidable:** the tab `Run` of clause 7, checked by the review of each change
to the web UI.
