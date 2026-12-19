// The web UI of `brood serve`: one client of the API in docs/API.md, and of nothing else
// (API-ui-through-local-http-api). The page's own requests carry the token by the cookie the
// first page set.

import { Terminal } from "/vendor/xterm.mjs";
import { FitAddon } from "/vendor/addon-fit.mjs";
import { render as markdown } from "/markdown.js";
import { History, grouped, list as listConversations, title as titleOfConversation } from "/conversations.js";
import { hostSettings, onChange, settings } from "/settings.js";

const $ = (id) => document.getElementById(id);
const list = $("workspaces");
const connection = $("connection");
const pane = $("terminal");
const status = $("status");

const wsBase = `${location.protocol === "https:" ? "wss" : "ws"}://${location.host}`;
let workspaces = [];
let selected = null;
// The Workspace selected does not run: its details show, and its tabs stay locked.
let locked = false;
// What each running Workspace uses, by name, and the selected one's in full (API-workspace-usage).
let usage = {};
// The terminal on the page, and the process Session shown in the tab Run.
let session = null;
let processView = null;
// The containers Brood did not start, as their stream last told them; the id of the one shown in
// the middle, the socket of its logs, and when they were last asked for, so that a stream that
// fails is not asked again at once (API-foreign-containers-started-stopped-removed).
let containers = [];
let shownContainer = null;
let containerLogs = null;
let logsAsked = 0;
// The volumes and networks of the engine, as their streams last told them, and the one shown in
// the middle as `{ kind, name }` (API-volumes-networks-watched-read-only).
const engineObjects = { volumes: [], networks: [] };
let shownObject = null;

// The token leaves the address bar, so that it is not copied by accident. The browser's history
// may still hold the first address; the token is new at each start of `brood serve`.
if (location.search.includes("token=")) {
  history.replaceState(null, "", "/");
}

function element(tag, props = {}, ...children) {
  const node = document.createElement(tag);
  Object.assign(node, props);
  node.append(...children);
  return node;
}

// How many of a list run, as the head of a section and of a Compose project shows it.
function runningOf(items) {
  return items.length ? `${items.filter((x) => x.state === "running").length}/${items.length} running` : "";
}

// The list of Workspaces, kept live by the events stream.

function render() {
  // A start stands in the list by itself until the engine shows its Workspace.
  const alone = starts.filter((s) => s.state !== "done" && !workspaces.some((w) => startOf(w) === s));
  $("empty").hidden = workspaces.length + alone.length > 0;
  $("count-workspaces").textContent = runningOf(workspaces);
  list.replaceChildren(
    ...alone.map((s) => {
      const button = element("button", { type: "button" },
        element("div", { className: "name" },
          element("span", { textContent: s.label }),
          element("span", { className: `state ${s.state}`, textContent: startStates[s.state] })),
        element("div", { className: "source", textContent: s.source }));
      button.setAttribute("aria-current", String(s === shownStart));
      button.addEventListener("click", () => showStart(s));
      return element("li", {}, button);
    }),
    ...workspaces.map((w) => {
      const start = startOf(w);
      const open = start && start.state !== "done" ? start : null;
      const button = element(
        "button",
        { type: "button" },
        element("div", { className: "name" },
          element("span", { textContent: w.name }),
          open
            ? element("span", { className: `state ${open.state}`, textContent: startStates[open.state] })
            : element("span", { className: `state ${w.state}`, textContent: w.state })),
        element("div", { className: "source", textContent: w.source }),
        ...(w.state === "running" ? [element("div", {
          className: "usage",
          textContent: usage[w.name] ? usageLine(usage[w.name]) : "",
        })] : []),
      );
      button.setAttribute("aria-current", String(shownStart
        ? start === shownStart
        : w.name === selected?.name && !shownContainer && !shownObject));
      button.dataset.name = w.name;
      button.addEventListener("click", () => (open ? showStart(open) : select(w)));
      return element("li", {}, button);
    }),
  );
  renderDetails();
  renderStart();
  // A locked Workspace that runs again opens, while the user still looks at it, once its start
  // is through.
  const again = locked && !$("workspace").hidden && workspaces.find((w) => w.name === selected?.name);
  if (again && again.state === "running" && startOf(again)?.state !== "starting") select(again);
}

// The details column of the Workspace selected, as the events stream last told it.
function renderDetails() {
  const shown = Boolean(selected) && detailsWanted && !$("workspace").hidden;
  $("details").hidden = !shown;
  $("toggle-details").setAttribute("aria-pressed", String(shown));
  if (!selected) return;
  const w = workspaces.find((x) => x.name === selected.name) ?? selected;
  $("env-state").textContent = w.state === "running" ? "Running" : w.state;
  $("env-source").textContent = w.source;
  $("env-container").textContent = (w.container ?? "").slice(0, 12);
  $("env-container").title = w.container ?? "";
  showStorage($("workspace-storage"), w.container, storageUrl("workspaces", w.name));
  // Each forward: one served over TCP is a link to its address on the host, opened in a new tab
  // (API-daemon-holds-ports-both-ways §16).
  const forwards = (w.forwards ?? []).map((f) => {
    const served = !f.error && !f.toHost && f.host_port != null && f.protocol !== "udp";
    return element("li", {}, served
      ? element("a", {
        className: "forward",
        href: forwardUrl(f),
        target: "_blank",
        rel: "noopener noreferrer",
        textContent: forwardText(f),
      })
      : element("span", { className: f.error ? "forward error" : "forward", textContent: forwardText(f) }));
  });
  $("forwards").replaceChildren(...forwards);
  $("no-forwards").hidden = forwards.length > 0;
}

// Whether the user wants the details column, kept across visits to the page.
let detailsWanted = localStorage.getItem("brood.details") !== "hidden";

$("toggle-details").addEventListener("click", () => {
  detailsWanted = !detailsWanted;
  localStorage.setItem("brood.details", detailsWanted ? "shown" : "hidden");
  renderDetails();
  if (detailsWanted) loadSessions();
});

// The menu of the Workspace selected, placed below its button.
$("menu").addEventListener("beforetoggle", (event) => {
  if (event.newState !== "open") return;
  $("show-start").hidden = !startOf(selected);
  const listedAs = workspaces.find((w) => w.name === selected?.name);
  $("give-display").hidden = listedAs?.display ?? true;
  const runs = active(listedAs?.state);
  $("stop-workspace").hidden = !runs;
  $("start-workspace").hidden = !listedAs || runs;
  const at = $("menu-button").getBoundingClientRect();
  Object.assign($("menu").style, { position: "fixed", inset: "auto", left: `${at.left}px`, top: `${at.bottom + 4}px` });
});

// The middle shows one of these: the placeholder, the form that starts a Workspace, what a start
// reports, the Workspace, or a container, volume, or network Brood did not start.
function showMiddle(which) {
  $("placeholder").hidden = which !== "placeholder";
  $("new-workspace").hidden = which !== "new";
  $("starting").hidden = which !== "starting";
  if (which !== "starting") shownStart = null;
  $("workspace").hidden = which !== "workspace";
  $("container").hidden = which !== "container";
  $("object").hidden = which !== "object";
  if (which !== "container" && shownContainer) leaveContainer();
  if (which !== "object" && shownObject) {
    shownObject = null;
    renderObjects("volumes");
    renderObjects("networks");
  }
  $("new").setAttribute("aria-current", String(which === "new"));
}

// The menu at the foot of the sidebar opens above its button and closes with a choice.
$("app-menu").addEventListener("beforetoggle", (event) => {
  if (event.newState !== "open") return;
  const at = $("app-menu-button").getBoundingClientRect();
  Object.assign($("app-menu").style, {
    left: `${at.left}px`, bottom: `${innerHeight - at.top + 4}px`, width: `${at.width}px`,
  });
});
$("app-menu").addEventListener("click", (event) => {
  if (event.target.closest("button")) $("app-menu").hidePopover();
});

$("new").addEventListener("click", () => {
  showMiddle("new");
  render();
  $("clone-from").focus();
});

// The badge of the connection to brood serve: its `state` gives the color, `good`, `waiting`, or
// `bad`, and `why` its tooltip.
function showConnection(state, text, why = "") {
  connection.dataset.state = state;
  // Written only when it changes, since a screen reader says it each time.
  if (connection.textContent !== text) connection.textContent = text;
  connection.title = why;
}

function watch() {
  let opened = false;
  const socket = new WebSocket(`${wsBase}/api/v1/events`);
  socket.addEventListener("open", () => {
    opened = true;
    showConnection("good", "live");
  });
  socket.addEventListener("message", (event) => {
    const message = JSON.parse(event.data);
    if (message.workspaces) {
      showConnection("good", "live");
      workspaces = message.workspaces;
      render();
      openStarted();
    } else if (message.error) {
      showConnection("bad", "engine error", message.error);
    }
  });
  socket.addEventListener("close", () => {
    // One that broke is tried again; one that did not even open found no server.
    if (opened) showConnection("waiting", "reconnecting");
    else showConnection("bad", "offline", "brood serve does not answer. After a restart, open the address it prints: its token is new.");
    setTimeout(watch, 2000);
  });
}

// The starts this page asked for, several at once where the user likes. Each shows its phases as
// they begin at its own place in the list of Workspaces, and the form only begins it. A start runs
// to its end without the page, so one that the page forgot by a reload still ends as a Workspace.

const phaseNames = {
  cloning: "Cloning",
  "reading-definition": "Reading the definition",
  pulling: "Pulling the image",
  building: "Building the image",
  "fetching-feature": "Fetching the Feature",
  "installing-feature": "Installing the Features",
  "not-applied": "Not applied",
  "host-network": "On the host's network",
  "host-requirements": "Less than hostRequirements asks",
  "logins-withheld": "Without a login",
  "logins-trusted": "With a trusted source's logins",
  "logins-replaced": "With the profile's login",
  "logins-missing": "Sign in",
  "selinux-off": "Without SELinux separation",
  "running-command": "Running",
  creating: "Creating the container",
  starting: "Starting the container",
  "giving-clone": "Giving the clone to its user",
  placing: "Placing the Brood Server",
  "loading-claude": "Loading Claude Code on the host",
  "installing-claude": "Installing Claude Code",
};

const startStates = { starting: "starting", failed: "start failed", done: "started" };

// Each start: its request, the folder or URL its Workspace will name as its source, its state, the
// Workspace's name once it runs, and the list of its phases, which fills while it is not shown.
const starts = [];
// What Brood says where it refuses a Definition that reaches a login its Workspace does not get.
const loginsRefused = "names the logins it gets";
// The start the middle shows.
let shownStart = null;

// The start of a Workspace: by its name once the start told it, by its source until then.
function startOf(workspace) {
  return starts.find((s) => (s.name ? s.name === workspace.name : s.source === workspace.source));
}

function forgetStart(start) {
  const at = starts.indexOf(start);
  if (at >= 0) starts.splice(at, 1);
}

function begin(request, source) {
  const earlier = starts.find((s) => s.source === source);
  if (earlier?.state === "starting") return showStart(earlier);
  if (earlier) forgetStart(earlier);
  const start = {
    request,
    source,
    label: source.split(/[/:]/).pop().replace(/\.git$/, "") || source,
    state: "starting",
    name: null,
    // Whether it was refused for want of the host's logins.
    wantsLogins: false,
    // Whether its Workspace opens by itself once it runs, while the user still looks at the start.
    follow: true,
    log: element("ol", { className: "phases" }),
  };
  starts.push(start);
  const note = (text, className = "") => start.log.append(element("li", { className, textContent: text }));
  const end = (state) => {
    start.state = state;
    render();
    openStarted();
  };
  const socket = new WebSocket(`${wsBase}/api/v1/start`);
  socket.addEventListener("open", () => socket.send(JSON.stringify(request)));
  socket.addEventListener("message", (event) => {
    const message = JSON.parse(event.data);
    // The newest line stays in sight, unless the user scrolled up.
    const view = $("start-log");
    const atEnd = view.scrollHeight - view.scrollTop - view.clientHeight < 40;
    if (message.phase === "output") {
      // A command's output, as it comes, in one block below its phase.
      let block = start.log.lastElementChild;
      if (!block || block.tagName !== "PRE") {
        block = element("pre", { className: "output" });
        start.log.append(block);
      }
      const blockAtEnd = block.scrollHeight - block.scrollTop - block.clientHeight < 40;
      block.append(message.detail ?? "");
      if (blockAtEnd) block.scrollTop = block.scrollHeight;
    } else if (message.phase) {
      const text = phaseNames[message.phase] ?? message.phase;
      note(message.detail ? `${text} · ${message.detail}` : text);
    } else if (message.done) {
      start.name = message.done.name;
      // Its container stood still before this start, so that a terminal from then is gone. One
      // opened while the start went on runs, and stays.
      if (message.done.outcome !== "running" && selected?.name === start.name && !session?.runs()) {
        drafts[selected.name] = $("prompt-text").value;
        const looked = !$("workspace").hidden;
        const workspace = { ...selected, state: "running" };
        closeTabs();
        selected = null;
        // In view, it opens anew at once; otherwise once the user selects it.
        if (looked) select(workspace);
      }
      note(`${start.name} is ${message.done.outcome === "running" ? "running already" : "running"}`);
      end("done");
    } else if (message.error) {
      note(message.error, "error");
      start.wantsLogins = message.error.includes(loginsRefused);
      end("failed");
    }
    if (start === shownStart && atEnd) view.scrollTop = view.scrollHeight;
  });
  socket.addEventListener("close", () => {
    if (start.state !== "starting") return;
    note("the connection to the start broke; it may still run to its end", "error");
    end("failed");
  });
  showStart(start);
}

function showStart(start) {
  showMiddle("starting");
  shownStart = start;
  $("start-log").replaceChildren(start.log);
  render();
  // Each block of output lost its place while it was not shown.
  for (const view of [...start.log.querySelectorAll(".output"), $("start-log")]) view.scrollTop = view.scrollHeight;
}

// The head and the buttons of the start shown.
function renderStart() {
  const start = shownStart;
  if (!start) return;
  $("start-title").textContent = start.name ?? start.label;
  $("start-state").textContent = startStates[start.state];
  $("start-state").className = `state ${start.state}`;
  $("start-source").textContent = start.source;
  $("start-open").hidden = start.state === "starting"
    || !workspaces.some((w) => startOf(w) === start);
  $("start-again").hidden = $("start-dismiss").hidden = start.state !== "failed";
  $("start-with-logins").hidden = !start.wantsLogins;
}

// The Workspace of the start shown opens once the list shows it running.
function openStarted() {
  if (shownStart?.state !== "done" || !shownStart.follow) return;
  const workspace = workspaces.find((w) => w.name === shownStart.name && w.state === "running");
  if (workspace) select(workspace);
}

$("start-open").addEventListener("click", () => {
  const workspace = workspaces.find((w) => startOf(w) === shownStart);
  if (workspace) select(workspace);
});
$("start-again").addEventListener("click", () => begin(shownStart.request, shownStart.source));
// A login is given only where the user asks for it (SEC-engine-socket-left-out §2), so it asks first.
$("start-with-logins").addEventListener("click", () => {
  const { request, source } = shownStart;
  if (!confirm(`Start ${source} with the host's own logins?\n\n`
    + "Every process in the Workspace can then use your logins of Claude Code and gh, and change what "
    + "lies beside them, such as settings and transcripts. The same holds for the folder the log names. "
    + "Read its devcontainer.json first, and go on only where you trust the repository.")) return;
  begin({ ...request, logins: "host" }, source);
});
$("start-dismiss").addEventListener("click", () => {
  const workspace = workspaces.find((w) => startOf(w) === shownStart);
  forgetStart(shownStart);
  if (workspace) {
    select(workspace);
    return;
  }
  showMiddle("placeholder");
  $("placeholder").textContent = "Select a Workspace.";
  render();
});
$("show-start").addEventListener("click", () => {
  $("menu").hidePopover();
  const start = selected && startOf(selected);
  if (!start) return;
  start.follow = false;
  showStart(start);
});

// Says what a start does with the two fields as they are: a Git URL is cloned, into the folder
// where one is given and into Brood's volume otherwise; a folder alone is the project itself.
function showStartHint() {
  const from = $("clone-from");
  const url = from.value.trim();
  const folder = $("folder");
  const path = folder.value.trim();
  $("folder-label").textContent = url ? "Clone into (optional)" : "Project folder";
  folder.placeholder = url ? "/home/me/src" : "/home/me/src/app";
  folder.required = !url;
  // What holds without a choice: a Git URL gets a login only from a trusted source.
  const logins = hostSettings["logins.default"]?.value ?? "host";
  $("logins-default").textContent = url ? "As usual: what a trusted source gives, else none"
    : `As the settings say: ${{ host: "the host's own", none: "none" }[logins] ?? `profile ${logins}`}`;
  from.setCustomValidity(/^[/~.]/.test(url) ? "Give a Git URL here, and a folder below." : "");
  folder.setCustomValidity(path && !path.startsWith("/") ? "Give the folder's absolute path on the host." : "");
  $("start-hint").textContent = !url ? "Starts the project in this folder."
    : path ? "Clones the repository into a subfolder of this folder, and starts it."
      : "Clones the repository into Brood's volume dc-projects, and starts it.";
}

// The dialog that chooses the folder of a start among the host's folders
// (API-host-folders-listed-by-name).

// The folder the dialog lists, and the number of its last request: a slow answer that another
// request overtook is dropped.
let chooserAt = null;
let chooserAsked = 0;

// Lists the folder `path`, or the home where it is null. Answers false where it could not, and the
// dialog stays at the folder it lists, with the error. A request another overtook answers true.
async function listFolders(path) {
  const asked = ++chooserAsked;
  const note = $("chooser-note");
  note.textContent = "Reading…";
  let answer;
  try {
    const response = await fetch(`/api/v1/host/folders${path ? `?path=${encodeURIComponent(path)}` : ""}`);
    answer = await response.json();
    if (!response.ok) throw new Error(answer.error);
  } catch (e) {
    if (asked !== chooserAsked) return true;
    note.textContent = e.message;
    return false;
  }
  if (asked !== chooserAsked) return true;
  chooserAt = answer.path;
  $("chooser-choose").disabled = false;
  const step = (text, to) => {
    const button = element("button", { type: "button", textContent: text });
    button.addEventListener("click", () => listFolders(to));
    return button;
  };
  const parts = answer.path.split("/").filter(Boolean);
  $("chooser-crumbs").replaceChildren(
    step("/", "/"), ...parts.map((part, i) => step(part, `/${parts.slice(0, i + 1).join("/")}`)));
  const inside = answer.path === "/" ? "/" : `${answer.path}/`;
  const shown = answer.folders.filter((name) => !name.startsWith("."));
  const list = $("chooser-folders");
  list.replaceChildren(
    ...(answer.parent ? [element("li", {}, step("..", answer.parent))] : []),
    ...shown.map((name) => element("li", {}, step(`${name}/`, inside + name))));
  list.scrollTop = 0;
  const hidden = answer.folders.length - shown.length;
  note.textContent = [
    shown.length ? "" : "No folder in here.",
    hidden ? `${hidden} hidden ${hidden === 1 ? "folder is" : "folders are"} left out; type the path to use one.` : "",
  ].filter(Boolean).join(" ");
  // The first folder has the focus, not the way up.
  (list.children[answer.parent ? 1 : 0]?.firstChild ?? $("chooser-choose")).focus();
  return true;
}

$("choose-folder").addEventListener("click", async () => {
  $("chooser-title").textContent = $("clone-from").value.trim() ? "Clone into a folder" : "Open a project folder";
  $("chooser-crumbs").replaceChildren();
  $("chooser-folders").replaceChildren();
  $("chooser-choose").disabled = true;
  chooserAt = null;
  $("folder-chooser").showModal();
  // It opens at the folder typed, or at the home where that cannot be listed.
  const typed = $("folder").value.trim();
  if (typed && await listFolders(typed)) return;
  if ($("folder-chooser").open) listFolders(null);
});

$("chooser-cancel").addEventListener("click", () => $("folder-chooser").close());
$("chooser-choose").addEventListener("click", () => {
  $("folder").value = chooserAt;
  showStartHint();
  $("folder-chooser").close();
});

// A Git URL fills in the folder the settings clone into, once for each start. As long as the field
// holds what was filled in, the start names no folder and the settings decide; emptied, it names the
// volume.
let filledIn = "";
function fillIn() {
  const folder = $("folder");
  const kept = hostSettings["start.cloneInto"]?.value ?? "";
  if (!$("clone-from").value.trim()) {
    if (filledIn && folder.value === filledIn) folder.value = "";
    filledIn = "";
  } else if (filledIn ? folder.value === filledIn : !folder.value) {
    // Still as filled in, or not filled in yet: the folder the settings name now.
    folder.value = filledIn = kept;
  }
  showStartHint();
}
$("clone-from").addEventListener("input", fillIn);
$("folder").addEventListener("input", showStartHint);
onChange(fillIn);
showStartHint();

$("start").addEventListener("submit", (event) => {
  event.preventDefault();
  const url = $("clone-from").value.trim();
  const folder = $("folder").value.trim();
  const request = {
    source: url || folder,
    into: url && folder !== filledIn ? folder : null,
    logins: $("logins").value || null,
    display: $("display").checked,
  };
  // As the Workspace will name its source: a clone in a host folder names its folder there.
  const path = folder.replace(/(.)\/+$/, "$1");
  const source = url && path ? `${path}/${url.replace(/\/+$/, "").split(/[/:]/).pop().replace(/\.git$/, "")}` : url || path;
  $("clone-from").value = "";
  $("folder").value = "";
  fillIn();
  begin(request, source);
});

// The selected Workspace and its tabs.

// Whether a container in `state` can be stopped; any other can be started.
function active(state) {
  return ["running", "paused", "restarting"].includes(state);
}

// Closes the terminal and the process the tabs show; both Sessions run on.
function closeTabs() {
  session?.close();
  session = null;
  processView?.close();
  processView = null;
}

function select(workspace) {
  const stopped = workspace.state !== "running";
  // One that stopped while it was open keeps what its tabs show.
  if (stopped && still(workspace) && !$("workspace").hidden) return;
  // What one that stopped ran is gone, so that it opens with a new shell.
  if (stopped || !still(workspace)) {
    // Each Workspace keeps the prompt not yet sent.
    if (selected) drafts[selected.name] = $("prompt-text").value;
    $("prompt-text").value = drafts[workspace.name] ?? "";
    closeTabs();
    closePreview();
    $("process-out").replaceChildren();
    $("process-status").textContent = "";
    $("run-title").textContent = "";
    $("run-out").textContent = "";
    $("run-display").hidden = true;
    runnables = [];
    listed = [];
    listedOf = null;
    $("content").textContent = "";
    $("entries").replaceChildren();
    $("crumbs").replaceChildren();
    $("session-list").replaceChildren();
    $("no-sessions").textContent = "";
    sessionsShown = "";
    showUsageDetail(null);
  }
  selected = workspace;
  locked = stopped;
  renderRuns();
  $("workspace").classList.toggle("locked", locked);
  $("locked-note").hidden = !locked;
  for (const tab of document.querySelectorAll('[role="tab"]')) tab.disabled = locked;
  showMiddle("workspace");
  render();
  $("title").textContent = workspace.name;
  status.textContent = workspace.source;
  if (locked) {
    $("locked-text").textContent = {
      paused: `${workspace.name} is paused; stop it in the menu beside its name, then start it again.`,
      restarting: `${workspace.name} is restarting; it opens once it runs.`,
    }[workspace.state] ?? `${workspace.name} is ${workspace.state}; start it again to open it.`;
    $("locked-start").hidden = active(workspace.state);
    return;
  }
  showRemote();
  loadSessions();
  renderChat();
  lookAtConversation();
  fitPrompt();
  // The shell this page opened here before, one that runs without a client, or a new one. One a
  // client writes to is opened from the column of Sessions, so that the page takes over no
  // client's Session unasked.
  if (!session) openShell();
  if (current() === "files") browse(null);
  if (current() === "run") loadRunnables();
}

function current() {
  return document.querySelector('[role="tab"][aria-selected="true"]').dataset.tab;
}

for (const tab of document.querySelectorAll('[role="tab"]')) {
  tab.addEventListener("click", () => {
    for (const other of document.querySelectorAll('[role="tab"]')) {
      other.setAttribute("aria-selected", String(other === tab));
      $(`tab-${other.dataset.tab}`).hidden = other !== tab;
    }
    if (tab.dataset.tab === "files" && !$("entries").childElementCount) browse(null);
    if (tab.dataset.tab === "run") loadRunnables();
    // A hidden tab has no height: the chat scrolls to its newest message, and the prompt takes the
    // height of its text, when the tab opens.
    if (tab.dataset.tab === "claude") {
      fitPrompt();
      $("chat").scrollTop = $("chat").scrollHeight;
      lookAtConversation();
    }
  });
}

$("open-shell").addEventListener("click", () => openShell());
$("new-shell").addEventListener("click", () => openTerminal({}));

// The shell this page opened or went back to, by Workspace: its id and its start, since the ids
// begin again with the Brood Server. It outlives a reload of the page.
const own = JSON.parse(sessionStorage.getItem("brood.own") ?? "{}");
let asked = 0;

function saveOwn() {
  sessionStorage.setItem("brood.own", JSON.stringify(own));
}

function forgetOwn(workspace, id) {
  if (own[workspace.name]?.id === id) delete own[workspace.name];
  saveOwn();
}

async function rememberOwn(workspace, id) {
  const info = (await fetchSessions(workspace).catch(() => [])).find((s) => s.id === id && !s.exit);
  if (!info) return;
  own[workspace.name] = { id, started: info.started };
  saveOwn();
}

// The page's own Session `kept` among `sessions`, where it still runs.
function ownAmong(sessions, kept) {
  return sessions?.find((s) => s.id === kept?.id && s.started === kept.started && !s.exit);
}

// The login shell among `sessions` to go back to: the page's own, `kept`, else the youngest, else
// none. One that a client writes to is none to go back to, also the page's own.
function shellToResume(sessions, kept) {
  const mine = ownAmong(sessions, kept);
  if (mine && !mine.attached) return mine;
  return sessions
    .filter((s) => s.kind === "terminal" && !s.command.length && !s.exit && !s.attached)
    .sort((a, b) => b.started - a.started || b.id - a.id)[0] ?? null;
}

// Goes back to a shell that runs in the Workspace, and starts one where there is none, so that a
// new `brood serve` leaves no Session behind.
async function openShell() {
  const workspace = selected;
  // The last choice counts, so that one still looked up opens no more.
  const ask = ++asked;
  if (session?.own && session.runs()) return session.focus();
  const kept = own[workspace.name];
  let sessions;
  // The socket this page just closed, or had before a reload, may count as a client a moment longer.
  // One that writes on after a second is another client's.
  for (let tries = 0; tries < 5; tries++) {
    if (tries) await new Promise((resolve) => setTimeout(resolve, 250));
    sessions = await fetchSessions(workspace).catch(() => null);
    if (ask !== asked || !still(workspace)) return;
    if (!ownAmong(sessions, kept)?.attached) break;
  }
  // A new Session now would leave one behind that may well run.
  if (!sessions) {
    status.textContent = "the Sessions could not be listed; open it again";
    return;
  }
  const found = shellToResume(sessions, kept);
  if (found) {
    own[workspace.name] = { id: found.id, started: found.started };
    saveOwn();
  }
  openTerminal({ session: found?.id ?? null });
}

// The terminal's colors, which follow the page's theme: text and background come from the style
// sheet, the 16 named colors stand readable on them.
const darkScheme = matchMedia("(prefers-color-scheme: dark)");
const namedColors = {
  light: {
    black: "#1f1f1e", red: "#b3261e", green: "#2a7a4b", yellow: "#8a5a00",
    blue: "#2459b8", magenta: "#8a3aa8", cyan: "#1f6f78", white: "#73726c",
    brightBlack: "#5f5e59", brightRed: "#c9372c", brightGreen: "#2e8b57", brightYellow: "#9a6700",
    brightBlue: "#3b78d8", brightMagenta: "#a44cc4", brightCyan: "#25808a", brightWhite: "#3a3a37",
  },
  dark: {
    black: "#6b6a65", red: "#f2827a", green: "#5fbf86", yellow: "#e3b341",
    blue: "#6f9ff0", magenta: "#c792ea", cyan: "#6cc5cf", white: "#d5d4ce",
    brightBlack: "#8a8983", brightRed: "#ff9e96", brightGreen: "#7ed6a2", brightYellow: "#f0c862",
    brightBlue: "#92b8f7", brightMagenta: "#d9b0f3", brightCyan: "#8fdae2", brightWhite: "#ffffff",
  },
};

function terminalColors() {
  const dark = settings.theme === "dark" || (settings.theme === "system" && darkScheme.matches);
  const { color, backgroundColor } = getComputedStyle(pane);
  return {
    theme: {
      ...namedColors[dark ? "dark" : "light"],
      foreground: color, background: backgroundColor, cursor: color, cursorAccent: backgroundColor,
      selectionBackground: dark ? "#4a5a78" : "#bcd3f7",
    },
    // A program that takes the background for dark writes in pale colors: on the light one each is
    // darkened until it reads.
    minimumContrastRatio: dark ? 1 : 4.5,
  };
}

// A terminal: a new login shell, or a terminal Session that runs, `isOwn` where it is the page's own
// shell. Closing it, or the page, detaches; the Session runs on.
function openTerminal({ session: attach = null, watch = false, isOwn = true } = {}) {
  const workspace = selected;
  asked++;
  session?.close();
  pane.replaceChildren();
  const what = attach ? `${watch ? "watching " : ""}Session ${attach}` : "shell";
  status.textContent = `${what} · connecting`;

  const terminal = new Terminal({ cursorBlink: settings.terminalBlink, fontSize: settings.terminalSize, ...terminalColors() });
  const fit = new FitAddon();
  terminal.loadAddon(fit);
  terminal.open(pane);
  fit.fit();

  const url = `${wsBase}/api/v1/workspaces/${encodeURIComponent(workspace.name)}/terminal`
    + `?rows=${terminal.rows}&cols=${terminal.cols}`
    + `${attach ? `&session=${attach}` : ""}${watch ? "&watch=true" : ""}`;
  let id = attach;
  const socket = new WebSocket(url);
  socket.binaryType = "arraybuffer";
  let ended = false;
  const encoder = new TextEncoder();
  const observer = new ResizeObserver(() => fit.fit());
  observer.observe(pane);

  socket.addEventListener("open", () => {
    terminal.focus();
  });
  socket.addEventListener("message", (event) => {
    if (typeof event.data !== "string") {
      terminal.write(new Uint8Array(event.data));
      return;
    }
    const message = JSON.parse(event.data);
    if (message.session !== undefined) {
      id = message.session;
      if (!attach) rememberOwn(workspace, id);
      status.textContent = `${what === `Session ${id}` ? what : `${what}, Session ${id}`} · ${workspace.source}`;
      return;
    }
    ended = true;
    if (!watch) forgetOwn(workspace, id);
    if (message.exit) {
      const how = message.exit.signal ? `signal ${message.exit.signal}` : `status ${message.exit.code}`;
      status.textContent = `${what} ended with ${how}`;
    } else if (message.taken_over) {
      status.textContent = `another client took Session ${id} over; it runs on there`;
    } else if (message.error) {
      status.textContent = message.error;
    }
  });
  socket.addEventListener("close", () => {
    observer.disconnect();
    // A socket refused before it opened, or one that broke, says nothing else.
    if (!ended && selected?.name === workspace.name) {
      status.textContent = "the terminal closed; open it again";
    }
  });
  terminal.onData((data) => {
    if (!watch && socket.readyState === WebSocket.OPEN) socket.send(encoder.encode(data));
  });
  // Mouse reports of the X10 kind come as bytes, one character each.
  terminal.onBinary((data) => {
    if (!watch && socket.readyState === WebSocket.OPEN) {
      socket.send(Uint8Array.from(data, (c) => c.charCodeAt(0) & 0xff));
    }
  });
  terminal.onResize(({ rows, cols }) => {
    if (!watch && socket.readyState === WebSocket.OPEN) socket.send(JSON.stringify({ resize: { rows, cols } }));
  });
  session = {
    own: isOwn && !watch,
    runs: () => !ended && socket.readyState <= WebSocket.OPEN,
    focus: () => terminal.focus(),
    restyle() {
      terminal.options.cursorBlink = settings.terminalBlink;
      terminal.options.fontSize = settings.terminalSize;
      Object.assign(terminal.options, terminalColors());
      fit.fit();
    },
    close() {
      ended = true;
      observer.disconnect();
      socket.close();
      terminal.dispose();
    },
  };
}

onChange(() => session?.restyle());
darkScheme.addEventListener("change", () => session?.restyle());

// Whether `workspace` is still the one selected, so that a late answer writes nowhere else.
function still(workspace) {
  return selected?.name === workspace.name;
}

// Claude Code as a chat: each prompt runs it headless and is read as it comes, and each next prompt
// resumes the conversation by the id the last answer gave. The browser keeps each Workspace's
// chat, its last 100 messages, so that a reload or a switch shows it again.

const chats = {};
// The prompt that Claude Code works on now or that waits for it, by Workspace name. Each is a turn
// of its own, which a process of an earlier one, still running, leaves alone.
const pending = new Map();
// What Claude Code does for the prompt pending, in a line, by Workspace name.
const doing = {};
// The end of the last turn of each chat, whose process may run on after its answer, as for a
// suggestion.
const turns = new WeakMap();
// The next prompt Claude Code suggests, by Workspace name.
const suggested = {};
// The Workspaces whose Claude Code knows no `--prompt-suggestions`.
const withoutSuggestions = new Set();
// The prompt typed but not sent, by Workspace name.
const drafts = {};
// The files attached to the next prompt, by Workspace name: each with its `name`, its `state`
// (`uploading`, `done`, or `failed`), and its `path` in the Workspace or its `error`.
const attached = {};

function chatKey(name) {
  return `brood.chat.${name}`;
}

function chatOf(name) {
  if (!chats[name]) {
    let kept = null;
    try {
      kept = JSON.parse(localStorage.getItem(chatKey(name)));
    } catch {
      kept = null;
    }
    chats[name] = kept?.messages ? kept : { conversation: null, messages: [] };
  }
  return chats[name];
}

function saveChat(name, chat) {
  if (chats[name] !== chat) return;
  chat.messages = chat.messages.slice(-100);
  try {
    localStorage.setItem(chatKey(name), JSON.stringify(chat));
  } catch {
    // A full storage keeps the chat on the page alone.
  }
}

// A chat begins with the mode that accepts edits, since a prompt cannot ask and Claude Code's own
// default denies each one.
const presetMode = "acceptEdits";

// What each prompt hands Claude Code besides the conversation, by Workspace: `model`, `effort`,
// and the permission `mode`; empty for Claude Code's own default. The chat keeps them.
function optionsOf(chat) {
  chat.options ??= { model: "", effort: "", mode: presetMode };
  return chat.options;
}

// `claude-opus-5-5` as "Opus 5.5"; any other name as it is.
function modelName(id) {
  const [, family, major, minor] = /^claude-([a-z]+)-(\d+)(?:-(\d{1,2}))?(?!\d)/.exec(id) ?? [];
  if (!family) return id;
  return `${family[0].toUpperCase()}${family.slice(1)} ${major}${minor ? `.${minor}` : ""}`;
}

// What the menus offer, each value with its name. `/model` takes any other model as well.
const offered = {
  model: ["claude-opus-5-5", "claude-fable-5-2", "claude-sonnet-5-5", "claude-haiku-5-5"].map((id) => [id, modelName(id)]),
  effort: [["low", "Low"], ["medium", "Medium"], ["high", "High"], ["xhigh", "Extra high"], ["max", "Max"]],
  mode: [["acceptEdits", "Accept edits"], ["plan", "Plan"], ["auto", "Auto"], ["dontAsk", "Don't ask"],
    ["bypassPermissions", "Bypass permissions"]],
};

function nameOf(key, value) {
  const known = offered[key].find(([v]) => v === value)?.[1] ?? (key === "model" ? modelName(value) : value);
  return known[0].toUpperCase() + known.slice(1);
}

// The buttons under the prompt show what is chosen. The default model shows the one Claude Code
// picked last; the default effort shows nothing.
function showOptions(chat) {
  const { model, effort, mode } = optionsOf(chat);
  const shown = model || chat.model;
  $("chat-model").replaceChildren(shown ? nameOf("model", shown) : "Default model",
    ...(effort ? [element("span", { className: "effort", textContent: nameOf("effort", effort) })] : []));
  $("chat-mode").textContent = mode ? nameOf("mode", mode) : "Default mode";
  // The style sheet marks the modes that ask for nothing.
  $("chat-mode").dataset.mode = mode;
}

function setOption(key, value) {
  if (!selected) return;
  const chat = chatOf(selected.name);
  optionsOf(chat)[key] = value;
  saveChat(selected.name, chat);
  showOptions(chat);
}

// The modes Shift+Tab goes through, in Claude Code's order; from any other it goes to the first.
// The ones that ask least, `dontAsk` and `bypassPermissions`, are only chosen by name.
const cycledModes = ["", "acceptEdits", "plan", "auto"];

function cycleMode() {
  if (!selected) return;
  const { mode } = optionsOf(chatOf(selected.name));
  setOption("mode", cycledModes[(cycledModes.indexOf(mode) + 1) % cycledModes.length]);
}

// The menus of model, effort, and mode. The effort's opens beside its entry in the model's.

function icon(path, className = "") {
  const holder = element("span");
  holder.innerHTML = `<svg viewBox="0 0 16 16" class="${className}" aria-hidden="true">${path}</svg>`;
  return holder.firstChild;
}

// The entries of one option: each value, the one chosen with a check, the others with the digit
// that chooses them, and last the default.
function choicesOf(key, menu) {
  const chat = chatOf(selected.name);
  const value = optionsOf(chat)[key];
  const entries = [...offered[key]];
  // One given by its command, such as another model.
  if (value && !entries.some(([v]) => v === value)) entries.push([value, nameOf(key, value)]);
  entries.push(["", key === "model" && chat.model ? `Default (${nameOf("model", chat.model)})` : "Default"]);
  return entries.map(([v, name], i) => {
    const chosen = v === value;
    const entry = element("button", { type: "button", role: "menuitemradio", ariaChecked: String(chosen) },
      element("span", { className: "label", textContent: name }),
      chosen ? icon('<path d="M3 8.5l3.5 3.5L13 4.5"/>', "tick")
        : element("span", { className: "aside", textContent: String(i + 1) }));
    entry.dataset.digit = i + 1;
    entry.addEventListener("click", () => {
      setOption(key, v);
      menu.hidePopover();
      $("prompt-text").focus();
    });
    return entry;
  });
}

function entriesOf(menu) {
  return [...menu.children].filter((node) => node.matches("button"));
}

function focusChosen(menu) {
  (entriesOf(menu).find((b) => b.ariaChecked === "true") ?? entriesOf(menu)[0]).focus();
}

// The arrows move in a menu and a digit chooses; Escape closes it by itself, and Tab leaves it.
function menuKeys(menu, event) {
  if (event.key === "Tab") {
    (menu.parentElement.closest("[popover]") ?? menu).hidePopover();
    return;
  }
  const entries = entriesOf(menu);
  const at = entries.indexOf(document.activeElement);
  const to = { ArrowDown: at + 1, ArrowUp: at < 0 ? -1 : at - 1, Home: 0, End: -1 }[event.key];
  if (to !== undefined) entries.at(to % entries.length).focus();
  else if (/^[1-9]$/.test(event.key)) entries.find((b) => b.dataset.digit === event.key)?.click();
  else return;
  event.preventDefault();
}

function effortEntry() {
  const effort = optionsOf(chatOf(selected.name)).effort;
  const sub = element("div", { id: "effort-menu", className: "choices", role: "menu", ariaLabel: "Effort", popover: "auto" });
  const row = element("button", { type: "button", id: "effort-entry", role: "menuitem", ariaHasPopup: "menu", ariaExpanded: "false" },
    element("span", { className: "label", textContent: "Effort" }),
    element("span", { className: "aside", textContent: effort ? nameOf("effort", effort) : "Default" }),
    icon('<path d="M6 3.5 10.5 8 6 12.5"/>'));
  sub.append(...choicesOf("effort", $("model-menu")));
  const open = (focus) => {
    sub.togglePopover(true);
    const at = row.getBoundingClientRect();
    // At the right of its entry, or at the left where the window ends.
    const left = at.right + 4 + sub.offsetWidth <= innerWidth ? at.right + 4 : Math.max(4, at.left - sub.offsetWidth - 4);
    Object.assign(sub.style, { left: `${left}px`, bottom: `${Math.max(4, innerHeight - at.bottom - 6)}px` });
    if (focus) focusChosen(sub);
  };
  sub.addEventListener("toggle", (event) => { row.ariaExpanded = String(event.newState === "open"); });
  sub.addEventListener("keydown", (event) => {
    event.stopPropagation();
    if (event.key === "ArrowLeft") {
      event.preventDefault();
      sub.hidePopover();
      row.focus();
    } else {
      menuKeys(sub, event);
    }
  });
  row.addEventListener("mouseenter", () => open(false));
  row.addEventListener("click", () => open(true));
  row.addEventListener("keydown", (event) => {
    if (event.key !== "ArrowRight") return;
    event.preventDefault();
    open(true);
  });
  return [row, sub];
}

for (const key of ["model", "mode"]) {
  const menu = $(`${key}-menu`);
  const button = $(`chat-${key}`);
  menu.addEventListener("beforetoggle", (event) => {
    if (event.target !== menu) return;
    button.classList.toggle("open", event.newState === "open");
    if (event.newState !== "open" || !selected) return;
    menu.replaceChildren(...choicesOf(key, menu),
      ...(key === "model" ? [element("hr"), ...effortEntry()] : []));
    const at = button.getBoundingClientRect();
    Object.assign(menu.style, { right: `${innerWidth - at.right}px`, bottom: `${innerHeight - at.top + 6}px` });
  });
  menu.addEventListener("toggle", (event) => {
    if (event.target === menu && event.newState === "open" && !menu.contains(document.activeElement)) focusChosen(menu);
  });
  menu.addEventListener("keydown", (event) => menuKeys(menu, event));
  // The pointer marks as the arrows do, and leaves the effort's menu.
  menu.addEventListener("mouseover", (event) => {
    const entry = event.target.closest("button");
    if (!entry) return;
    entry.focus();
    if (entry.parentElement === menu && entry.id !== "effort-entry") $("effort-menu")?.togglePopover(false);
  });
}

// Opens the menu that holds an option, for its command without a value.
function openChoices(key) {
  $(key === "mode" ? "mode-menu" : "model-menu").togglePopover(true);
  if (key === "effort") $("effort-entry").click();
}

function argsOf(chat) {
  const { model, effort, mode } = optionsOf(chat);
  return [
    ...(model ? ["--model", model] : []),
    ...(effort ? ["--effort", effort] : []),
    ...(mode ? ["--permission-mode", mode] : []),
  ];
}

function renderChat() {
  if (!selected) return;
  const name = selected.name;
  const chat = chatOf(name);
  showOptions(chat);
  showSuggestion();
  renderAttachments();
  const nodes = chat.messages.map((m) => {
    if (m.role === "user") {
      const parts = [element("div", { className: "bubble", textContent: m.text })];
      if (m.files?.length) {
        parts.push(element("ul", { className: "files" },
          ...m.files.map((f) => element("li", { textContent: f, title: f }))));
      }
      return element("div", { className: "message user" }, ...parts);
    }
    const body = element("div", { className: "markdown" });
    body.append(markdown(m.text));
    const parts = [body];
    if (m.meta) parts.push(element("div", { className: "meta", textContent: m.meta }));
    if (m.stderr) {
      parts.push(element("details", { className: "stderr" },
        element("summary", { textContent: "What Claude Code printed to stderr" }),
        element("pre", { textContent: m.stderr })));
    }
    return element("div", { className: `message ${m.role === "error" ? "error" : "assistant"}` }, ...parts);
  });
  if (pending.has(name)) {
    nodes.push(element("div", { className: "message assistant working" },
      element("span", { className: "dots", textContent: "Claude Code is working" }),
      // Not read aloud at each change, as the answer is.
      element("div", { className: "doing", ariaLive: "off", textContent: doing[name] ?? "" })));
  }
  $("messages").replaceChildren(...nodes);
  renderHistory();
  showChatState();
  $("chat-empty").hidden = nodes.length > 0 || $("history").childElementCount > 0;
  $("chat").scrollTop = $("chat").scrollHeight;
}

// A conversation of the Workspace's folder, read from its transcript
// (API-conversations-read-from-transcripts). A chat that shows one has `opened` set and keeps its
// id alone; its own prompt stands below until the transcript holds it. `foreign` says that the
// chat has not written to it yet, and `copy` that its next prompt goes on in a copy.

const histories = {};
// What is known of the chat's conversation, by Workspace name: its `id`, its `state`, the `session`
// of Brood that runs it, and `why` nobody knows.
const conversationStates = {};

function historyOf(name) {
  const chat = chatOf(name);
  if (!chat.opened || !chat.conversation) return null;
  if (histories[name]?.id !== chat.conversation) {
    // A copy shows what the conversation before it said, until its own transcript is read.
    const before = histories[name]?.shown ?? [];
    histories[name] = new History(name, chat.conversation);
    histories[name].inherited = before;
  }
  return histories[name];
}

function stateShown(name) {
  const known = conversationStates[name];
  return known && known.id === chatOf(name).conversation ? known : null;
}

// Whether the chat itself runs Claude Code, which then is the one writer.
function runsItself(name) {
  return pending.has(name) || turns.has(chatOf(name));
}

// Whether a prompt must wait: another process writes the conversation, or may (§8).
function isBlocked(name) {
  const known = stateShown(name);
  // Remote Control may be about to take the conversation up, which it asked about already.
  if (switching.has(name) && chatOf(name).conversation) return true;
  return Boolean(known && known.state !== "ended" && !chatOf(name).copy && !runsItself(name));
}

function renderHistory() {
  const history = historyOf(selected.name);
  const nodes = [];
  if (history?.earlier) {
    const earlier = element("button", { type: "button", className: "earlier", textContent: "Show earlier messages" });
    earlier.addEventListener("click", () => showEarlier(earlier, history));
    nodes.push(earlier);
  }
  if (history?.unreadable) {
    nodes.push(element("div", { className: "message error" },
      element("div", { className: "markdown", textContent: "This page cannot read the history of this conversation. Claude Code may have changed its form; `claude --resume` in the terminal shows it." }),
      toTerminal("Open the terminal", null)));
  }
  if (history?.error) {
    const again = element("button", { type: "button", textContent: "Try again" });
    again.addEventListener("click", lookAtConversation);
    nodes.push(element("div", { className: "message error" },
      element("div", { className: "markdown", textContent: `The history could not be read: ${history.error}` }), again));
  }
  for (const message of grouped(history?.shown ?? [])) {
    // Each is built once, since a long history is drawn again with every answer.
    message.node ??= message.role === "user"
      ? element("div", { className: "message user" }, element("div", { className: "bubble", textContent: message.text }))
      : message.role === "tools" ? element("div", { className: "message tools", textContent: message.text })
        : element("div", { className: "message assistant" }, element("div", { className: "markdown" }, markdown(message.text)));
    nodes.push(message.node);
  }
  $("history").replaceChildren(...nodes);
}

// A button that goes to the tab Terminal, and opens the Session there where one is given.
function toTerminal(label, info) {
  const button = element("button", { type: "button", textContent: label });
  button.addEventListener("click", () => {
    if (info) openSession(info, false);
    else document.querySelector('[role="tab"][data-tab="terminal"]').click();
  });
  return button;
}

async function showEarlier(button, history) {
  button.disabled = true;
  try {
    await history.more();
  } catch (e) {
    alert(`The earlier messages: ${e.message ?? e}`);
  }
  if (!selected || historyOf(selected.name) !== history) return;
  // What was in view stays there.
  const below = $("chat").scrollHeight - $("chat").scrollTop;
  renderHistory();
  $("chat").scrollTop = $("chat").scrollHeight - below;
}

// What the line above the prompt says of the conversation, and what it offers there (§8).
function showChatState() {
  const { name } = selected;
  const chat = chatOf(name);
  const known = stateShown(name);
  const copy = (label = "Go on in a copy") => {
    const button = element("button", { type: "button", textContent: label });
    button.addEventListener("click", () => {
      if (chat.copy) delete chat.copy;
      else chat.copy = true;
      saveChat(name, chat);
      showChatState();
      $("prompt-text").focus();
    });
    return button;
  };
  $("prompt").querySelector('button[type="submit"]').disabled = pending.has(name) || uploading(name) || isBlocked(name);
  const info = known?.session == null ? null : listed.find((s) => s.id === known.session && !s.exit);
  // Built again only when it changed, so that the focus stays on its buttons.
  const key = JSON.stringify([name, known, info?.kind, chat.copy, chat.opened, chat.foreign, selected.logins, runsItself(name), switching.has(name)]);
  if ($("chat-state").dataset.key === key) return;
  $("chat-state").dataset.key = key;
  const shown = [];
  const say = (textContent) => shown.push(element("span", { textContent }));
  if (switching.has(name) && chat.conversation) {
    say("Remote Control is being switched; the chat takes a prompt after that.");
  } else if (known && !runsItself(name)) {
    const terminal = info?.kind === "terminal" ? [toTerminal("Open its terminal", info)] : [];
    if (chat.copy) {
      say("The next prompt goes on in a copy of this conversation.");
      shown.push(copy("Not in a copy"));
    } else if (known.state === "running") {
      say(known.session == null ? "Claude Code runs this conversation, and the chat follows it. It takes a prompt here once that ended."
        : `Session ${known.session} runs this conversation, and the chat follows it. It takes a prompt here once that ended.`);
      shown.push(...terminal, copy());
    } else if (known.state === "unknown") {
      say(`Whether Claude Code runs this conversation is not known: ${known.why ?? "no reason given"}. Two that write it lose messages.`);
      shown.push(copy());
    } else if (chat.opened && chat.foreign && selected.logins !== "none") {
      say("A Claude Code on the host or in another container that shares these logins may have this conversation open, which Brood does not see.");
      shown.push(copy());
    }
  }
  $("chat-state").replaceChildren(...shown);
  $("chat-state").hidden = !shown.length;
}

// Asks what is known of the chat's conversation now. Where the question fails, nobody knows.
async function askState(workspace, chat) {
  const id = chat.conversation;
  let known;
  try {
    const { conversations, unknown } = await listConversations(workspace.name);
    const found = conversations.find((c) => c.id === id);
    // One without a transcript cannot be running here, unless nobody knows what runs.
    known = { id, state: found?.state ?? (unknown ? "unknown" : "ended"), session: found?.session ?? null, why: unknown };
  } catch (e) {
    known = { id, state: "unknown", session: null, why: e.message ?? String(e) };
  }
  if (chats[workspace.name] === chat) conversationStates[workspace.name] = known;
  return known;
}

// Looks at the chat's conversation anew: whether it runs, and what its transcript says since. One
// that another process runs is shown from its transcript from then on, since the chat misses what
// is said there.
let looking = null;
async function lookAtConversation() {
  const workspace = selected;
  if (!workspace || locked) return;
  const chat = chatOf(workspace.name);
  if (!chat.conversation || runsItself(workspace.name)) return;
  // One look at a time; the Workspace selected since gets its own.
  if (looking === chat) return;
  looking = chat;
  try {
    const known = await askState(workspace, chat);
    if (chats[workspace.name] !== chat || runsItself(workspace.name)) return;
    if (known.state === "running" && !chat.opened) showFromTranscript(workspace, chat);
    const history = historyOf(workspace.name);
    const isFirst = history?.end === null;
    const failed = history?.error;
    const isNew = await read(history);
    if (!still(workspace) || chats[workspace.name] !== chat) return;
    if (isNew) dropRecorded(workspace, chat, history);
    const box = $("chat");
    const isAtEnd = box.scrollHeight - box.scrollTop - box.clientHeight < 40;
    if (isNew || failed !== history?.error) {
      renderHistory();
      $("chat-empty").hidden = $("history").childElementCount + $("messages").childElementCount > 0;
      if (isFirst || isAtEnd) box.scrollTop = box.scrollHeight;
    }
    showChatState();
  } finally {
    if (looking === chat) looking = null;
  }
}

// From now on the chat shows its conversation from the transcript.
function showFromTranscript(workspace, chat) {
  chat.opened = true;
  saveChat(workspace.name, chat);
}

// Reads what came since, and answers whether there was anything. A failure stands in the history.
async function read(history) {
  if (!history) return false;
  try {
    const isNew = await history.latest();
    history.error = null;
    return isNew;
  } catch (e) {
    history.error = e.message ?? String(e);
    return false;
  }
}

// Takes from the chat what its transcript holds by now. A prompt the transcript lacks stays, with
// what followed it, such as one that Claude Code refused before it wrote it down; and so does the
// last error, which no transcript holds. `seen` are the messages that stood there before the
// prompt, where they are known: an equal text among them is an earlier one.
function dropRecorded(workspace, chat, history, seen = null) {
  const { name } = workspace;
  if (!chat.messages.length || history.unreadable) return;
  const plain = (text) => text.replace(/\s+/g, " ").trim();
  const since = history.messages.filter((m) => !seen?.has(m));
  // Each prompt of the transcript stands for one of the chat, also at a later look.
  history.counted ??= new Set();
  const prompts = since.filter((m) => m.role === "user" && !history.counted.has(m));
  let kept = [];
  // A prompt and what followed it stay or go together. Once a later one is held, what stands before
  // it would show below it, and goes.
  let group = [];
  const close = () => {
    const [first] = group;
    // The prompt sent last stays while it waits or runs.
    const isWaiting = pending.has(name) && first?.role === "user" && group.at(-1) === chat.messages.at(-1);
    const held = first?.role === "user" && !isWaiting ? prompts.findIndex((p) => plain(p.text).startsWith(plain(first.text))) : -1;
    const isHeld = held >= 0;
    if (isHeld) for (const prompt of prompts.splice(0, held + 1)) history.counted.add(prompt);
    const isAnswered = since.length > 0 && group.some((m) => m.role === "assistant");
    if (!isHeld && !isAnswered) kept.push(...group);
    else kept = group.at(-1) === chat.messages.at(-1) && group.at(-1).role === "error" ? [group.at(-1)] : [];
    group = [];
  };
  for (const message of chat.messages) {
    if (message.role === "user" && group.length) close();
    group.push(message);
  }
  close();
  if (kept.length === chat.messages.length) return;
  chat.messages = kept;
  saveChat(name, chat);
  if (still(workspace)) renderChat();
}

// After a prompt in a conversation shown from its transcript, reads the answer from there.
async function readAnswer(workspace, chat, seen) {
  const { name } = workspace;
  if (!chat.opened || chats[name] !== chat) return;
  const history = historyOf(name);
  await read(history);
  if (chats[name] !== chat) return;
  dropRecorded(workspace, chat, history, seen);
  if (still(workspace)) renderChat();
}

function openConversation(workspace, id) {
  if (switching.has(workspace.name)) {
    alert("Remote Control is being switched; open another conversation after that.");
    return;
  }
  if (runsItself(workspace.name)) {
    alert("Claude Code is working; open another conversation once it answered.");
    return;
  }
  newChat();
  Object.assign(chatOf(workspace.name), { conversation: id, opened: true, foreign: true });
  saveChat(workspace.name, chatOf(workspace.name));
  renderChat();
  lookAtConversation();
}

// What runs is followed, while the page and the chat are in view (§7). Where nobody knew what runs,
// it is asked again now and then, since the reason may have passed.
let ticks = 0;
setInterval(() => {
  ticks += 1;
  if (!selected || locked || document.hidden || $("workspace").hidden || current() !== "claude") return;
  const state = stateShown(selected.name)?.state;
  if (state === "running" || (state === "unknown" && ticks % 5 === 0) || (remoteOf(listed) && listedOf === selected.name)) lookAtConversation();
}, 3000);
document.addEventListener("visibilitychange", () => {
  if (!document.hidden && selected && !$("workspace").hidden && current() === "claude") lookAtConversation();
});

// The menu of the conversations: each by its title, or the time of its last change until that is
// read, and whether it runs.
const MOST_CONVERSATIONS = 30;

async function fillConversations(menu) {
  const workspace = selected;
  const note = (textContent) => element("p", { textContent });
  menu.replaceChildren(note("Reading the conversations…"));
  let answer;
  try {
    answer = await listConversations(workspace.name);
  } catch (e) {
    if (still(workspace)) menu.replaceChildren(note(e.message ?? String(e)));
    return;
  }
  if (!still(workspace) || !menu.matches(":popover-open")) return;
  const all = answer.conversations;
  const shown = all.slice(0, MOST_CONVERSATIONS);
  const now = Date.now() / 1000;
  const entries = shown.map((c) => {
    const label = element("span", { className: "label", textContent: new Date(c.changed * 1000).toLocaleString() });
    const entry = element("button", { type: "button", role: "menuitemradio", ariaChecked: String(c.id === chatOf(workspace.name).conversation), title: c.id },
      label, element("span", { className: "aside", textContent: c.state === "running" ? "running" : ago(Math.max(0, Math.floor(now - c.changed))) }));
    entry.addEventListener("click", () => {
      menu.hidePopover();
      openConversation(workspace, c.id);
    });
    return { c, label, entry };
  });
  menu.replaceChildren(...entries.map(({ entry }) => entry),
    ...(all.length ? [] : [note("Claude Code has no conversation in this folder.")]),
    ...(all.length > shown.length ? [note(`The latest ${shown.length} of ${all.length}; \`claude --resume\` in the terminal offers all.`)] : []));
  if (entries.length) focusChosen(menu);
  for (const { c, label } of entries) {
    if (!menu.matches(":popover-open") || !still(workspace)) return;
    const named = await titleOfConversation(workspace.name, c).catch(() => null);
    if (named) label.textContent = label.title = named;
  }
}

{
  const menu = $("conversations-menu");
  const button = $("conversations");
  menu.addEventListener("beforetoggle", (event) => {
    button.classList.toggle("open", event.newState === "open");
    if (event.newState !== "open" || !selected) return;
    const at = button.getBoundingClientRect();
    Object.assign(menu.style, { left: `${at.left}px`, bottom: `${innerHeight - at.top + 6}px` });
  });
  menu.addEventListener("toggle", (event) => { if (event.newState === "open" && selected) fillConversations(menu); });
  menu.addEventListener("keydown", (event) => { if (entriesOf(menu).length) menuKeys(menu, event); });
}

// A line of Claude Code's as what it does now, or null where it says nothing of that.
function doingOf(line) {
  const block = line.type === "assistant" ? line.message?.content?.at(-1) : null;
  if (block?.type === "thinking") return "Thinking";
  const input = block?.input ?? {};
  const text = block?.type === "text" ? block.text
    : block?.type === "tool_use" ? [block.name, input.description ?? input.file_path ?? input.command
      ?? input.pattern ?? input.query ?? input.url].filter(Boolean).join(" · ")
      : null;
  return text ? text.trim().replace(/\s+/g, " ").slice(0, 200) : null;
}

// What a chat's prompt runs with, as chosen when it was sent.
function turnOf(chat) {
  return { args: argsOf(chat), model: optionsOf(chat).model, copy: chat.copy === true };
}

function showDoing(workspace, text) {
  doing[workspace.name] = text;
  const shown = still(workspace) && $("messages").querySelector(".working .doing");
  if (shown) shown.textContent = text;
}

// What Claude Code gave as the result of a run, as a message of the chat; the conversation's id
// where it gave one.
function replyOf(result, run, chat, model) {
  if (result.session_id) {
    // A copy has an id of its own, and the chat writes it from now on. Where nobody knows what
    // runs, each prompt goes on in a copy, as the user chose.
    const { state } = conversationStates[run.workspace] ?? {};
    if (chat.copy && result.session_id !== chat.conversation && ["ended", "running"].includes(state)) delete chat.copy;
    chat.conversation = result.session_id;
    delete chat.foreign;
  }
  const models = Object.keys(result.modelUsage ?? {});
  // The first model is the one the conversation ran with; others helped, such as for a title.
  // Without a model asked for, it is the default.
  if (models.length && !model) chat.model = models[0];
  const meta = [`Session ${run.session}`];
  if (models.length) meta.push(models.join(", "));
  if (result.duration_ms != null) meta.push(`${(result.duration_ms / 1000).toFixed(1)} s`);
  if (result.num_turns != null) meta.push(`${result.num_turns} turns`);
  if (result.total_cost_usd != null) meta.push(`$${result.total_cost_usd.toFixed(4)}`);
  // With a prompt Claude Code cannot ask; the mode decides what it may do unasked.
  const denied = [...new Set((result.permission_denials ?? []).map((d) => d.tool_name).filter(Boolean))];
  if (denied.length) meta.push(`denied: ${denied.join(", ")}; the mode allows more`);
  // `subtype` names a failed run as `error_…`; `is_error` says it where Claude Code sets it.
  const failed = result.is_error === true || String(result.subtype ?? "").startsWith("error");
  // A run stopped short, such as by its limit of turns, may give no result.
  const text = typeof result.result === "string" && result.result
    ? result.result : `Claude Code stopped without a result (${result.subtype ?? "no subtype"}).`;
  return { role: failed ? "error" : "assistant", text, meta: meta.join(" · "), stderr: run.stderr.trim() };
}

// A run that ended without a result, as a message of the chat.
function replyWithout(run, chat) {
  const stderr = run.stderr.trim();
  if (run.error) return { role: "error", text: run.error, stderr };
  if (run.exit.code === 127) {
    return { role: "error", text: "Claude Code did not start; is it installed in the Workspace?", stderr };
  }
  const how = run.exit.signal ? `signal ${run.exit.signal}` : `status ${run.exit.code}`;
  const ok = run.exit.code === 0 && !run.exit.signal;
  const text = run.other.trim()
    || (chat.conversation && !ok
      ? "Claude Code could not go on with this conversation; /clear starts another."
      : "Claude Code printed nothing.");
  return { role: ok ? "assistant" : "error", text, meta: `Session ${run.session} · ended with ${how}`, stderr };
}

// Runs Claude Code with a prompt as a Session and reads it as it comes
// (API-claude-prompt-read-as-stream). `onSession` gets the Session's id, and `onLine` each line it
// prints as JSON, with the run. The run comes back once it ended: its `exit` or its `error`, its
// `stderr`, and in `other` what was no JSON. A line may be cut where the page read too slowly, so
// one that does not parse is no error.
async function runClaude(workspace, prompt, args, onLine, onSession) {
  const at = `/api/v1/workspaces/${encodeURIComponent(workspace.name)}`;
  const run = { workspace: workspace.name, session: null, exit: null, error: null, stderr: "", other: "" };
  try {
    const response = await fetch(`${at}/claude`, {
      method: "POST",
      headers: { "Content-Type": "application/json" },
      body: JSON.stringify({ prompt, args, detach: true }),
    });
    const answer = await response.json();
    if (!response.ok) return { ...run, error: answer.error ?? `refused with ${response.status}` };
    run.session = answer.session;
    onSession(run.session);
  } catch (e) {
    return { ...run, error: String(e) };
  }
  let rest = "";
  const read = (line) => {
    let parsed = null;
    try {
      parsed = JSON.parse(line);
    } catch { /* Not JSON. */ }
    if (parsed?.type) onLine(parsed, run);
    else run.other = `${run.other}${line}\n`.slice(-20000);
  };
  await new Promise((resolve) => {
    const socket = new WebSocket(`${wsBase}${at}/process?session=${run.session}`);
    socket.addEventListener("message", (event) => {
      const message = JSON.parse(event.data);
      if (message.stdout !== undefined) {
        const lines = (rest + message.stdout).split("\n");
        rest = lines.pop();
        lines.forEach(read);
      } else if (message.stderr !== undefined) {
        run.stderr = (run.stderr + message.stderr).slice(-20000);
      } else if (message.exit) {
        run.exit = message.exit;
        if (rest) read(rest);
      } else if (message.taken_over) {
        run.error = `Another client took Session ${run.session} over; Claude Code runs on there.`;
      } else if (message.error) {
        run.error = message.error;
      }
      if (run.exit || run.error) resolve();
    });
    socket.addEventListener("close", () => {
      if (!run.exit) run.error ??= `The connection to Session ${run.session} closed; Claude Code may run on there.`;
      resolve();
    });
  });
  return run;
}

// Waits until the process that the chat started last ended, where the page did not see its end: it
// was reloaded, or another client took the Session over. Returns why the server refuses to say so,
// as to the page of an earlier `brood serve` or for a paused Workspace: the process may still run
// then, so the chat keeps it. After any other failure it asks again.
async function untilEnded(workspace, chat) {
  for (;;) {
    let refused = null;
    const sessions = await fetchSessions(workspace).catch((e) => {
      if (e.status < 500) refused = e.message;
      return null;
    });
    if (refused) return refused;
    // The ids begin again with the Brood Server, so the command says whether it is a prompt.
    if (sessions && !sessions.some((s) => s.id === chat.process && !s.exit && s.command.includes("stream-json"))) break;
    await new Promise((resolve) => setTimeout(resolve, 1000));
  }
  delete chat.process;
  return null;
}

// Sends a prompt of the chat and puts each answer into it, the first as soon as it is there; one
// `refused` already gets only the reason.
async function ask(workspace, chat, prompt, turn, refused = null) {
  const { name } = workspace;
  const show = () => {
    saveChat(name, chat);
    if (still(workspace)) renderChat();
  };
  const isPending = () => pending.get(name) === turn;
  let last = null;
  const onLine = (line, run) => {
    const now = doingOf(line);
    if (now && isPending()) showDoing(workspace, now);
    if (line.type === "result") {
      last = replyOf(line, run, chat, turn.model);
      // A further answer, as after a task in the background, stands before a prompt sent since.
      const waits = pending.has(name) && !isPending() && chats[name] === chat;
      chat.messages.splice(chat.messages.length - (waits ? 1 : 0), 0, last);
      // The process may run on for its suggestion, while the user reads and types.
      if (isPending()) pending.delete(name);
      show();
    } else if (line.type === "prompt_suggestion" && typeof line.suggestion === "string") {
      // Too late where the user typed, sent the next prompt, or cleared the chat.
      const typed = still(workspace) ? $("prompt-text").value : drafts[name];
      if (typed || pending.has(name) || chats[name] !== chat || !settings.promptSuggestions) return;
      suggested[name] = line.suggestion.trim();
      showSuggestion();
    }
  };
  const start = async (suggestions) => {
    if (refused) return { error: refused, stderr: "" };
    const run = await runClaude(workspace, prompt, [
      "--output-format", "stream-json", "--verbose",
      ...(suggestions ? ["--prompt-suggestions"] : []),
      ...(chat.conversation ? ["--resume", chat.conversation, ...(turn.copy ? ["--fork-session"] : [])] : []),
      ...turn.args,
    ], onLine, (session) => {
      chat.process = session;
      saveChat(name, chat);
    });
    if (run.exit) delete chat.process;
    return run;
  };
  const suggestions = settings.promptSuggestions && !withoutSuggestions.has(name);
  let run = await start(suggestions);
  // An older Claude Code refuses the flag before it reads the prompt.
  if (suggestions && !last && /unknown option.*--prompt-suggestions/.test(run.stderr)) {
    withoutSuggestions.add(name);
    run = await start(false);
  }
  if (last) {
    // Drawn again only for what came on stderr after the answer, since that scrolls to the end.
    const stderr = run.stderr.trim();
    if (last.stderr === stderr) return saveChat(name, chat);
    last.stderr = stderr;
  } else {
    chat.messages.push(replyWithout(run, chat));
    if (isPending()) pending.delete(name);
  }
  show();
}

// The suggestion stands in the empty prompt as its placeholder, so that it goes with the first
// character typed.
const promptHint = $("prompt-text").placeholder;

function showSuggestion() {
  $("prompt-text").placeholder = (selected && suggested[selected.name]) || promptHint;
}

function dropSuggestion() {
  if (!selected) return;
  delete suggested[selected.name];
  showSuggestion();
}

onChange(() => {
  if (settings.promptSuggestions) return;
  for (const name of Object.keys(suggested)) delete suggested[name];
  showSuggestion();
});

$("prompt").addEventListener("submit", async (event) => {
  event.preventDefault();
  closeSlash();
  const workspace = selected;
  if (!workspace) return;
  let text = $("prompt-text").value.trim();
  // A command of the page runs at once; all but /clear also while Claude Code works.
  if (text.startsWith("/")) {
    const left = command(text);
    if (left === null) return;
    if (!left) {
      $("prompt-text").value = "";
      fitPrompt();
      return;
    }
    text = left;
  }
  if (pending.has(workspace.name) || uploading(workspace.name) || isBlocked(workspace.name)) return;
  const files = (attached[workspace.name] ?? []).filter((f) => f.state === "done");
  if (!text && !files.length) return;
  const chat = chatOf(workspace.name);
  const typedText = text;
  const seen = new Set(historyOf(workspace.name)?.messages);
  const message = { role: "user", text, files: files.map((f) => f.name) };
  chat.messages.push(message);
  saveChat(workspace.name, chat);
  // One that failed stays, with its error, until the user leaves it out.
  attached[workspace.name] = (attached[workspace.name] ?? []).filter((f) => f.state === "failed");
  $("prompt-text").value = "";
  fitPrompt();
  dropSuggestion();
  delete doing[workspace.name];
  const turn = turnOf(chat);
  pending.set(workspace.name, turn);
  renderChat();
  // Claude Code reads the files where the upload put them, in the Workspace's folder.
  if (files.length) {
    text = `${text || "See the attached files."}\n\nAttached files:\n${files.map((f) => `- ${f.path}`).join("\n")}`;
  }
  // Two processes must not write one conversation.
  const before = turns.get(chat);
  const now = (async () => {
    if (before || (chat.process && chat.conversation)) showDoing(workspace, "Waiting for the last run to end");
    await before;
    // Without a conversation to go on with, the prompt starts one of its own.
    const refused = chat.process && chat.conversation ? await untilEnded(workspace, chat) : null;
    showDoing(workspace, "");
    // Another process may have taken the conversation up since: then the prompt goes back (§8).
    if (chat.conversation && !turn.copy && !refused && (await askState(workspace, chat)).state !== "ended") {
      chat.messages = chat.messages.filter((m) => m !== message);
      if (pending.get(workspace.name) === turn) pending.delete(workspace.name);
      if (chats[workspace.name] !== chat) return;
      saveChat(workspace.name, chat);
      attached[workspace.name] = [...files, ...(attached[workspace.name] ?? [])];
      // In front of what the user typed since.
      const before = (since) => [typedText, since].filter(Boolean).join("\n\n");
      if (still(workspace)) $("prompt-text").value = before($("prompt-text").value);
      else drafts[workspace.name] = before(drafts[workspace.name]);
      return;
    }
    await ask(workspace, chat, text, turn, refused);
  })();
  turns.set(chat, now);
  await now;
  if (turns.get(chat) === now) turns.delete(chat);
  await readAnswer(workspace, chat, seen);
  if (still(workspace) && chats[workspace.name] === chat && !runsItself(workspace.name)) {
    renderAttachments();
    fitPrompt();
    showChatState();
    if (isBlocked(workspace.name)) lookAtConversation();
  }
});

// Another conversation keeps the options of the one before, but for the default mode.
function newChat() {
  if (!selected) return;
  const before = chatOf(selected.name);
  const options = { ...optionsOf(before) };
  options.mode ||= presetMode;
  chats[selected.name] = { conversation: null, messages: [], options, model: before.model };
  delete histories[selected.name];
  delete conversationStates[selected.name];
  saveChat(selected.name, chats[selected.name]);
  dropSuggestion();
  renderChat();
  $("prompt-text").focus();
}

// Claude Code with Remote Control, which claude.ai and the Claude app drive. It runs in the
// background as a Session of the Workspace: the page starts it, detaches, and shows no terminal.
// The list of Sessions says whether it is on, so a reload or another page shows the same.

// The Workspaces whose Remote Control is being switched.
const switching = new Set();

function remoteOf(sessions) {
  return sessions.find((s) => s.kind === "terminal" && !s.exit && s.command.includes("--remote-control"));
}

function showRemote() {
  const running = remoteOf(listed);
  $("remote").ariaPressed = String(Boolean(running));
  // Until the list of Sessions came, nothing says what a click would do.
  $("remote").disabled = !selected || listedOf !== selected.name || switching.has(selected.name);
  $("remote").title = running ? `Remote Control runs in Session ${running.id}; a click ends it` : "Start Remote Control in the background";
}

// Starts it with the chat's options, going on with the chat's conversation where there is one, or
// with a copy of it where `copy` says so. It answers once Claude Code ran for 3 seconds, and throws
// where it ended before that.
function startRemote(workspace, chat, copy) {
  const query = new URLSearchParams({ rows: 40, cols: 120, claude: true, remoteControl: true });
  if (chat.conversation) query.set("resume", chat.conversation);
  if (chat.conversation && !copy) query.set("fork", false);
  const { model, effort, mode } = optionsOf(chat);
  if (model) query.set("model", model);
  if (effort) query.set("effort", effort);
  if (mode) query.set("permissionMode", mode);
  return new Promise((resolve, reject) => {
    const socket = new WebSocket(`${wsBase}/api/v1/workspaces/${encodeURIComponent(workspace.name)}/terminal?${query}`);
    socket.binaryType = "arraybuffer";
    let timer = setTimeout(() => {
      reject(new Error("The Workspace did not answer within 30 seconds."));
      socket.close();
    }, 30000);
    socket.addEventListener("message", (event) => {
      if (typeof event.data !== "string") return;
      const message = JSON.parse(event.data);
      if (message.session !== undefined) {
        clearTimeout(timer);
        timer = setTimeout(() => {
          resolve();
          socket.close();
        }, 3000);
      } else if (message.exit) {
        reject(new Error(message.exit.code === 127
          ? "Claude Code is not installed in the Workspace."
          : `Claude Code ended with ${message.exit.signal ? `signal ${message.exit.signal}` : `status ${message.exit.code}`}.`));
      } else if (message.taken_over) {
        // Another client opened the Session, so it runs.
        resolve();
      } else if (message.error) {
        reject(new Error(message.error));
      }
    });
    // After an answer above, this changes nothing.
    socket.addEventListener("close", () => {
      clearTimeout(timer);
      reject(new Error("The connection to the Workspace closed."));
    });
  });
}

// Starts Remote Control on the chat's own conversation, which the chat follows meanwhile (§9). Where
// another process writes it, or may, it goes on in a copy, where the user agrees.
async function startOnConversation(workspace) {
  const chat = chatOf(workspace.name);
  if (pending.has(workspace.name)) throw new Error("Claude Code is working; start it once the chat has its answer.");
  if (!chat.conversation) return startRemote(workspace, chat, false);
  await turns.get(chat);
  const refused = chat.process ? await untilEnded(workspace, chat) : null;
  if (refused) throw new Error(refused);
  const { state } = await askState(workspace, chat);
  // Asked of this conversation alone, so another one opened meanwhile, or /clear, ends it here.
  if (chats[workspace.name] !== chat) throw new Error("The chat shows another conversation by now; start it again.");
  const copy = state !== "ended";
  if (copy && !confirm(state === "running"
    ? "Claude Code runs the chat's conversation already. Start Remote Control on a copy of it?"
    : "Nobody knows whether Claude Code runs the chat's conversation. Start Remote Control on a copy of it?")) return;
  await startRemote(workspace, chat, copy);
  if (!copy && chats[workspace.name] === chat && !chat.opened) showFromTranscript(workspace, chat);
}

// Does what the button says: it ends the Session shown, or starts one where none is shown. Where the
// Sessions changed since, it only shows what is so now.
async function toggleRemote() {
  const workspace = selected;
  if (!workspace || locked || $("remote").disabled) return;
  const shown = remoteOf(listed);
  switching.add(workspace.name);
  showRemote();
  showChatState();
  try {
    // Asked anew, since the list shown may be some seconds old.
    const running = remoteOf(await fetchSessions(workspace));
    if (!shown && !running) {
      await startOnConversation(workspace);
    } else if (shown && running?.id === shown.id && running.started === shown.started) {
      // One opened in a terminal, here or elsewhere, is ended only after asking.
      if (!running.attached || confirm(`A terminal shows Session ${running.id}, which runs Remote Control. End it?`)) {
        await endWith(workspace, running, "TERM");
      }
    }
  } catch (e) {
    alert(`Remote Control of ${workspace.name}: ${e.message ?? e}`);
  }
  // The prompt waits until it is known what runs now.
  if (chatOf(workspace.name).conversation) await askState(workspace, chatOf(workspace.name));
  switching.delete(workspace.name);
  if (still(workspace)) {
    showRemote();
    await loadSessions();
    showChatState();
    await lookAtConversation();
  }
}

$("remote").addEventListener("click", toggleRemote);

// Files for the next prompt: each is uploaded at once into the Workspace's folder, and the prompt
// names where it lies.

function uploading(name) {
  return (attached[name] ?? []).some((f) => f.state === "uploading");
}

function renderAttachments() {
  if (!selected) return;
  const name = selected.name;
  const list = attached[name] ?? [];
  $("attachments").replaceChildren(...list.map((f) => {
    const remove = element("button", { type: "button", textContent: "×", title: "Leave it out", ariaLabel: `Leave ${f.name} out` });
    remove.addEventListener("click", () => {
      attached[name] = (attached[name] ?? []).filter((other) => other !== f);
      renderAttachments();
    });
    const label = f.state === "uploading" ? `${f.name} · uploading` : f.state === "failed" ? `${f.name} · ${f.error}` : f.name;
    return element("li", { className: f.state, title: f.path ?? f.error ?? f.name }, label, remove);
  }));
  $("attachments").hidden = list.length === 0;
  $("prompt").querySelector('button[type="submit"]').disabled = pending.has(name) || uploading(name) || isBlocked(name);
}

async function attach(files) {
  const workspace = selected;
  if (!workspace) return;
  const list = (attached[workspace.name] ??= []);
  await Promise.all([...files].map(async (file) => {
    // A pasted screenshot comes as `image.png`; the server puts the time before each name.
    const item = { name: file.name || "pasted", state: "uploading" };
    list.push(item);
    renderAttachments();
    try {
      const response = await fetch(
        `/api/v1/workspaces/${encodeURIComponent(workspace.name)}/uploads?name=${encodeURIComponent(item.name)}`,
        { method: "POST", body: file },
      );
      const answer = await response.json().catch(() => ({}));
      if (response.status === 413) throw new Error("larger than 20 MiB");
      if (!response.ok) throw new Error(answer.error ?? `refused with ${response.status}`);
      item.path = answer.path;
      item.state = "done";
    } catch (e) {
      item.state = "failed";
      item.error = e.message ?? String(e);
    }
    if (still(workspace)) renderAttachments();
  }));
}

$("attach").addEventListener("click", () => $("attach-input").click());
$("attach-input").addEventListener("change", () => {
  attach($("attach-input").files);
  $("attach-input").value = "";
});
// A pasted file, such as a screenshot, is attached. A paste of text goes into the prompt, also where
// it brings a file, as one from a spreadsheet brings its picture.
$("prompt-text").addEventListener("paste", (event) => {
  const files = event.clipboardData?.files;
  if (!files?.length) return;
  if (!event.clipboardData.types.includes("text/plain")) event.preventDefault();
  attach(files);
});
$("tab-claude").addEventListener("dragover", (event) => {
  if (event.dataTransfer?.types.includes("Files")) event.preventDefault();
});
$("tab-claude").addEventListener("drop", (event) => {
  if (!event.dataTransfer?.files.length) return;
  event.preventDefault();
  attach(event.dataTransfer.files);
});

// Commands after a /. Those of the page change the options or start something; every other one
// goes to Claude Code as the prompt, which runs a skill or a command of the Workspace's.

const choices = {
  model: ["default", "opus", "sonnet", "haiku", "fable"],
  effort: ["default", ...offered.effort.map(([v]) => v)],
  mode: ["default", ...offered.mode.map(([v]) => v)],
};

const pageCommands = [
  { name: "clear", what: "start another conversation" },
  { name: "model", what: `the model: ${choices.model.join(", ")}, or a full name` },
  { name: "effort", what: `the effort: ${choices.effort.join(", ")}` },
  { name: "mode", what: `what Claude Code may do unasked: ${choices.mode.join(", ")}` },
  { name: "plan", what: "plan first, change nothing, with a task to send it; alone again to leave it" },
  { name: "resume", what: "go on with another conversation of this folder" },
  { name: "remote-control", what: "start Remote Control in the background, or end it" },
];

// Runs `text` where it names a command of the page. It answers what is left to send to Claude Code:
// all of `text` where it names none, "" where nothing is, and null where the command was refused, so
// that the prompt keeps it.
function command(text) {
  // The rest as it stands, since a task may have lines and indents.
  const [, word, value] = /^\/(\S*)\s*([\s\S]*)$/.exec(text);
  const chat = chatOf(selected.name);
  const options = optionsOf(chat);
  const set = (key, v) => setOption(key, v === "default" ? "" : v);
  const refuse = (why) => {
    alert(`/${word}: ${why}`);
    return null;
  };
  if (value && ["clear", "resume", "remote-control"].includes(word)) return refuse("it takes no text, and nothing was sent.");
  switch (word) {
    case "clear":
      if (pending.has(selected.name)) return refuse("Claude Code is working; clear the chat once it answered.");
      newChat();
      return "";
    case "model":
    case "effort":
    case "mode":
      // Claude Code knows more models than the page does, but no other effort or mode.
      if (value && word !== "model" && !choices[word].includes(value)) return refuse(`it takes ${choices[word].join(", ")}.`);
      if (value) set(word, value);
      else openChoices(word);
      return "";
    case "plan":
      set("mode", options.mode === "plan" && !value ? presetMode : "plan");
      return value;
    case "resume":
      $("conversations-menu").togglePopover(true);
      return "";
    case "remote-control":
      if ($("remote").disabled) return refuse("the Sessions are not listed yet, or it is being switched; try again.");
      toggleRemote();
      return "";
    default:
      return text;
  }
}

// The skills and commands in the Workspace's `.claude`, by Workspace name, read once a page.
// One that could not be read is read again.
const workspaceCommands = {};

async function folderEntries(workspace, path) {
  const response = await fetch(`/api/v1/workspaces/${encodeURIComponent(workspace.name)}/files${path ? `?path=${encodeURIComponent(path)}` : ""}`);
  if (!response.ok && response.status !== 404) throw new Error(`refused with ${response.status}`);
  return response.ok ? response.json() : { path, entries: [] };
}

function loadWorkspaceCommands(workspace) {
  workspaceCommands[workspace.name] ??= (async () => {
    const folder = (await folderEntries(workspace, null)).path;
    if (!folder) return [];
    const [skills, commands] = await Promise.all([
      folderEntries(workspace, `${folder}/.claude/skills`),
      folderEntries(workspace, `${folder}/.claude/commands`),
    ]);
    return [
      ...skills.entries.filter((e) => e.kind !== "file").map((e) => ({ name: e.name, what: "skill of the Workspace" })),
      ...commands.entries.filter((e) => e.name.endsWith(".md"))
        .map((e) => ({ name: e.name.slice(0, -3), what: "command of the Workspace" })),
    ];
  })().catch(() => {
    delete workspaceCommands[workspace.name];
    return [];
  });
  return workspaceCommands[workspace.name];
}

// The entries the list of commands shows, and the one marked.
let slashShown = [];
let slashMarked = 0;

function closeSlash() {
  slashShown = [];
  $("slash").hidden = true;
  $("prompt-text").removeAttribute("aria-activedescendant");
}

async function showSlash() {
  const workspace = selected;
  const text = $("prompt-text").value;
  const match = /^\/(\S*)(\s+(\S*))?$/.exec(text);
  if (!workspace || !match) return closeSlash();
  const [, word, space, value = ""] = match;
  if (space !== undefined) {
    // After the command, the values it takes.
    listSlash((choices[word] ?? []).filter((c) => c.startsWith(value)).map((c) => ({ name: `${word} ${c}`, what: "" })));
    return;
  }
  // The page's own at once, and the Workspace's once they are read.
  const named = (commands) => commands.filter((c) => c.name.startsWith(word));
  listSlash(named(pageCommands));
  const more = named(await loadWorkspaceCommands(workspace));
  if (!more.length || $("prompt-text").value !== text || !still(workspace)) return;
  // Closed meanwhile, it stays closed.
  if (document.activeElement !== $("prompt-text") || (!slashShown.length && named(pageCommands).length)) return;
  const marked = slashMarked;
  listSlash([...named(pageCommands), ...more]);
  markSlash(marked);
}

function listSlash(entries) {
  slashShown = entries;
  slashMarked = 0;
  $("slash").replaceChildren(...entries.map((c, i) => {
    const item = element("li", { id: `slash-${i}`, role: "option", ariaSelected: String(i === 0) },
      element("span", { className: "name", textContent: `/${c.name}` }),
      element("span", { className: "what", textContent: c.what }));
    item.addEventListener("mousedown", (event) => {
      event.preventDefault();
      complete(c);
    });
    return item;
  }));
  $("slash").hidden = entries.length === 0;
  if (entries.length) $("prompt-text").setAttribute("aria-activedescendant", "slash-0");
  else $("prompt-text").removeAttribute("aria-activedescendant");
}

function complete(entry) {
  $("prompt-text").value = `/${entry.name} `;
  fitPrompt();
  $("prompt-text").focus();
  showSlash();
}

function markSlash(by) {
  slashMarked = (slashMarked + by + slashShown.length) % slashShown.length;
  [...$("slash").children].forEach((item, i) => {
    item.ariaSelected = String(i === slashMarked);
    if (i === slashMarked) item.scrollIntoView({ block: "nearest" });
  });
  $("prompt-text").setAttribute("aria-activedescendant", `slash-${slashMarked}`);
}

$("prompt-text").addEventListener("input", showSlash);
$("prompt-text").addEventListener("input", dropSuggestion);
$("prompt-text").addEventListener("blur", closeSlash);

// Enter sends; Shift+Enter, or Enter while a word is still composed, adds a line. While the list
// of commands is open, the arrows move in it, Tab takes the entry marked, and so does Enter where
// it is not yet what is typed; Escape closes it. Shift+Tab goes to the next mode. In an empty
// prompt, Tab and the right arrow take the suggestion, where there is one.
$("prompt-text").addEventListener("keydown", (event) => {
  if (event.key === "Tab" && event.shiftKey && !event.isComposing) {
    event.preventDefault();
    cycleMode();
    return;
  }
  const suggestion = suggested[selected?.name];
  if (suggestion && !$("prompt-text").value && ["Tab", "ArrowRight"].includes(event.key)
    && !event.isComposing && !event.shiftKey && !event.ctrlKey && !event.altKey && !event.metaKey) {
    event.preventDefault();
    $("prompt-text").value = suggestion;
    dropSuggestion();
    fitPrompt();
    return;
  }
  if (slashShown.length && !event.isComposing) {
    const marked = slashShown[slashMarked];
    const typed = $("prompt-text").value.trim() === `/${marked.name}`;
    if (event.key === "ArrowDown" || event.key === "ArrowUp") {
      event.preventDefault();
      markSlash(event.key === "ArrowDown" ? 1 : -1);
      return;
    }
    if (event.key === "Tab" || (event.key === "Enter" && !event.shiftKey && !typed)) {
      event.preventDefault();
      complete(marked);
      return;
    }
    if (event.key === "Escape") {
      event.preventDefault();
      closeSlash();
      return;
    }
  }
  if (event.key === "Enter" && !event.shiftKey && !event.isComposing) {
    event.preventDefault();
    $("prompt").requestSubmit();
  }
});

// The prompt grows with its text, up to the height the style sheet allows.
function fitPrompt() {
  const area = $("prompt-text");
  area.style.height = "auto";
  area.style.height = `${area.scrollHeight}px`;
}
$("prompt-text").addEventListener("input", fitPrompt);

// The Sessions of the Workspace: terminals and commands that run on without a client.

async function fetchSessions(workspace) {
  const response = await fetch(`/api/v1/workspaces/${encodeURIComponent(workspace.name)}/sessions`);
  const answer = await response.json();
  if (!response.ok) {
    throw Object.assign(new Error(answer.error ?? `refused with ${response.status}`), { status: response.status });
  }
  return answer;
}

function ago(seconds) {
  if (seconds < 60) return `${seconds}s`;
  if (seconds < 3600) return `${Math.floor(seconds / 60)}m`;
  if (seconds < 86400) return `${Math.floor(seconds / 3600)}h`;
  return `${Math.floor(seconds / 86400)}d`;
}

// What the column's list of Sessions shows, to build it again only when it changes.
let sessionsShown = "";

function sessionState(s) {
  return s.exit ? `exited ${s.exit.signal ? 128 + s.exit.signal : s.exit.code}` : "running";
}

// The Sessions in the details column, each with its buttons Open, Watch, and End.
async function loadSessions() {
  const workspace = selected;
  if (!workspace || locked) return;
  let answered;
  try {
    answered = await fetchSessions(workspace);
  } catch (e) {
    if (still(workspace) && !locked) $("no-sessions").textContent = String(e);
    return;
  }
  if (!still(workspace) || locked) return;
  listed = answered;
  listedOf = workspace.name;
  renderRuns();
  showRemote();
  $("no-sessions").textContent = listed.length ? "" : "No Session runs.";
  const now = Math.floor(Date.now() / 1000);
  // The list is built again only when it changed, so that a focus or a click stays.
  const shown = JSON.stringify(listed.map((s) => [s.id, s.kind, s.exit, s.attached, s.watchers,
    s.command, Math.floor((now - s.started) / 60)]));
  if (shown === sessionsShown) return;
  sessionsShown = shown;
  const tool = (label, path, onClick, disabled = false, kind = "") => {
    const button = element("button", { type: "button", className: `tool ${kind}`.trim(), title: label, disabled });
    button.setAttribute("aria-label", label);
    button.innerHTML = `<svg viewBox="0 0 16 16" aria-hidden="true">${path}</svg>`;
    button.addEventListener("click", onClick);
    return button;
  };
  $("session-list").replaceChildren(...listed.map((s) => {
    const what = s.command.length ? s.command.join(" ") : "(login shell)";
    const about = [`#${s.id} ${s.kind}`, sessionState(s), ago(Math.max(0, now - s.started)),
      s.attached ? "attached" : null, s.watchers ? `${s.watchers} watching` : null]
      .filter(Boolean).join(" · ");
    return element("li", { className: "session" },
      element("span", { className: `state ${s.exit ? "exited" : "running"}` }),
      element("div", { className: "what" },
        element("div", { className: "command", textContent: what, title: what }),
        element("div", { className: "muted", textContent: about })),
      element("div", { className: "tools" },
        tool(`Open Session ${s.id}`, '<path d="M6 3H3v10h10v-3M9 2h5v5M14 2 7 9"/>', () => openSession(s, false)),
        tool(`Watch Session ${s.id}`, '<path d="M1.5 8S4 3.5 8 3.5 14.5 8 14.5 8 12 12.5 8 12.5 1.5 8 1.5 8z"/><circle cx="8" cy="8" r="1.8"/>',
          () => openSession(s, true), Boolean(s.exit)),
        tool(s.exit ? `Clear Session ${s.id} and its output` : `End Session ${s.id}`, '<path d="M4 4l8 8M12 4l-8 8"/>', () => (s.exit ? clearSession(workspace, s) : endSession(workspace, s)), false, "end")));
  }));
}

$("refresh-sessions").addEventListener("click", () => loadSessions());

async function signalSession(workspace, info, signal) {
  const response = await fetch(
    `/api/v1/workspaces/${encodeURIComponent(workspace.name)}/sessions/${info.id}/kill`,
    { method: "POST", body: JSON.stringify({ signal }) });
  if (response.ok) return true;
  const answer = await response.json().catch(() => ({}));
  // One that ended by itself just before needs no signal.
  const now = await fetchSessions(workspace).catch(() => null);
  if (now && !now.some((s) => s.id === info.id && s.started === info.started && !s.exit)) return true;
  // An alert, since the next poll of the list would clear a line beneath it.
  alert(`Session ${info.id} did not end: ${answer.error ?? `refused with ${response.status}`}`);
  return false;
}

// The Session once it ended, null where a client received its exit and it is gone, or undefined
// where it still runs after 3 seconds.
async function endOf(workspace, info) {
  for (let i = 0; i < 10; i++) {
    await new Promise((resolve) => setTimeout(resolve, 300));
    const now = (await fetchSessions(workspace)).find((s) => s.id === info.id && s.started === info.started);
    if (!now) return null;
    if (now.exit) return now;
  }
  return undefined;
}

// Sends `signal` to a Session and waits for its end; one that runs on gets SIGKILL, where the user
// agrees. Answers whether it ended.
async function endWith(workspace, info, signal) {
  if (!await signalSession(workspace, info, signal)) return false;
  let now = await endOf(workspace, info);
  if (now === undefined) {
    if (!confirm(`Session ${info.id} of ${workspace.name} still runs after SIG${signal}. End it with SIGKILL?`)) return false;
    if (!await signalSession(workspace, info, "KILL")) return false;
    now = await endOf(workspace, info);
  }
  // The end was asked for, so a terminal nobody is attached to leaves the list at once; a
  // command keeps its output until the user clears it.
  if (now && !now.attached && now.kind === "terminal") clearSession(workspace, now);
  return now !== undefined;
}

// Ends a Session by its id, after asking (API-sessions-resume-where-stopped §7). An interactive
// shell ignores SIGTERM, so the login shell gets SIGHUP, as from a terminal that closes. One that
// runs on gets SIGKILL, where the user agrees.
async function endSession(workspace, info) {
  const shell = info.kind === "terminal" && !info.command.length;
  const signal = shell ? "HUP" : "TERM";
  const what = shell ? "the login shell" : info.command.join(" ");
  if (!confirm(`End Session ${info.id} (${what}) with SIG${signal}?`)) return;
  try {
    await endWith(workspace, info, signal);
  } catch (e) {
    alert(`Session ${info.id}: ${e}`);
  } finally {
    if (still(workspace)) loadSessions();
  }
}

// Receives the exit of a Session that ended, which takes it from the list
// (API-sessions-resume-where-stopped §6).
function clearSession(workspace, info) {
  const socket = new WebSocket(`${wsBase}/api/v1/workspaces/${encodeURIComponent(workspace.name)}/`
    + `${info.kind === "terminal" ? "terminal" : "process"}?session=${info.id}`);
  socket.addEventListener("close", () => { if (still(workspace)) loadSessions(); });
}

setInterval(() => {
  const seen = !$("details").hidden || (!$("workspace").hidden && ["run", "claude"].includes(current()));
  if (selected && seen && !document.hidden) loadSessions();
}, 3000);

// The address of a forward on the host, as the browser there opens it.
function forwardUrl(f) {
  return `${f.protocol === "https" ? "https" : "http"}://localhost:${f.host_port}`;
}

// A forward in one line: its host port, the port in the Workspace, its label and protocol, or
// the error that keeps it closed (API-daemon-holds-ports-both-ways §11).
function forwardText(f) {
  // A port of the host the Workspace reaches (SEC-host-ports-refuse-the-engine §5).
  if (f.toHost) {
    return f.error
      ? `host port ${f.port}: ${f.error}`
      : `localhost:${f.port} in the Workspace → host 127.0.0.1:${f.port}`;
  }
  const about = [f.label, f.found ? "found" : null].filter(Boolean).join(", ");
  const named = `port ${f.port}${about ? ` (${about})` : ""}`;
  if (f.error) return `${named}: ${f.error}`;
  return `${f.protocol ?? "http"}://127.0.0.1:${f.host_port} → ${named}`;
}

// Opens a Session to write to it, or watches it: a watcher sees the output and types nothing
// (API-sessions-resume-where-stopped §3).
function openSession(info, watch) {
  if (info.kind === "terminal") {
    document.querySelector('[role="tab"][data-tab="terminal"]').click();
    openTerminal({ session: info.id, watch, isOwn: ownAmong([info], own[selected.name]) !== undefined });
  } else {
    const workspace = selected;
    const entry = runnables.find((e) => sessionsOf(workspace, e, [info]).length);
    if (entry) {
      runChosen[workspace.name] = entry.key;
      showRunHead(entry);
    } else {
      delete runChosen[workspace.name];
      $("run-title").textContent = `Session ${info.id}`;
      $("run-out").textContent = "";
    }
    showProcess(info.id, watch, entry);
    renderRuns();
    document.querySelector('[role="tab"][data-tab="run"]').click();
  }
}

// A process Session in the tab Run: its kept output, then what it prints, then its exit, which is
// kept for the entry it belongs to.
function showProcess(id, watch = false, entry = null) {
  const workspace = selected;
  processView?.close();
  const out = $("process-out");
  out.replaceChildren();
  $("run-display").hidden = true;
  // The end of the output so far, where a program says that it found no display.
  let tail = "";
  const print = (text, node = text) => {
    // The newest line stays in sight, unless the user scrolled up.
    const atEnd = out.scrollHeight - out.scrollTop - out.clientHeight < 40;
    out.append(node);
    if (atEnd) out.scrollTop = out.scrollHeight;
    tail = (tail + text).slice(-2000);
    hintDisplay(tail);
  };
  $("process-status").textContent = `Session ${id} · connecting`;
  const socket = new WebSocket(
    `${wsBase}/api/v1/workspaces/${encodeURIComponent(workspace.name)}/process?session=${id}${watch ? "&watch=true" : ""}`);
  let ended = false;
  socket.addEventListener("message", (event) => {
    // Another output took its place.
    if (ended) return;
    const message = JSON.parse(event.data);
    if (message.session !== undefined) {
      $("process-status").textContent = `Session ${id} · attached`;
    } else if (message.stdout !== undefined) {
      print(message.stdout);
    } else if (message.stderr !== undefined) {
      print(message.stderr, element("span", { className: "stderr", textContent: message.stderr }));
    } else if (message.exit) {
      ended = true;
      const how = message.exit.signal ? `signal ${message.exit.signal}` : `status ${message.exit.code}`;
      const text = `Session ${id} ended with ${how}`;
      $("process-status").textContent = text;
      if (entry) runEnded.set(runId(workspace, entry.key), { exit: message.exit, text, output: [...out.childNodes] });
      loadSessions();
    } else if (message.taken_over) {
      ended = true;
      $("process-status").textContent = `another client took Session ${id} over; it runs on there`;
    } else if (message.error) {
      ended = true;
      $("process-status").textContent = message.error;
    }
  });
  socket.addEventListener("close", () => {
    if (!ended && still(workspace)) $("process-status").textContent = `Session ${id} · detached`;
  });
  processView = {
    close() {
      ended = true;
      socket.close();
    },
  };
}

// The end of a Workspace: a stop keeps its container, a removal takes it. What runs in it goes with
// either; its source stays.

// Asks `brood serve` to end a Workspace, and the user where Sessions run in it. Answers whether it
// did.
async function endWorkspace(workspace, method, path, question) {
  try {
    let response = await fetch(path, { method });
    let answer = await response.json().catch(() => ({}));
    if (response.status === 409) {
      const running = (answer.sessions ?? [])
        .map((s) => `  ${s.id}  ${s.kind}  ${s.command.length ? s.command.join(" ") : "(login shell)"}`)
        .join("\n");
      // Without a Session, the answer says why none could be listed.
      const why = running ? `Sessions run in ${workspace.name}:\n${running}`
        : `${answer.error}\n\nWhat runs in ${workspace.name} ends.`;
      if (!confirm(`${why}\n\n${question}`)) return false;
      response = await fetch(`${path}?force=true`, { method });
      answer = await response.json().catch(() => ({}));
    }
    if (!response.ok) throw new Error(answer.error ?? `the request was refused with ${response.status}`);
  } catch (e) {
    // An alert, since the user may look at something else by now.
    alert(`${workspace.name}: ${e.message}`);
    return false;
  }
  // What ran in it is gone.
  delete own[workspace.name];
  saveOwn();
  localStorage.removeItem(`brood.runs.${workspace.name}`);
  delete runChosen[workspace.name];
  for (const kept of [runLogs, runErrors, runAnswers, runEnded]) {
    for (const id of kept.keys()) if (id.startsWith(`${workspace.name}\n`)) kept.delete(id);
  }
  const start = startOf(workspace);
  if (start && start.state !== "starting") forgetStart(start);
  return true;
}

// Removes the container of a Workspace. Answers whether it went.
async function removeContainer(workspace) {
  const path = `/api/v1/workspaces/${encodeURIComponent(workspace.name)}`;
  if (!await endWorkspace(workspace, "DELETE", path, "Remove it all the same?")) return false;
  if (still(workspace)) {
    closeTabs();
    selected = null;
  }
  return true;
}

$("stop-workspace").addEventListener("click", async () => {
  const workspace = selected;
  $("menu").hidePopover();
  if (!workspace) return;
  const path = `/api/v1/workspaces/${encodeURIComponent(workspace.name)}/stop`;
  status.textContent = `stopping ${workspace.name} …`;
  const stopped = await endWorkspace(workspace, "POST", path, "Stop it all the same?");
  if (!stopped) {
    if (still(workspace) && status.textContent.startsWith("stopping")) status.textContent = workspace.source;
    return;
  }
  // The events stream tells of the stop up to a second later.
  const listedAs = workspaces.find((w) => w.name === workspace.name);
  if (listedAs?.state === "running") listedAs.state = "exited";
  if (!still(workspace)) return render();
  const looked = !$("workspace").hidden;
  // It opens anew, locked, since what its tabs show is gone.
  closeTabs();
  if (looked) {
    $("workspace").hidden = true;
    select(listedAs ?? { ...workspace, state: "exited" });
  } else {
    selected = null;
    render();
  }
});

// Starts the container of a Workspace that stopped, as `brood up` does with its source. The
// container keeps the display and the logins it was created with.
function startWorkspace() {
  if ($("menu").matches(":popover-open")) $("menu").hidePopover();
  const workspace = workspaces.find((w) => w.name === selected?.name);
  if (workspace) begin({ source: workspace.source, into: null, logins: workspace.logins }, workspace.source);
}
$("start-workspace").addEventListener("click", startWorkspace);
$("locked-start").addEventListener("click", startWorkspace);

$("remove-workspace").addEventListener("click", async () => {
  const workspace = selected;
  $("menu").hidePopover();
  if (!workspace) return;
  if (!confirm(`Remove ${workspace.name}? Its container goes; ${workspace.source} stays.`)) return;
  const shown = () => still(workspace) && !$("workspace").hidden;
  const looked = shown();
  if (!await removeContainer(workspace)) return;
  // Its chat goes with it: a new Workspace of the same name starts without it.
  delete chats[workspace.name];
  delete histories[workspace.name];
  delete conversationStates[workspace.name];
  delete drafts[workspace.name];
  delete suggested[workspace.name];
  withoutSuggestions.delete(workspace.name);
  localStorage.removeItem(chatKey(workspace.name));
  if (!looked || selected) return;
  showMiddle("placeholder");
  $("placeholder").textContent = `${workspace.name} is removed; \`brood up ${workspace.source}\` brings it back.`;
  render();
});

// Creates the container of the Workspace selected anew with the host's display, which a container
// gets only when it is created (SEC-host-display-for-workspace §5). It asks first, and keeps the
// logins the container had. Nothing is removed where the host has no display to give.
async function giveDisplay() {
  if ($("menu").matches(":popover-open")) $("menu").hidePopover();
  const workspace = workspaces.find((w) => w.name === selected?.name);
  if (!workspace) return;
  // What a Git URL's definition needs of this host is allowed on the command line alone, where
  // the user names it: a start from here could be refused once the container is gone.
  if (!workspace.source.startsWith("/")) {
    alert(`${workspace.name} comes from a Git URL. Create its container anew on the command line:\n\n`
      + `brood rm ${workspace.name}\n`
      + `brood up --display${workspace.logins ? ` --logins ${workspace.logins}` : ""} ${workspace.source}\n\n`
      + "Give --allow-host-command and --allow-host-ports again where it was created with them.");
    return;
  }
  const host = await answer("/api/v1/host/display");
  if (!host?.available) {
    alert(`This host gives no display: ${host?.reason ?? "brood serve did not answer"}. Start brood serve in your desktop session.`);
    return;
  }
  if (!confirm(`Create the container of ${workspace.name} anew, with this host's display?\n\n`
    + `What runs in it ends, and what was installed in it by hand goes; ${workspace.source} and the volumes stay. `
    + "Where the new one cannot be created, such as after a change of the devcontainer.json that Brood refuses, "
    + "there is none until a start succeeds.\n\n"
    + "Where the host has X11, any process in the Workspace can then read the screen and the keys typed.")) return;
  if (!await removeContainer(workspace)) return;
  begin({ source: workspace.source, into: null, logins: workspace.logins, display: true }, workspace.source);
}
$("give-display").addEventListener("click", () => giveDisplay());

// The files, read-only.

async function browse(path) {
  const workspace = selected;
  const query = path ? `?path=${encodeURIComponent(path)}` : "";
  const response = await fetch(`/api/v1/workspaces/${encodeURIComponent(workspace.name)}/files${query}`);
  const answer = await response.json();
  if (!still(workspace)) return false;
  if (!response.ok) {
    $("content").textContent = answer.error ?? `refused with ${response.status}`;
    return false;
  }
  const folder = answer.path;
  const parts = folder.split("/").filter(Boolean);
  $("crumbs").replaceChildren(
    ...["/", ...parts].map((part, i) => {
      const target = i === 0 ? "/" : `/${parts.slice(0, i).join("/")}`;
      const crumb = element("button", { type: "button", textContent: i === 0 ? "/" : part });
      crumb.addEventListener("click", () => browse(target));
      return crumb;
    }),
  );
  const join = (name) => (folder === "/" ? `/${name}` : `${folder}/${name}`);
  $("entries").replaceChildren(
    ...answer.entries.map((entry) => {
      const label = entry.kind === "directory" ? `${entry.name}/` : entry.name;
      const button = element("button", { type: "button" },
        element("span", { textContent: label }),
        element("span", { className: "size", textContent: entry.kind === "file" ? size(entry.size) : "" }));
      button.addEventListener("click", async () => {
        const path = join(entry.name);
        if (entry.kind === "directory") {
          browse(path);
        } else if (entry.kind === "symlink") {
          // A link may name a folder or a file; the listing tries the folder first.
          const response = await fetch(`/api/v1/workspaces/${encodeURIComponent(workspace.name)}/files?path=${encodeURIComponent(path)}`);
          if (response.ok) browse(path); else show(path);
        } else {
          show(path);
        }
      });
      return element("li", {}, button);
    }),
  );
  return true;
}

async function show(path) {
  const workspace = selected;
  const response = await fetch(`/api/v1/workspaces/${encodeURIComponent(workspace.name)}/file?path=${encodeURIComponent(path)}`);
  if (!still(workspace)) return;
  if (!response.ok) {
    const answer = await response.json().catch(() => ({}));
    $("content").textContent = answer.error ?? `refused with ${response.status}`;
    return;
  }
  const bytes = new Uint8Array(await response.arrayBuffer());
  $("content").textContent = new TextDecoder("utf-8", { fatal: false }).decode(bytes);
}

// The preview beside the chat: the file an answer names, opened by a click on its name.

// The file shown: its `path`, the `name` it is shown by, its `bytes` and their `text`, the `line`
// or `anchor` asked for, and whether its `source` is shown. While it is read, or where it could not
// be, a `note` stands in place of its content.
let preview = null;
let previewAsked = 0;
// The link in the chat that opened the preview, which takes the focus back.
let previewOpener = null;

// The part of an address as a name, where it holds escapes such as `%20`.
function decoded(text) {
  try {
    return decodeURIComponent(text);
  } catch {
    return text;
  }
}

// What the address of a link names: the path, resolved against the folder `base`, and the line or
// the heading after it, as in `docs/API.md:12`, `docs/API.md#L12`, and `docs/API.md#errors`. The
// API takes no `..`.
function fileOf(address, base) {
  const [before, ...after] = address.split("#");
  const colon = /:(\d+)(?:[:-]\d+)?$/.exec(before);
  const name = decoded(colon ? before.slice(0, colon.index) : before);
  const fragment = after.join("#");
  const parts = [];
  for (const part of (name.startsWith("/") ? name : `${base}/${name}`).split("/")) {
    if (part === "..") parts.pop();
    else if (part && part !== ".") parts.push(part);
  }
  const line = colon?.[1] ?? /^L(\d+)/.exec(fragment)?.[1];
  return { path: `/${parts.join("/")}`, line: line ? Number(line) : null, anchor: line ? "" : fragment };
}

// Opens what `address` names, relative to the folder `base`, or to the Workspace's own. The preview
// takes the focus at once, and not when the file comes, since the user may type by then.
async function openPreview(address, base = null) {
  const workspace = selected;
  const asked = ++previewAsked;
  let file = { path: address, name: address };
  preview = { ...file, note: "Loading…" };
  renderPreview();
  $("preview-body").focus();
  let shown;
  try {
    const folder = (await folderEntries(workspace, null)).path;
    if (!folder) throw new Error("the Workspace's folder was not found");
    file = fileOf(address, base ?? folder);
    file.name = file.path.startsWith(`${folder}/`) ? file.path.slice(folder.length + 1) : file.path;
    const response = await fetch(`/api/v1/workspaces/${encodeURIComponent(workspace.name)}/file?path=${encodeURIComponent(file.path)}`);
    if (!response.ok) {
      const answer = await response.json().catch(() => ({}));
      throw new Error(answer.error ?? `refused with ${response.status}`);
    }
    const bytes = new Uint8Array(await response.arrayBuffer());
    // A line is shown in the source, which alone has lines.
    shown = bytes.includes(0)
      ? { ...file, bytes, note: "This file is binary; download it to open it." }
      : { ...file, bytes, text: new TextDecoder().decode(bytes), source: file.line != null };
  } catch (error) {
    shown = { path: file.path, name: file.name, note: error.message };
  }
  if (asked !== previewAsked || !still(workspace)) return;
  preview = shown;
  renderPreview();
}

function closePreview() {
  previewAsked += 1;
  preview = null;
  $("preview").hidden = true;
  $("preview-body").replaceChildren();
  showOutline([]);
}

// Whether the preview renders the file: Markdown of a size and with lines that a person writes.
// What a program wrote could hold the page for long.
function rendersAsMarkdown({ path, text, plain }) {
  return text != null && !plain && /\.(md|markdown)$/i.test(path) && text.length <= 256 * 1024
    && !text.split("\n").some((line) => line.length > 5000);
}

function renderPreview() {
  const { name, text, bytes, line, anchor, note } = preview;
  const body = $("preview-body");
  const page = element("div", { className: "markdown" });
  let renders = rendersAsMarkdown(preview);
  if (renders && !preview.source) {
    try {
      page.append(markdown(text));
    } catch {
      // Such as one nested too deep: its source is there still.
      preview.plain = true;
      renders = false;
    }
  }
  const cut = name.lastIndexOf("/") + 1;
  $("preview").hidden = false;
  $("preview-name").replaceChildren(element("span", { className: "muted", textContent: name.slice(0, cut) }), name.slice(cut));
  $("preview-name").title = preview.path;
  $("preview-views").hidden = !renders;
  $("preview-views").querySelector(`[value="${preview.source ? "source" : "rendered"}"]`).checked = true;
  $("preview-download").hidden = !bytes;
  $("preview-copy").hidden = text == null;
  body.scrollTo(0, 0);
  if (text == null) {
    body.replaceChildren(element("p", { className: "muted", textContent: note }));
  } else if (renders && !preview.source) {
    body.replaceChildren(page);
    // First, since it takes its width from the text.
    showOutline([...page.querySelectorAll(HEADINGS)]);
    if (anchor) showHeading(page, anchor);
    return;
  } else {
    showSource(body, text, line);
  }
  showOutline([]);
}

const HEADINGS = "h1, h2, h3, h4, h5, h6";
// The headings the outline beside a rendered file stands for.
let outlined = [];
// The one chosen in it, and how far the file was scrolled then: near the end a heading does not reach
// the top.
let chosenHeading = null;

// Draws the outline: a stroke for each heading, which opens to a list of their texts under the
// pointer or the focus, and goes to the heading on a click. One heading needs none, and more than a
// thousand find no room.
function showOutline(headings) {
  const named = headings.filter((heading) => heading.textContent);
  outlined = named.length > 1 && named.length <= 1000 ? named : [];
  chosenHeading = null;
  $("preview-outline").hidden = !outlined.length;
  $("preview-outline").classList.remove("closed");
  $("preview-outline").firstElementChild.replaceChildren(...outlined.map((heading, i) => {
    const entry = element("button", { type: "button" }, element("span", { textContent: heading.textContent }));
    entry.dataset.level = heading.tagName.slice(1);
    entry.addEventListener("click", () => {
      heading.scrollIntoView();
      chosenHeading = { i, top: $("preview-body").scrollTop };
      markOutline();
      // The list closes: for the pointer until it comes back, for the keyboard without the focus.
      $("preview-outline").classList.toggle("closed", $("preview-outline").matches(":hover"));
      $("preview-body").focus();
    });
    return entry;
  }));
  markOutline();
}

// Marks the heading read now, and those before it: the one chosen until the file is scrolled on,
// else the last one at or above the top, and at the end of the file the last. Tab reaches the
// marked one, and the arrows the others.
function markOutline() {
  if (!outlined.length) return;
  const body = $("preview-body");
  const top = body.getBoundingClientRect().top + 24;
  const atEnd = body.scrollTop > 0 && body.scrollTop + body.clientHeight >= body.scrollHeight - 2;
  if (chosenHeading?.top !== body.scrollTop) chosenHeading = null;
  const now = chosenHeading ? chosenHeading.i : atEnd ? outlined.length - 1
    : Math.max(0, outlined.findLastIndex((heading) => heading.getBoundingClientRect().top <= top));
  [...$("preview-outline").firstElementChild.children].forEach((entry, i) => {
    entry.classList.toggle("read", i < now);
    entry.ariaCurrent = i === now ? "location" : null;
    entry.tabIndex = i === now ? 0 : -1;
  });
}
$("preview-outline").addEventListener("mouseleave", () => $("preview-outline").classList.remove("closed"));
// A long list opens at the heading read now.
$("preview-outline").addEventListener("mouseenter", () => {
  $("preview-outline").querySelector("[aria-current]").scrollIntoView({ block: "nearest" });
});
$("preview-outline").addEventListener("keydown", (event) => {
  const to = { ArrowDown: "nextElementSibling", ArrowUp: "previousElementSibling" }[event.key];
  if (!to) return;
  event.preventDefault();
  document.activeElement[to]?.focus();
});
$("preview-body").addEventListener("scroll", markOutline);
addEventListener("resize", markOutline);

// Shows `text` with the numbers of its lines, and marks the line `line` where there is one.
function showSource(body, text, line) {
  const count = Math.max(1, text.split("\n").length - (text.endsWith("\n") ? 1 : 0));
  const numbers = Array.from({ length: count }, (_, i) => i + 1).join("\n");
  const source = element("div", { className: "source" },
    element("pre", { className: "numbers", ariaHidden: "true", textContent: numbers }),
    element("pre", { textContent: text }));
  body.replaceChildren(source);
  if (line == null || line < 1 || line > count) return;
  const mark = element("div", { className: "mark" });
  mark.style.setProperty("--line-at", `${line - 1}lh`);
  source.prepend(mark);
  mark.scrollIntoView({ block: "center" });
}

// Scrolls `page` to the heading an address names, as GitHub makes the names: lower case, without
// punctuation, with a `-` for each space.
function showHeading(page, anchor) {
  const named = (h) => h.textContent.toLowerCase().replace(/[^\p{L}\p{N}\s_-]/gu, "").trim().replace(/\s/g, "-");
  const wanted = decoded(anchor).toLowerCase();
  [...page.querySelectorAll(HEADINGS)].find((h) => named(h) === wanted)?.scrollIntoView();
}

// A click on a file's name. `#errors` is a heading of the text it stands in, and `#L12` a line of
// the file shown.
function openFile(event, base) {
  const link = event.target.closest(".file-link");
  if (!link) return;
  event.preventDefault();
  const address = link.dataset.file;
  const line = /^#L(\d+)/.exec(address);
  if (line && base) {
    Object.assign(preview, { line: Number(line[1]), source: true });
    renderPreview();
    $("preview-body").focus();
  } else if (address.startsWith("#")) {
    showHeading(link.closest(".markdown"), address.slice(1));
  } else {
    if (!base) previewOpener = link;
    openPreview(address, base);
  }
}

// The middle button too, which would open a second page. The whole chat listens, since an answer
// stands in the history, in a message, or in a question.
for (const kind of ["click", "auxclick"]) {
  $("chat").addEventListener(kind, (event) => {
    if (event.button !== 2) openFile(event, null);
  });
  $("preview-body").addEventListener(kind, (event) => {
    if (event.button !== 2) openFile(event, preview.path.slice(0, preview.path.lastIndexOf("/")) || "/");
  });
}
$("preview-views").addEventListener("change", (event) => {
  preview.source = event.target.value === "source";
  renderPreview();
});
$("preview-close").addEventListener("click", () => {
  closePreview();
  // A new answer draws the chat anew, and its links with it.
  (previewOpener?.isConnected ? previewOpener : $("prompt-text")).focus();
});
$("preview-copy").addEventListener("click", async () => {
  const button = $("preview-copy");
  const say = (text, state) => {
    button.title = text;
    button.ariaLabel = text;
    button.dataset.state = state;
  };
  try {
    await navigator.clipboard.writeText(preview.text);
    say("Copied", "done");
  } catch {
    say("Copy failed", "failed");
  }
  setTimeout(() => say("Copy", ""), 1500);
});
$("preview-download").addEventListener("click", () => {
  const href = URL.createObjectURL(new Blob([preview.bytes]));
  element("a", { href, download: preview.path.split("/").pop() }).click();
  setTimeout(() => URL.revokeObjectURL(href), 1000);
});

// What the Workspaces and Brood itself use, asked every 5 seconds while the page is seen.

function usageLine(u) {
  if (u.error) return u.error;
  const cpu = u.cpuPercent == null ? "–" : `${u.cpuPercent.toFixed(1)}%`;
  return `CPU ${cpu} · ${amount(u.memory)} / ${amount(u.memoryLimit)}`;
}

// The full values of the Workspace selected, in the details column: CPU and memory as bars, the
// rest as rows. `null` empties them; a failed count shows its error.
function showUsageDetail(u) {
  const bar = (id, fraction) => {
    $(id).style.width = `${Math.min(100, Math.max(0, (fraction ?? 0) * 100)).toFixed(1)}%`;
  };
  if (!u) $("usage").classList.remove("stale");
  if (!u || u.error) {
    $("cpu-text").textContent = u?.error ?? "";
    $("memory-text").textContent = "";
    bar("cpu-bar", 0);
    bar("memory-bar", 0);
    $("usage-rows").replaceChildren();
    return;
  }
  // The bar of the CPU fills at its limit, or at one CPU kept busy where it has none.
  const cpus = u.cpuLimit ?? 1;
  $("cpu-text").textContent = u.cpuPercent == null
    ? "–"
    : `${u.cpuPercent.toFixed(1)}%${u.cpuLimit != null ? ` of ${u.cpuLimit.toFixed(2)} CPUs` : ""}`;
  bar("cpu-bar", u.cpuPercent == null ? 0 : u.cpuPercent / 100 / cpus);
  $("memory-text").textContent = `${amount(u.memory)} / ${amount(u.memoryLimit)}`;
  bar("memory-bar", u.memory != null && u.memoryLimit ? u.memory / u.memoryLimit : 0);
  const rows = [
    ["Memory peak", u.memoryPeak != null ? amount(u.memoryPeak) : null],
    ["Processes", u.pids != null ? `${u.pids}${u.pidsPeak != null ? ` (peak ${u.pidsPeak})` : ""}` : null],
    ["CPU time", u.cpuSeconds != null ? `${u.cpuSeconds.toFixed(1)} s` : null],
    ["Network in / out", u.netRx != null ? `${amount(u.netRx)} / ${amount(u.netTx)}` : null],
    ["Disk read / write", u.blockRead != null ? `${amount(u.blockRead)} / ${amount(u.blockWrite)}` : null],
    ["Brood Server", u.server ? amount(u.server.memory) : null],
  ].filter(([, value]) => value != null);
  $("usage-rows").replaceChildren(
    ...rows.flatMap(([name, value]) => [element("dt", { textContent: name }), element("dd", { textContent: value })]));
}

function amount(bytes) {
  if (bytes == null) return "–";
  if (bytes >= 1024 ** 3) return `${(bytes / 1024 ** 3).toFixed(1)} GiB`;
  return size(bytes);
}

// What each container holds on the disk, by its id, as last measured. The engine reads every file
// the container wrote for it, so the page measures only the container whose details it shows, and
// rests in between (API-container-storage-measured-on-demand).
const storage = new Map();
// Whether a measurement runs: the page runs one at a time.
let measuring = false;
// The container whose details are open, and since when.
let lookedAt = { id: null, since: 0 };

const storageUrl = (kind, name) => `/api/v1/${kind}/${encodeURIComponent(name)}/storage`;
const mayWrite = (state) => state === "running" || state === "restarting";

// Shows in `box` the storage of the container `id`, which `url` measures. The box is written only
// when that changes, so that the focus stays.
function showStorage(box, id, url) {
  const s = storage.get(id);
  box.hidden = false;
  if (box.shownId === id && box.shown === s && box.measuring === measuring) return;
  Object.assign(box, { shownId: id, shown: s, measuring });
  // A repeated measurement shows only once it takes long, so that a quick one does not flicker.
  const running = s?.running && !s.quiet;
  const button = box.querySelector("button");
  button.disabled = measuring;
  button.textContent = running ? "Measuring…" : s?.at ? "Measure again" : "Measure";
  button.onclick = () => measureStorage(id, url, false);
  const rows = s?.at
    ? [["Written by the container", amount(s.writable)], ["Together with its image", amount(s.total)],
      ["Measured", s.at.toLocaleTimeString()]]
    : [];
  box.querySelector("dl").replaceChildren(
    ...rows.flatMap(([name, value]) => [element("dt", { textContent: name }), element("dd", { textContent: value })]));
  box.querySelector("p").textContent = s?.error
    ?? (running ? "A large container may take a minute or more."
      : s?.at ? "Without volumes, bind mounts, and logs. Other containers may share the image."
        : "Not measured yet.");
}

// The id and the state of each container, of the Workspaces and of the others.
const states = () => new Map([...containers.map((c) => [c.id, c.state]), ...workspaces.map((w) => [w.container, w.state])]);

// Measures the container `id`, on a click or by itself.
async function measureStorage(id, url, byItself) {
  if (measuring) return;
  measuring = true;
  // A stopped container writes nothing, so its numbers hold until it runs again.
  const settled = !mayWrite(states().get(id));
  const last = storage.get(id);
  const show = (s) => {
    storage.set(id, s);
    renderDetails();
    if (shownContainer) renderContainer();
  };
  const began = performance.now();
  // The next one by itself waits 20 times as long as this one took, and at least 5 seconds.
  const next = () => performance.now() + Math.max(5000, 20 * (performance.now() - began));
  show({ ...last, running: true, quiet: byItself && Boolean(last?.at), error: null });
  const slow = setTimeout(() => show({ ...storage.get(id), quiet: false }), 1000);
  let result;
  try {
    const response = await fetch(url);
    const answer = await response.json();
    if (!response.ok) throw new Error(answer.error);
    result = { ...answer, at: new Date(), next: next(), settled };
  } catch (e) {
    // The numbers last measured stay, with their time. Only a click measures again.
    result = { ...last, running: false, error: e.message };
  }
  clearTimeout(slow);
  measuring = false;
  show(result);
}

// The container whose details the user looks at, or null.
function containerLookedAt() {
  if (document.visibilityState !== "visible") return null;
  if (!$("container").hidden) {
    const c = containers.find((x) => x.id === shownContainer);
    return c ? { id: c.id, url: storageUrl("containers", c.id) } : null;
  }
  if ($("details").hidden || !selected) return null;
  const w = workspaces.find((x) => x.name === selected.name);
  return w?.container ? { id: w.container, url: storageUrl("workspaces", w.name) } : null;
}

// Each second: measures the container looked at, where its details have been open for 2 seconds and
// its last measurement has rested. A stopped one is measured once, until it has run again; one
// whose measurement failed waits for a click.
function measureByItself() {
  for (const [id, state] of states()) {
    const s = storage.get(id);
    if (s?.settled && mayWrite(state)) s.settled = false;
  }
  const now = performance.now();
  const at = containerLookedAt();
  if (lookedAt.id !== (at?.id ?? null)) lookedAt = { id: at?.id ?? null, since: now };
  if (!at || measuring || now - lookedAt.since < 2000) return;
  const s = storage.get(at.id);
  if (s?.error || s?.settled || now < (s?.next ?? 0)) return;
  measureStorage(at.id, at.url, true);
}

setInterval(measureByItself, 1000);

// Writes the counts into the list in place, so that the focus and a click in progress stay.
function showUsage() {
  for (const button of list.querySelectorAll("button[data-name]")) {
    const line = button.querySelector(".usage");
    const u = usage[button.dataset.name];
    if (line) line.textContent = u ? usageLine(u) : "";
  }
}

// Shows `text` in `node`, or marks what it shows as stale where no answer came.
function showOrStale(node, text) {
  node.classList.toggle("stale", text == null);
  if (text != null) node.textContent = text;
}

// What `url` answers, or null where it fails.
async function answer(url) {
  try {
    const response = await fetch(url);
    return response.ok ? await response.json() : null;
  } catch {
    return null;
  }
}

// One round: the list's counts, the selected Workspace's in full, and Brood's own processes.
// The next round starts 5 seconds after this one ends.
async function pollUsage() {
  if (document.visibilityState === "visible") {
    const all = await answer("/api/v1/usage");
    if (all) {
      usage = Object.fromEntries(all.map((u) => [u.name, u]));
      showUsage();
    }
    list.classList.toggle("stale", !all);
    const workspace = selected;
    const state = workspaces.find((w) => w.name === workspace?.name)?.state;
    if (state === "running") {
      const one = await answer(`/api/v1/workspaces/${encodeURIComponent(workspace.name)}/usage`);
      if (selected?.name === workspace.name) {
        $("usage").classList.toggle("stale", !one);
        if (one) showUsageDetail(one);
      }
    } else {
      $("usage").classList.remove("stale");
      showUsageDetail(null);
    }
    const own = await answer("/api/v1/usage/brood");
    const line = (what, p) => p ? `${what} ${amount(p.memory)}, peak ${amount(p.memoryPeak)}` : `${what}: none runs`;
    showOrStale($("brood-usage"), own && `${line("serve", own.serve)} · ${line("daemon", own.daemon)}`);
  }
  setTimeout(pollUsage, 5000);
}

// The CPUs the engine offers its containers (API-engine-cpus-shown). They stand still, so the page
// asks until one answer succeeds. They are logical CPUs, and not cores.
async function askCpus() {
  const engine = await answer("/api/v1/engine");
  if (!engine) return setTimeout(askCpus, 5000);
  $("engine-cpus").hidden = engine.cpus == null;
  $("engine-cpus").textContent = engine.cpus === 1 ? "1 CPU" : `${engine.cpus} CPUs`;
}

// The used and the free space of the disks that hold the engine's data, read again 5 seconds after
// each answer while the page is seen (API-engine-disk-space-shown-live). Where there are no
// numbers, it says why.
async function pollDisks() {
  if (document.visibilityState === "visible") {
    const disks = await answer("/api/v1/host/disks");
    $("disks").classList.toggle("stale", !disks);
    if (disks) showDisks(disks);
  }
  setTimeout(pollDisks, 5000);
}

function showDisks(disks) {
  const reason = (text) => element("p", { className: "usage", textContent: text });
  if (!disks.length) {
    $("disks").replaceChildren(reason("Disk space unknown: the engine is not reached through a local socket."));
    return;
  }
  $("disks").replaceChildren(...disks.map((d) => {
    if (d.total == null) return reason(`Disk space unknown: brood serve cannot read ${d.path}, where the engine keeps its data.`);
    const low = d.available < d.total / 10;
    const fill = element("div", { className: "bar-fill" });
    fill.style.width = `${d.total ? (100 * d.used / d.total).toFixed(1) : 0}%`;
    return element("div", { className: low ? "meter low" : "meter", title: `The partition that holds the engine's data in ${d.path}, with all else that lies on it` },
      element("div", { className: "meter-head" },
        element("span", { textContent: low ? "Engine partition, low on space" : "Engine partition" }),
        element("span", { textContent: `${amount(d.used)} used` })),
      element("div", { className: "bar-track" }, fill),
      element("p", { className: "usage", textContent: `${amount(d.available)} free of ${amount(d.total)}` }));
  }));
}

function size(bytes) {
  if (bytes < 1024) return `${bytes} B`;
  if (bytes < 1024 * 1024) return `${(bytes / 1024).toFixed(1)} KiB`;
  return `${(bytes / 1024 / 1024).toFixed(1)} MiB`;
}

// The tab Run: the Workspace's launch configurations and tasks on the left, each with its buttons
// Start, Restart, and Stop, and the output of the one chosen on the right. Each runs as a process
// Session (API-vscode-runs-with-aliases §7), which Stop signals and which outlives the page.

// What `.vscode` of the Workspace selected names, as last read: each entry with its `key`.
let runnables = [];
let runInputs = [];
// The Sessions of the Workspace selected, as last listed.
let listed = [];
// The Workspace they are of, once its list came.
let listedOf = null;
// What the list shows, to build it again only when it changes.
let runsShown = "";
// By Workspace and key: the request under way, which aborts what runs before the main command; the
// log of what ran before it; the error it ended with; the answers to its inputs; what is stopping.
// The answers stay out of the browser's storage, since one can be a password.
const runRequests = new Map();
const runLogs = new Map();
const runErrors = new Map();
const runAnswers = new Map();
const runStopping = new Set();
// The Session an entry ran last, once this page received its exit, which takes it from the Brood
// Server: its exit and its output.
const runEnded = new Map();
// The entry whose output is shown, by Workspace.
const runChosen = {};

const runId = (workspace, key) => `${workspace.name}\n${key}`;

// The Sessions each entry started, by its key, kept for each page of this browser: the id and the
// start of each, since the ids begin again with the Brood Server.
function runsOf(name) {
  try {
    return JSON.parse(localStorage.getItem(`brood.runs.${name}`)) ?? {};
  } catch {
    return {};
  }
}

function keepRun(name, key, sessions) {
  const kept = runsOf(name);
  kept[key] = sessions;
  localStorage.setItem(`brood.runs.${name}`, JSON.stringify(kept));
}

// The Sessions of an entry among `among`, those that ended too. A background task names itself in
// its command, so that one a launch or `brood task` started is found as well.
function sessionsOf(workspace, entry, among = listed) {
  const kept = runsOf(workspace.name)[entry.key] ?? [];
  return among.filter((s) => s.kind === "process" && (
    kept.some((k) => k.id === s.id && k.started === s.started)
    || (entry.request.task && s.command[0] === "env" && s.command[1] === `BROOD_TASK=${entry.request.task}`)));
}

function runState(workspace, entry) {
  const id = runId(workspace, entry.key);
  if (runStopping.has(id)) return { state: "stopping", text: "stopping …" };
  if (runRequests.has(id)) return { state: "preparing", text: "preparing …" };
  const sessions = sessionsOf(workspace, entry);
  const live = sessions.filter((s) => !s.exit);
  if (live.length) {
    // A compound that failed part way runs on with what it started before.
    const partly = runErrors.has(id) ? " · not all of it started" : "";
    return { state: "live", text: `running · Session ${live.map((s) => s.id).join(", ")}${partly}` };
  }
  if (runErrors.has(id)) return { state: "failed", text: "failed" };
  const exit = sessions.at(-1)?.exit ?? runEnded.get(id)?.exit;
  if (exit) {
    const { signal, code } = exit;
    return { state: signal || !code ? "ended" : "failed", text: signal ? `ended by signal ${signal}` : `ended with ${code}` };
  }
  return { state: "", text: "" };
}

const runIcons = {
  start: '<path d="M5 3.5v9l7-4.5z"/>',
  restart: '<path d="M13 8a5 5 0 1 1-1.5-3.6M13 2.5v3h-3"/>',
  stop: '<path d="M4.5 4.5h7v7h-7z"/>',
};

// The buttons of an entry, as its state allows them.
function runTools(workspace, entry, state) {
  const button = (kind, label, onClick) => {
    const b = element("button", { type: "button", className: kind, title: `${label} ${entry.name}`, disabled: state === "stopping" });
    b.setAttribute("aria-label", `${label} ${entry.name}`);
    b.innerHTML = `<svg viewBox="0 0 16 16" aria-hidden="true">${runIcons[kind]}</svg>`;
    b.addEventListener("click", () => onClick(workspace, entry));
    return b;
  };
  if (state === "live") return [button("restart", "Restart", restartRun), button("stop", "Stop", stopRun)];
  if (state === "preparing" || state === "stopping") return [button("stop", "Stop", stopRun)];
  return [button("start", "Start", startRun)];
}

function chosenRun() {
  return selected ? runnables.find((e) => e.key === runChosen[selected.name]) : undefined;
}

function renderRuns() {
  const workspace = selected;
  if (!workspace) return;
  const states = runnables.map((entry) => runState(workspace, entry));
  const chosen = runChosen[workspace.name];
  // Built again only when it changed, so that a focus or a click stays.
  const shown = JSON.stringify([workspace.name, chosen, runnables, states]);
  if (shown === runsShown) return;
  runsShown = shown;
  const focused = document.activeElement?.closest?.(".run")?.dataset.key;
  const row = (entry, { state, text }) => {
    const about = element("small", { className: `muted ${state}`, textContent: text || entry.about });
    const name = element("button", { type: "button", className: "name", title: entry.about },
      element("span", { textContent: entry.name }), about);
    name.addEventListener("click", () => chooseRun(workspace, entry));
    const li = element("li", { className: entry.key === chosen ? "run shown" : "run" },
      name, element("span", { className: "run-tools" }, ...runTools(workspace, entry, state)));
    li.dataset.key = entry.key;
    return li;
  };
  const rows = runnables.map((entry, i) => [entry, row(entry, states[i])]);
  $("run-launches").replaceChildren(...rows.filter(([e]) => !e.request.task).map(([, li]) => li));
  $("run-tasks").replaceChildren(...rows.filter(([e]) => e.request.task).map(([, li]) => li));
  if (focused) rows.find(([e]) => e.key === focused)?.[1].querySelector(".run-tools button:not(:disabled), .name")?.focus();
  const at = runnables.findIndex((e) => e.key === chosen);
  $("run-tools").replaceChildren(...(at < 0 ? [] : runTools(workspace, runnables[at], states[at].state)));
}

// Shows the output of an entry: what ran before it, then its last Session.
function chooseRun(workspace, entry) {
  runChosen[workspace.name] = entry.key;
  showRunHead(entry);
  const last = sessionsOf(workspace, entry).at(-1);
  const ended = runEnded.get(runId(workspace, entry.key));
  if (runRequests.has(runId(workspace, entry.key))) {
    // Its output comes once it started.
  } else if (last) {
    showProcess(last.id, true, entry);
  } else if (ended) {
    $("process-out").replaceChildren(...ended.output);
    $("process-status").textContent = ended.text;
    hintDisplay($("process-out").textContent.slice(-2000));
  }
  renderRuns();
}

// The title, the log, and the error of an entry, with no Session below them.
function showRunHead(entry) {
  const id = runId(selected, entry.key);
  processView?.close();
  processView = null;
  $("run-title").textContent = entry.name;
  $("process-out").replaceChildren();
  $("run-out").textContent = runLogs.get(id) ?? "";
  $("run-display").hidden = true;
  $("process-status").textContent = runRequests.has(id)
    ? "preparing: what runs before it shows once that is through" : runErrors.get(id) ?? "";
  hintDisplay($("run-out").textContent);
}

// Offers the host's display where a program's output says that it found none.
function hintDisplay(text) {
  const w = workspaces.find((x) => x.name === selected?.name);
  if (!w || w.display) return;
  if (/Failed to initialize gtk|cannot open display|can't open display|could not connect to display|no DISPLAY\b|DISPLAY environment variable|neither WAYLAND_DISPLAY/i.test(text)) {
    $("run-display").hidden = false;
  }
}

async function loadRunnables() {
  const workspace = selected;
  if (!workspace) return;
  $("run-status").textContent = "reading .vscode …";
  let response, read;
  try {
    response = await fetch(`/api/v1/workspaces/${encodeURIComponent(workspace.name)}/run`);
    read = await response.json();
  } catch (e) {
    if (still(workspace)) $("run-status").textContent = `could not read the Workspace's tasks: ${e}`;
    return;
  }
  if (!still(workspace)) return;
  if (!response.ok) {
    $("run-status").textContent = read.error;
    runnables = [];
    renderRuns();
    return;
  }
  runInputs = read.inputs;
  const entry = (kind, name, about, inputs) => ({ key: `${kind}:${name}`, name, about, request: { [kind]: name }, inputs });
  runnables = [
    ...read.launches.map((l) => entry("launch", l.name, l.runs ? l.type : `${l.type}: its preLaunchTask alone`, l.inputs)),
    ...read.compounds.map((c) => entry("compound", c.name, `compound: ${c.configurations.join(", ")}`, c.inputs)),
    ...read.tasks.map((t) => entry("task", t.label, !t.runs ? "an extension of VS Code runs it" : t.background ? "background" : "", t.inputs)),
  ];
  $("run-status").textContent = runnables.length ? "" : "No launch configuration or task in .vscode.";
  await loadSessions();
  if (!still(workspace)) return;
  // The output of the one chosen before, or of one that runs.
  if (!processView && !$("run-title").textContent) {
    const entry = chosenRun() ?? runnables.find((e) => runState(workspace, e).state === "live");
    if (entry) chooseRun(workspace, entry);
  }
  renderRuns();
}

// The answers to the inputs of an entry, asked one by one, or null where the user gave up.
function askInputs(entry) {
  const inputs = {};
  for (const id of entry.inputs) {
    const input = runInputs.find((i) => i.id === id);
    const about = input?.description || id;
    const options = input?.options?.length ? ` (${input.options.join(", ")})` : "";
    const answer = window.prompt(`${about}${options}`, input?.default ?? "");
    if (answer === null) return null;
    if (input?.options?.length && !input.options.includes(answer)) {
      $("run-status").textContent = `'${answer}' is none of the options of ${id}`;
      return null;
    }
    inputs[id] = answer;
  }
  return inputs;
}

async function startRun(workspace, entry, again = null) {
  const id = runId(workspace, entry.key);
  if (runRequests.has(id)) return;
  $("run-status").textContent = "";
  const inputs = again ?? askInputs(entry);
  if (!inputs) return;
  const request = new AbortController();
  runRequests.set(id, request);
  runAnswers.set(id, inputs);
  runLogs.delete(id);
  runErrors.delete(id);
  runEnded.delete(id);
  runChosen[workspace.name] = entry.key;
  if (still(workspace)) {
    showRunHead(entry);
    renderRuns();
  }
  let sessions = [];
  try {
    // What it ran before and what ended goes, so that no ended Session piles up.
    const before = sessionsOf(workspace, entry, await fetchSessions(workspace));
    for (const s of before) if (s.exit) clearSession(workspace, s);
    const response = await fetch(`/api/v1/workspaces/${encodeURIComponent(workspace.name)}/run`, {
      method: "POST",
      headers: { "Content-Type": "application/json" },
      body: JSON.stringify({ ...entry.request, inputs }),
      signal: request.signal,
    });
    const answer = await response.json();
    runLogs.set(id, [answer.log ?? "", ...(answer.notes ?? []).map((n) => `brood: ${n}`),
      ...(answer.opened ?? []).map((u) => `brood: opened ${u} on the host`)].join("\n").trim());
    // A compound that failed names what it started before, which Stop then ends.
    sessions = answer.sessions ?? [];
    if (sessions.length) {
      const now = await fetchSessions(workspace);
      keepRun(workspace.name, entry.key, now.filter((s) => sessions.includes(s.id)).map(({ id, started }) => ({ id, started })));
    }
    if (!response.ok) throw new Error(answer.error);
  } catch (e) {
    runErrors.set(id, request.signal.aborted ? "stopped before it started" : e.message);
    // The status line soon tells of the Session that runs, so the log keeps the error.
    if (sessions.length) runLogs.set(id, `${runLogs.get(id) ?? ""}\nbrood: ${e.message}`.trim());
  }
  runRequests.delete(id);
  if (!still(workspace)) return;
  if (runChosen[workspace.name] === entry.key) {
    showRunHead(entry);
    if (sessions.length) showProcess(sessions.at(-1), true, entry);
    else if (!runErrors.has(id)) $("process-status").textContent = "done";
  }
  await loadSessions();
  renderRuns();
}

// Ends what an entry runs: what still runs before its main command, and what a compound started
// so far, by the end of the request; its Sessions by SIGTERM, then by SIGKILL where the user
// agrees. A background task it started first runs on, as in VS Code; that one has a Stop of its
// own. Answers whether nothing is left.
async function stopRun(workspace, entry) {
  const id = runId(workspace, entry.key);
  const request = runRequests.get(id);
  if (request) {
    request.abort();
    return true;
  }
  if (runStopping.has(id)) return false;
  runStopping.add(id);
  if (still(workspace)) renderRuns();
  let ended = true;
  try {
    for (const s of sessionsOf(workspace, entry, await fetchSessions(workspace)).filter((s) => !s.exit)) {
      if (!await endWith(workspace, s, "TERM")) ended = false;
    }
  } catch (e) {
    ended = false;
    alert(`${entry.name}: ${e}`);
  }
  runStopping.delete(id);
  if (still(workspace)) {
    await loadSessions();
    renderRuns();
  }
  return ended;
}

// Stops an entry and starts it again with the answers its inputs had. After a reload of the page
// they are asked again, before the stop, so that giving up there leaves it running.
async function restartRun(workspace, entry) {
  const inputs = runAnswers.get(runId(workspace, entry.key)) ?? askInputs(entry);
  if (inputs && await stopRun(workspace, entry)) await startRun(workspace, entry, inputs);
}

$("refresh-run").addEventListener("click", () => loadRunnables());
$("run-give-display").addEventListener("click", () => giveDisplay());

// The containers of the engine that Brood did not start: their list, kept live by their stream, and
// the facts, use, and logs of the one shown, which the user starts, stops, or removes there
// (API-foreign-containers-started-stopped-removed).

function watchContainers() {
  const socket = new WebSocket(`${wsBase}/api/v1/containers`);
  socket.addEventListener("message", (event) => {
    const message = JSON.parse(event.data);
    if (message.containers) {
      containers = message.containers;
      $("no-containers").textContent = "No other container.";
      renderContainers();
    } else if (message.error) {
      // The list stays, marked as stale, beside the engine's error.
      $("no-containers").textContent = message.error;
      $("no-containers").hidden = false;
      $("containers").classList.add("stale");
    }
  });
  socket.addEventListener("close", () => setTimeout(watchContainers, 2000));
}

// The Compose project a container belongs to, by the label Docker Compose and podman-compose
// set; `null` for one started alone.
function composeProject(c) {
  return c.labels?.["com.docker.compose.project"] ?? c.labels?.["io.podman.compose.project"] ?? null;
}

// The folder of the project a container was started for, by the label VS Code and the Dev Container
// CLI set; `null` for any other.
function projectFolder(c) {
  return c.labels?.["devcontainer.local_folder"] || null;
}

// The name the list shows first: that of the project's folder, since the engine makes up a random
// name for a Dev Container. In a Compose project, the container's own name says which one it is.
function shownName(c) {
  const folder = composeProject(c) ? null : projectFolder(c);
  return folder?.split(/[/\\]/).filter(Boolean).pop() ?? c.name;
}

// The list is built again only when a container comes, goes, or changes its state; a new count
// is written in place, so that the focus and a click in progress stay. Containers started alone
// come first, by the name shown; those of a Compose project follow under its name, folded where the user folded it.
let containersBuilt = "";
const foldedProjects = (() => {
  try {
    return new Set(JSON.parse(localStorage.getItem("brood.folded") ?? "[]"));
  } catch {
    return new Set();
  }
})();

// The sections of the sidebar fold as the projects do. No project is named with a colon, so a
// section's key meets none of theirs.
for (const section of document.querySelectorAll("#sidebar details.section")) {
  const key = `section:${section.dataset.section}`;
  section.open = !foldedProjects.has(key);
  section.addEventListener("toggle", () => {
    if (section.open !== foldedProjects.has(key)) return;
    if (section.open) foldedProjects.delete(key); else foldedProjects.add(key);
    localStorage.setItem("brood.folded", JSON.stringify([...foldedProjects]));
  });
}

function containerButton(c) {
  const name = shownName(c);
  const button = element(
    "button",
    { type: "button" },
    element("div", { className: "name" },
      element("span", { textContent: name }),
      element("span", { className: `state ${c.state}`, textContent: c.state })),
    ...(name === c.name ? [] : [element("div", { className: "own-name", textContent: c.name })]),
    element("div", { className: "usage" }),
  );
  button.dataset.id = c.id;
  button.addEventListener("click", () => showContainer(c.id));
  return element("li", {}, button);
}

function renderContainers() {
  $("no-containers").hidden = containers.length > 0;
  $("containers").classList.remove("stale");
  $("count-containers").textContent = runningOf(containers);
  const built = JSON.stringify(containers.map((c) => [c.id, c.name, c.image, c.state, composeProject(c), shownName(c)]));
  if (built !== containersBuilt) {
    containersBuilt = built;
    // The stream sorts by the container's own name, which stays the order of equal names.
    const alone = containers.filter((c) => !composeProject(c))
      .sort((a, b) => shownName(a).localeCompare(shownName(b), undefined, { sensitivity: "base" }));
    const projects = [...new Set(containers.map(composeProject).filter(Boolean))].sort();
    $("containers").replaceChildren(
      ...alone.map(containerButton),
      ...projects.map((project) => {
        const members = containers.filter((c) => composeProject(c) === project);
        const group = element(
          "details",
          { className: "project", open: !foldedProjects.has(project) },
          element("summary", {},
            element("span", { textContent: project }),
            element("span", { className: "muted", textContent: runningOf(members) })),
          element("ul", {}, ...members.map(containerButton)),
        );
        group.dataset.project = project;
        // A group built open fires a toggle too; only a change of the fold is written.
        group.addEventListener("toggle", () => {
          if (group.open !== foldedProjects.has(project)) return;
          if (group.open) foldedProjects.delete(project); else foldedProjects.add(project);
          localStorage.setItem("brood.folded", JSON.stringify([...foldedProjects]));
        });
        return element("li", {}, group);
      }),
    );
  }
  for (const button of $("containers").querySelectorAll("button[data-id]")) {
    const c = containers.find((x) => x.id === button.dataset.id);
    button.setAttribute("aria-current", String(c?.id === shownContainer));
    showMiniUsage(button.querySelector(".usage"), c?.usage);
  }
  // A folded group marks that it holds the container shown.
  for (const group of $("containers").querySelectorAll("details.project")) {
    const holds = containers.some((c) => c.id === shownContainer && composeProject(c) === group.dataset.project);
    group.classList.toggle("holds-current", holds);
  }
  if (shownContainer) renderContainer();
}

// The usage of a container in the list: CPU and memory as small bars, or the error of its count.
// The bar of the CPU fills at one CPU kept busy.
function showMiniUsage(box, u) {
  if (!u) return box.replaceChildren();
  if (u.error) return box.replaceChildren(element("span", { textContent: u.error }));
  const row = (label, kind, fraction, text) => element("div", { className: "mini" },
    element("span", { textContent: label }),
    element("div", { className: "bar-track" },
      element("div", {
        className: `bar-fill ${kind}`,
        style: `width: ${Math.min(100, Math.max(0, (fraction ?? 0) * 100)).toFixed(1)}%`,
      })),
    element("span", { textContent: text }));
  box.replaceChildren(
    row("CPU", "cpu", u.cpuPercent == null ? 0 : u.cpuPercent / 100,
      u.cpuPercent == null ? "–" : `${u.cpuPercent.toFixed(1)}%`),
    row("Mem", "memory", u.memory != null && u.memoryLimit ? u.memory / u.memoryLimit : 0,
      amount(u.memory)),
  );
}

function showContainer(id) {
  if (shownContainer !== id) {
    containerLogs?.close();
    containerLogs = null;
    logsAsked = 0;
    $("container-logs").replaceChildren();
    $("container-log-status").textContent = "";
  }
  shownContainer = id;
  showMiddle("container");
  render();
  renderContainers();
}

function leaveContainer() {
  containerLogs?.close();
  containerLogs = null;
  shownContainer = null;
  renderContainers();
}

function portText(p) {
  const inside = `${p.containerPort}/${p.protocol}`;
  return p.hostPort == null ? `${inside} (not published)` : `${p.hostIp ?? ""}:${p.hostPort} → ${inside}`;
}

// The facts and the use of the container shown, as its stream last told them; its logs are
// followed while it runs, and read once where it has stopped.
function renderContainer() {
  const c = containers.find((x) => x.id === shownContainer);
  if (!c) {
    $("container-state").textContent = "gone";
    $("container-state").className = "state";
    showContainerActions(null);
    $("container-storage").hidden = true;
    $("container-log-status").textContent = "The container is no longer there.";
    containerLogs?.close();
    return;
  }
  $("container-title").textContent = shownName(c);
  $("container-state").textContent = c.state;
  $("container-state").className = `state ${c.state}`;
  showContainerActions(c);
  const facts = [
    ["Name", shownName(c) === c.name ? null : c.name],
    ["Folder", projectFolder(c)],
    ["Compose", composeProject(c)],
    ["Service", c.labels?.["com.docker.compose.service"]],
    ["Image", c.image],
    ["Status", c.status],
    ["Created", c.created ? new Date(c.created * 1000).toLocaleString() : null],
    ["Ports", c.ports?.length ? c.ports.map(portText).join(", ") : "none"],
    ["Id", c.id.slice(0, 12)],
  ].filter(([, value]) => value);
  $("container-facts").replaceChildren(
    ...facts.flatMap(([name, value]) => [element("dt", { textContent: name }), element("dd", { textContent: value })]));
  showContainerUsage(c.state === "running" ? c.usage : null);
  showStorage($("container-storage"), c.id, storageUrl("containers", c.id));
  if (!containerLogs && (logsAsked === 0 || (c.state === "running" && Date.now() - logsAsked > 5000))) {
    followLogs(c.id);
  }
}

// The containers a request changes now, by id, so that none is asked twice.
const changingContainers = new Set();

// A container that runs, is paused, or restarts is stopped; any other is started or removed.
function showContainerActions(c) {
  const stops = c != null && active(c.state);
  $("container-stop").hidden = !stops;
  $("container-start").hidden = c == null || stops;
  $("container-remove").hidden = c == null || stops;
  for (const verb of ["start", "stop", "remove"]) {
    $(`container-${verb}`).disabled = c != null && changingContainers.has(c.id);
  }
}

// What a question calls a container: its name, and the project it belongs to.
function askedName(c) {
  const project = composeProject(c);
  const folder = projectFolder(c);
  const of = [
    project ? `Compose project ${project}` : null,
    folder ? `project folder ${folder}` : null,
  ].filter(Boolean).join(", ");
  return of ? `${c.name} (${of})` : c.name;
}

// Changes the container shown, after asking. A stop that would remove the container is asked
// again, since the engine removes one started with --rm (§7, §9).
async function changeContainer(verb) {
  const c = containers.find((x) => x.id === shownContainer);
  if (!c || changingContainers.has(c.id)) return;
  const name = askedName(c);
  const question = {
    start: `Start ${name}?`,
    stop: `Stop ${name}? Brood did not start it; what uses it loses it.`,
    remove: `Remove ${name}? The files in the container are lost. Its volumes stay.`,
  }[verb];
  if (!confirm(question)) return;
  const path = `/api/v1/containers/${encodeURIComponent(c.id)}`;
  const ask = (query = "") => verb === "remove"
    ? fetch(path, { method: "DELETE" })
    : fetch(`${path}/${verb}${query}`, { method: "POST" });
  changingContainers.add(c.id);
  renderContainers();
  try {
    let response = await ask();
    let answer = await response.json().catch(() => ({}));
    if (answer.removes) {
      if (!confirm(`${name} was started with --rm, so the stop removes it.\n\n`
        + "The files in it are lost, and so are its anonymous volumes with their data. Its named volumes stay.\n\nStop it all the same?")) return;
      response = await ask("?remove=true");
      answer = await response.json().catch(() => ({}));
    }
    // An alert, since the user may look at something else by now.
    if (!response.ok) {
      alert(`${c.name}: ${answer.error ?? `refused with ${response.status}`}`);
    } else if (verb === "remove" && shownContainer === c.id) {
      showMiddle("placeholder");
      $("placeholder").textContent = `${c.name} is removed.`;
      render();
    }
  } catch (e) {
    alert(`${c.name}: ${e}`);
  } finally {
    changingContainers.delete(c.id);
    renderContainers();
  }
}

for (const verb of ["start", "stop", "remove"]) {
  $(`container-${verb}`).addEventListener("click", () => changeContainer(verb));
}

function showContainerUsage(u) {
  $("container-usage").hidden = !u;
  if (!u) return;
  const bar = (id, fraction) => {
    $(id).style.width = `${Math.min(100, Math.max(0, (fraction ?? 0) * 100)).toFixed(1)}%`;
  };
  if (u.error) {
    $("container-cpu-text").textContent = u.error;
    $("container-memory-text").textContent = "";
    bar("container-cpu-bar", 0);
    bar("container-memory-bar", 0);
    return;
  }
  // The bar of the CPU fills at one CPU kept busy.
  $("container-cpu-text").textContent = u.cpuPercent == null ? "–" : `${u.cpuPercent.toFixed(1)}%`;
  bar("container-cpu-bar", u.cpuPercent == null ? 0 : u.cpuPercent / 100);
  $("container-memory-text").textContent = `${amount(u.memory)} / ${amount(u.memoryLimit)}`;
  bar("container-memory-bar", u.memory != null && u.memoryLimit ? u.memory / u.memoryLimit : 0);
}

// The logs of the container shown: its last lines, then each it writes. The view keeps the
// newest 2,000 pieces, and stays at the bottom unless the user scrolled up.
function followLogs(id) {
  const out = $("container-logs");
  if (logsAsked) out.replaceChildren();
  logsAsked = Date.now();
  $("container-log-status").textContent = "";
  const socket = new WebSocket(`${wsBase}/api/v1/containers/${encodeURIComponent(id)}/logs`);
  containerLogs = socket;
  socket.addEventListener("message", (event) => {
    if (shownContainer !== id) return;
    const message = JSON.parse(event.data);
    const atBottom = out.scrollTop + out.clientHeight >= out.scrollHeight - 4;
    if (message.stdout != null) {
      out.append(message.stdout);
    } else if (message.stderr != null) {
      out.append(element("span", { className: "stderr", textContent: message.stderr }));
    } else if (message.end) {
      $("container-log-status").textContent = "· not running";
    } else if (message.error) {
      $("container-log-status").textContent = `· ${message.error}`;
    }
    while (out.childNodes.length > 2000) out.firstChild.remove();
    if (atBottom) out.scrollTop = out.scrollHeight;
  });
  socket.addEventListener("close", () => {
    if (containerLogs === socket) containerLogs = null;
  });
}

// The volumes and networks of the engine, watched and never changed: their lists, kept live by
// their streams and grouped as the containers are, and the facts and users of the one shown
// (API-volumes-networks-watched-read-only).

function watchObjects(kind) {
  const socket = new WebSocket(`${wsBase}/api/v1/${kind}`);
  socket.addEventListener("message", (event) => {
    const message = JSON.parse(event.data);
    const none = $(`no-${kind}`);
    if (message[kind]) {
      engineObjects[kind] = message[kind];
      none.textContent = kind === "volumes" ? "No volume." : "No network.";
      renderObjects(kind);
    } else if (message.error) {
      // The list stays, marked as stale, beside the engine's error.
      none.textContent = message.error;
      none.hidden = false;
      $(kind).classList.add("stale");
    }
  });
  socket.addEventListener("close", () => setTimeout(() => watchObjects(kind), 2000));
}

// What the list shows right of a name: a volume's size, a network's kind.
function objectNote(kind, o) {
  if (kind === "networks") return o.driver;
  return o.size == null ? "" : amount(o.size);
}

function objectButton(kind, o) {
  const name = element("span", { textContent: o.name });
  const button = element(
    "button",
    { type: "button" },
    element("div", { className: "name" },
      name,
      element("span", { className: "usage", textContent: objectNote(kind, o) })),
  );
  if (o.brood) {
    name.append(" ", element("span", { className: "tag", textContent: "Brood" }));
  }
  button.dataset.name = o.name;
  button.addEventListener("click", () => {
    shownObject = { kind, name: o.name };
    showMiddle("object");
    render();
    renderContainers();
    renderObjects("volumes");
    renderObjects("networks");
  });
  return element("li", {}, button);
}

// The list is built again only when what it shows changes. Those started alone come first; those
// of a Compose project follow under its name, folded where the user folded them.
const objectsBuilt = { volumes: "", networks: "" };

function renderObjects(kind) {
  const items = engineObjects[kind];
  const list = $(kind);
  $(`no-${kind}`).hidden = items.length > 0;
  $(`count-${kind}`).textContent = items.length || "";
  list.classList.remove("stale");
  const built = JSON.stringify(items.map((o) => [o.name, o.brood, objectNote(kind, o), composeProject(o)]));
  if (built !== objectsBuilt[kind]) {
    objectsBuilt[kind] = built;
    const alone = items.filter((o) => !composeProject(o));
    const projects = [...new Set(items.map(composeProject).filter(Boolean))].sort();
    list.replaceChildren(
      ...alone.map((o) => objectButton(kind, o)),
      ...projects.map((project) => {
        const members = items.filter((o) => composeProject(o) === project);
        // The fold of a project's volumes is kept apart from that of its containers.
        const key = `${kind}:${project}`;
        const group = element(
          "details",
          { className: "project", open: !foldedProjects.has(key) },
          element("summary", {},
            element("span", { textContent: project }),
            element("span", { className: "muted", textContent: String(members.length) })),
          element("ul", {}, ...members.map((o) => objectButton(kind, o))),
        );
        group.dataset.project = project;
        group.addEventListener("toggle", () => {
          if (group.open !== foldedProjects.has(key)) return;
          if (group.open) foldedProjects.delete(key); else foldedProjects.add(key);
          localStorage.setItem("brood.folded", JSON.stringify([...foldedProjects]));
        });
        return element("li", {}, group);
      }),
    );
  }
  const shown = shownObject?.kind === kind ? shownObject.name : null;
  for (const button of list.querySelectorAll("button[data-name]")) {
    button.setAttribute("aria-current", String(button.dataset.name === shown));
  }
  for (const group of list.querySelectorAll("details.project")) {
    const holds = items.some((o) => o.name === shown && composeProject(o) === group.dataset.project);
    group.classList.toggle("holds-current", holds);
  }
  if (shownObject?.kind === kind) renderObject();
}

// A time as the engine writes it, for people. Its fraction is cut to milliseconds, which every
// browser parses; Docker writes nanoseconds.
function engineTime(text) {
  if (!text) return null;
  const time = new Date(text.replace(/(\.\d{3})\d+/, "$1"));
  return Number.isNaN(time.getTime()) ? text : time.toLocaleString();
}

// The facts and users of the volume or network shown. A container Brood did not start is shown
// on a click; a Workspace or a helper is named only.
function renderObject() {
  const { kind, name } = shownObject;
  const o = engineObjects[kind].find((x) => x.name === name);
  $("object-title").textContent = name;
  $("object-kind").textContent = kind === "volumes" ? "Volume" : "Network";
  if (!o) {
    $("object-facts").replaceChildren(element("dt", { textContent: "State" }),
      element("dd", { textContent: "no longer there" }));
    $("object-users").replaceChildren();
    return;
  }
  const facts = kind === "volumes"
    ? [
      ["Compose", composeProject(o)],
      ["Size", o.size == null ? "not measured" : amount(o.size)],
      ["Driver", o.driver],
      ["Scope", o.scope],
      ["Mount point", o.mountpoint],
      ["Created", engineTime(o.created)],
      ["Created by", o.brood ? "Brood" : null],
    ]
    : [
      ["Compose", composeProject(o)],
      ["Driver", o.driver],
      ["Scope", o.scope],
      ["Subnets", o.subnets.map((n) => n.gateway ? `${n.subnet} (gateway ${n.gateway})` : n.subnet).join(", ") || "none"],
      ["Internal", o.internal ? "yes" : null],
      ["Created", engineTime(o.created)],
      ["Id", o.id.slice(0, 12)],
    ];
  $("object-facts").replaceChildren(
    ...facts.filter(([, value]) => value)
      .flatMap(([label, value]) => [element("dt", { textContent: label }), element("dd", { textContent: value })]));
  const users = o.containers.map((c) => {
    if (c.brood) {
      return element("li", {}, element("span", { textContent: c.name }),
        " ", element("span", { className: "tag", textContent: "Brood" }));
    }
    const known = containers.find((x) => x.id === c.id);
    const name = known ? shownName(known) : c.name;
    const text = name === c.name ? name : `${name} (${c.name})`;
    const link = element("button", { type: "button", className: "link", textContent: text });
    link.addEventListener("click", () => showContainer(c.id));
    return element("li", {}, link);
  });
  $("object-users").replaceChildren(
    ...(users.length ? users : [element("li", { className: "muted", textContent: "No container." })]));
}

watch();
watchContainers();
watchObjects("volumes");
watchObjects("networks");
pollUsage();
askCpus();
pollDisks();
