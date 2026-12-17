// The web UI of `brood serve`: one client of the API in docs/API.md, and of nothing else
// (API-ui-through-local-http-api). The page's own requests carry the token by the cookie the
// first page set.

import { Terminal } from "/vendor/xterm.mjs";
import { FitAddon } from "/vendor/addon-fit.mjs";
import { render as markdown } from "/markdown.js";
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
// fails is not asked again at once (API-foreign-containers-watched-read-only).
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
  $("empty").hidden = workspaces.length > 0;
  $("count-workspaces").textContent = runningOf(workspaces);
  list.replaceChildren(
    ...workspaces.map((w) => {
      const button = element(
        "button",
        { type: "button" },
        element("div", { className: "name" },
          element("span", { textContent: w.name }),
          element("span", { className: `state ${w.state}`, textContent: w.state })),
        element("div", { className: "source", textContent: w.source }),
        ...(w.state === "running" ? [element("div", {
          className: "usage",
          textContent: usage[w.name] ? usageLine(usage[w.name]) : "",
        })] : []),
      );
      button.setAttribute("aria-current", String(w.name === selected?.name && !shownContainer && !shownObject));
      button.dataset.name = w.name;
      button.addEventListener("click", () => select(w));
      return element("li", {}, button);
    }),
  );
  renderDetails();
  // A locked Workspace that runs again opens, while the user still looks at it.
  const again = locked && !$("workspace").hidden && workspaces.find((w) => w.name === selected?.name);
  if (again && again.state === "running") select(again);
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
  const at = $("menu-button").getBoundingClientRect();
  Object.assign($("menu").style, { position: "fixed", inset: "auto", left: `${at.left}px`, top: `${at.bottom + 4}px` });
});

// The middle shows one of four: the placeholder, the start of a Workspace, the Workspace, or a
// container Brood did not start.
function showMiddle(which) {
  $("placeholder").hidden = which !== "placeholder";
  $("new-workspace").hidden = which !== "new";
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
  // A start opens its Workspace only while the user still looks at it.
  if (which !== "new") startedName = null;
}

$("new").addEventListener("click", () => {
  showMiddle("new");
  $("details").hidden = true;
  $("clone-from").focus();
});

function watch() {
  const socket = new WebSocket(`${wsBase}/api/v1/events`);
  socket.addEventListener("open", () => { connection.textContent = "live"; });
  socket.addEventListener("message", (event) => {
    const message = JSON.parse(event.data);
    if (message.workspaces) {
      connection.textContent = "live";
      connection.title = "";
      workspaces = message.workspaces;
      render();
      // A Workspace the page just started opens once the list shows it running.
      const started = workspaces.find((w) => w.name === startedName && w.state === "running");
      if (started && !$("new-workspace").hidden) {
        startedName = null;
        select(started);
      }
    } else if (message.error) {
      connection.textContent = "engine error";
      connection.title = message.error;
    }
  });
  socket.addEventListener("close", () => {
    connection.textContent = "reconnecting";
    setTimeout(watch, 2000);
  });
}

// Starting a Workspace, with its phases as they begin.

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

// The name of the Workspace the page started last, until the list shows it running.
let startedName = null;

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
  // What holds without a choice: a Git URL never gets a login unasked.
  const logins = hostSettings["logins.default"]?.value ?? "host";
  $("logins-default").textContent = url ? "As usual: none for a Git URL"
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
  const button = event.target.querySelector("button[type=submit]");
  const phases = $("phases");
  phases.replaceChildren();
  button.disabled = true;
  const socket = new WebSocket(`${wsBase}/api/v1/start`);
  let ended = false;
  socket.addEventListener("open", () => {
    socket.send(JSON.stringify({
      source: url || folder,
      into: url && folder !== filledIn ? folder : null,
      logins: $("logins").value || null,
      display: $("display").checked,
    }));
  });
  socket.addEventListener("message", (event) => {
    const message = JSON.parse(event.data);
    if (message.phase === "output") {
      // A command's output, as it comes, in one block below its phase.
      let block = phases.lastElementChild;
      if (!block || block.tagName !== "PRE") {
        block = element("pre", { className: "output" });
        phases.append(block);
      }
      block.textContent += message.detail ?? "";
    } else if (message.phase) {
      const text = phaseNames[message.phase] ?? message.phase;
      phases.append(element("li", { textContent: message.detail ? `${text} · ${message.detail}` : text }));
    } else if (message.done) {
      ended = true;
      phases.append(element("li", { textContent: `${message.done.name} is ${message.done.outcome === "running" ? "running already" : "running"}` }));
      $("clone-from").value = "";
      $("folder").value = "";
      fillIn();
      const running = workspaces.find((w) => w.name === message.done.name && w.state === "running");
      if (running) { if (!$("new-workspace").hidden) select(running); } else startedName = message.done.name;
    } else if (message.error) {
      ended = true;
      phases.append(element("li", { className: "error", textContent: message.error }));
    }
  });
  socket.addEventListener("close", () => {
    button.disabled = false;
    if (!ended) phases.append(element("li", { className: "error", textContent: "the start stopped without a result" }));
  });
});

// The selected Workspace and its tabs.

function select(workspace) {
  const stopped = workspace.state !== "running";
  // One that stopped while it was open keeps what its tabs show.
  if (stopped && still(workspace) && !$("workspace").hidden) return;
  // What one that stopped ran is gone, so that it opens with a new shell.
  if (stopped || !still(workspace)) {
    // Each Workspace keeps the prompt not yet sent.
    if (selected) drafts[selected.name] = $("prompt-text").value;
    $("prompt-text").value = drafts[workspace.name] ?? "";
    session?.close();
    session = null;
    processView?.close();
    processView = null;
    $("process-out").replaceChildren();
    $("process-status").textContent = "";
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
  $("workspace").classList.toggle("locked", locked);
  $("locked-note").hidden = !locked;
  for (const tab of document.querySelectorAll('[role="tab"]')) tab.disabled = locked;
  showMiddle("workspace");
  render();
  $("title").textContent = workspace.name;
  status.textContent = workspace.source;
  if (locked) {
    $("locked-note").textContent = `${workspace.name} is ${workspace.state}; start it again to open it.`;
    return;
  }
  if (detailsWanted) loadSessions();
  renderChat();
  fitPrompt();
  // A new shell; a Session that runs on is opened from the column of Sessions, so that the page
  // takes over no client's Session unasked.
  if (!session) openTerminal({});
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
    // A hidden tab has no height to scroll; it shows its newest message when it opens.
    if (tab.dataset.tab === "claude") $("chat").scrollTop = $("chat").scrollHeight;
  });
}

$("open-shell").addEventListener("click", () => openTerminal({}));
$("open-claude").addEventListener("click", () => openTerminal({ claude: true }));

// A terminal: the login shell, Claude Code in the Workspace's folder, or a terminal Session that
// runs. Closing it, or the page, detaches; the Session runs on.

function openTerminal({ claude = false, session: attach = null, watch = false } = {}) {
  const workspace = selected;
  session?.close();
  pane.replaceChildren();
  const what = attach ? `${watch ? "watching " : ""}Session ${attach}` : claude ? "Claude Code" : "shell";
  status.textContent = `${what} · connecting`;

  const terminal = new Terminal({ cursorBlink: settings.terminalBlink, fontSize: settings.terminalSize });
  const fit = new FitAddon();
  terminal.loadAddon(fit);
  terminal.open(pane);
  fit.fit();

  const url = `${wsBase}/api/v1/workspaces/${encodeURIComponent(workspace.name)}/terminal`
    + `?rows=${terminal.rows}&cols=${terminal.cols}${claude ? "&claude=true" : ""}`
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
      status.textContent = `${what === `Session ${id}` ? what : `${what}, Session ${id}`} · ${workspace.source}`;
      return;
    }
    ended = true;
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
    restyle() {
      terminal.options.cursorBlink = settings.terminalBlink;
      terminal.options.fontSize = settings.terminalSize;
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

// Whether `workspace` is still the one selected, so that a late answer writes nowhere else.
function still(workspace) {
  return selected?.name === workspace.name;
}

// Claude Code as a chat: each prompt runs it headless and answers as JSON, and each next prompt
// resumes the conversation by the id the last answer gave. The browser keeps each Workspace's
// chat, its last 100 messages, so that a reload or a switch shows it again.

const chats = {};
// The Workspaces whose prompt Claude Code works on now.
const pending = new Set();
// The prompt typed but not sent, by Workspace name.
const drafts = {};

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

function renderChat() {
  if (!selected) return;
  const name = selected.name;
  const chat = chatOf(name);
  const nodes = chat.messages.map((m) => {
    if (m.role === "user") {
      return element("div", { className: "message user" },
        element("div", { className: "bubble", textContent: m.text }));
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
      element("span", { className: "dots", textContent: "Claude Code is working" })));
  }
  $("messages").replaceChildren(...nodes);
  $("chat-empty").hidden = nodes.length > 0;
  $("prompt").querySelector("button").disabled = pending.has(name);
  $("chat").scrollTop = $("chat").scrollHeight;
}

// What one run of Claude Code answered, as a message of the chat; the conversation's id where
// it gave one.
function reply(answer, chat) {
  const how = answer.exit.signal ? `signal ${answer.exit.signal}` : `status ${answer.exit.code}`;
  const stderr = answer.stderr.trim();
  if (answer.exit.code === 127) {
    return { role: "error", text: "Claude Code did not start; is it installed in the Workspace?", stderr };
  }
  let result = null;
  try {
    result = JSON.parse(answer.stdout);
  } catch {
    result = null;
  }
  if (result && (typeof result.result === "string" || result.subtype)) {
    if (result.session_id) chat.conversation = result.session_id;
    const meta = [`Session ${answer.session}`];
    if (result.duration_ms != null) meta.push(`${(result.duration_ms / 1000).toFixed(1)} s`);
    if (result.num_turns != null) meta.push(`${result.num_turns} turns`);
    if (result.total_cost_usd != null) meta.push(`$${result.total_cost_usd.toFixed(4)}`);
    // `subtype` names a failed run as `error_…`; `is_error` says it where Claude Code sets it.
    const failed = result.is_error === true || String(result.subtype ?? "").startsWith("error");
    // A run stopped short, such as by its limit of turns, may give no result.
    const text = typeof result.result === "string" && result.result
      ? result.result : `Claude Code stopped without a result (${result.subtype ?? "no subtype"}).`;
    return { role: failed ? "error" : "assistant", text, meta: meta.join(" · "), stderr };
  }
  const ok = answer.exit.code === 0 && !answer.exit.signal;
  const text = answer.stdout.trim()
    || (chat.conversation && !ok
      ? "Claude Code could not go on with this conversation; New chat starts another."
      : "Claude Code printed nothing.");
  return {
    role: ok ? "assistant" : "error",
    text: text + (answer.truncated ? "\n\n[the output was cut at 4 MiB per stream]" : ""),
    meta: `Session ${answer.session} · ended with ${how}`,
    stderr,
  };
}

$("prompt").addEventListener("submit", async (event) => {
  event.preventDefault();
  const workspace = selected;
  const text = $("prompt-text").value.trim();
  if (!workspace || !text || pending.has(workspace.name)) return;
  const chat = chatOf(workspace.name);
  chat.messages.push({ role: "user", text });
  saveChat(workspace.name, chat);
  $("prompt-text").value = "";
  fitPrompt();
  pending.add(workspace.name);
  renderChat();
  const args = ["--output-format", "json", ...(chat.conversation ? ["--resume", chat.conversation] : [])];
  let message;
  try {
    const response = await fetch(`/api/v1/workspaces/${encodeURIComponent(workspace.name)}/claude`, {
      method: "POST",
      headers: { "Content-Type": "application/json" },
      body: JSON.stringify({ prompt: text, args }),
    });
    const answer = await response.json();
    message = response.ok
      ? reply(answer, chat)
      : { role: "error", text: answer.error ?? `refused with ${response.status}` };
  } catch (e) {
    message = { role: "error", text: String(e) };
  }
  pending.delete(workspace.name);
  chat.messages.push(message);
  saveChat(workspace.name, chat);
  if (still(workspace)) renderChat();
});

$("new-chat").addEventListener("click", () => {
  if (!selected) return;
  chats[selected.name] = { conversation: null, messages: [] };
  saveChat(selected.name, chats[selected.name]);
  renderChat();
  $("prompt-text").focus();
});

// Enter sends; Shift+Enter, or Enter while a word is still composed, adds a line.
$("prompt-text").addEventListener("keydown", (event) => {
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
  if (!response.ok) throw new Error(answer.error ?? `refused with ${response.status}`);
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
  let listed;
  try {
    listed = await fetchSessions(workspace);
  } catch (e) {
    if (still(workspace)) $("no-sessions").textContent = String(e);
    return;
  }
  if (!still(workspace)) return;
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
        tool(`End Session ${s.id}`, '<path d="M4 4l8 8M12 4l-8 8"/>', () => endSession(workspace, s), Boolean(s.exit), "end")));
  }));
}

$("refresh-sessions").addEventListener("click", () => loadSessions());

// Ends a Session by its id with SIGTERM, after asking (API-sessions-resume-where-stopped §7).
async function endSession(workspace, info) {
  const what = info.command.length ? info.command.join(" ") : "the login shell";
  if (!confirm(`End Session ${info.id} (${what})?`)) return;
  const response = await fetch(
    `/api/v1/workspaces/${encodeURIComponent(workspace.name)}/sessions/${info.id}/kill`,
    { method: "POST" });
  if (!response.ok) {
    const answer = await response.json().catch(() => ({}));
    // An alert, since the next poll of the list would clear a line beneath it.
    alert(`Session ${info.id} did not end: ${answer.error ?? `refused with ${response.status}`}`);
    return;
  }
  sessionsShown = "";
  setTimeout(loadSessions, 500);
}
setInterval(() => {
  if (selected && !$("details").hidden && !document.hidden) loadSessions();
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
    openTerminal({ session: info.id, watch });
  } else {
    document.querySelector('[role="tab"][data-tab="run"]').click();
    showProcess(info.id, watch);
  }
}

// A process Session in the tab Run: its kept output, then what it prints, then its exit.
function showProcess(id, watch = false) {
  const workspace = selected;
  processView?.close();
  const out = $("process-out");
  out.replaceChildren();
  $("process-status").textContent = `Session ${id} · connecting`;
  const socket = new WebSocket(
    `${wsBase}/api/v1/workspaces/${encodeURIComponent(workspace.name)}/process?session=${id}${watch ? "&watch=true" : ""}`);
  let ended = false;
  socket.addEventListener("message", (event) => {
    const message = JSON.parse(event.data);
    if (message.session !== undefined) {
      $("process-status").textContent = `Session ${id} · attached`;
    } else if (message.stdout !== undefined) {
      out.append(message.stdout);
    } else if (message.stderr !== undefined) {
      out.append(element("span", { className: "stderr", textContent: message.stderr }));
    } else if (message.exit) {
      ended = true;
      const how = message.exit.signal ? `signal ${message.exit.signal}` : `status ${message.exit.code}`;
      $("process-status").textContent = `Session ${id} ended with ${how}`;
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

// The removal of a Workspace: its container goes with what runs in it; its source stays.

$("remove-workspace").addEventListener("click", async () => {
  const workspace = selected;
  $("menu").hidePopover();
  if (!workspace) return;
  if (!confirm(`Remove ${workspace.name}? Its container goes; ${workspace.source} stays.`)) return;
  const path = `/api/v1/workspaces/${encodeURIComponent(workspace.name)}`;
  let response = await fetch(path, { method: "DELETE" });
  if (response.status === 409) {
    const answer = await response.json();
    const running = answer.sessions
      .map((s) => `  ${s.id}  ${s.kind}  ${s.command.length ? s.command.join(" ") : "(login shell)"}`)
      .join("\n");
    if (!confirm(`Sessions run in ${workspace.name}:\n${running}\n\nRemove it with them?`)) return;
    response = await fetch(`${path}?force=true`, { method: "DELETE" });
  }
  if (!response.ok) {
    const answer = await response.json().catch(() => ({}));
    status.textContent = answer.error ?? `the removal was refused with ${response.status}`;
    return;
  }
  // Its chat goes with it: a new Workspace of the same name starts without it.
  delete chats[workspace.name];
  delete drafts[workspace.name];
  localStorage.removeItem(chatKey(workspace.name));
  if (!still(workspace)) return;
  session?.close();
  session = null;
  processView?.close();
  processView = null;
  selected = null;
  showMiddle("placeholder");
  $("placeholder").textContent = `${workspace.name} is removed; \`brood up ${workspace.source}\` brings it back.`;
  render();
});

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

// The tab Run: the Workspace's VS Code tasks and launch configurations, each run as a process
// Session shown below them (API-vscode-runs-with-aliases §7).

let runInputs = [];

async function loadRunnables() {
  const workspace = selected;
  if (!workspace) return;
  $("run-status").textContent = "reading .vscode …";
  let response, listed;
  try {
    response = await fetch(`/api/v1/workspaces/${encodeURIComponent(workspace.name)}/run`);
    listed = await response.json();
  } catch (e) {
    $("run-status").textContent = `could not read the Workspace's tasks: ${e}`;
    return;
  }
  if (selected?.name !== workspace.name) return;
  if (!response.ok) {
    $("run-status").textContent = listed.error;
    $("run-tasks").replaceChildren();
    $("run-launches").replaceChildren();
    return;
  }
  runInputs = listed.inputs;
  $("run-status").textContent = "";
  const item = (text, about, request, inputs) => {
    const button = element("button", { type: "button", textContent: text, title: about });
    button.addEventListener("click", () => runOne(request, inputs));
    return element("li", {}, button, about ? element("span", { className: "muted", textContent: ` ${about}` }) : "");
  };
  $("run-tasks").replaceChildren(
    ...listed.tasks.map((t) => item(t.label, !t.runs ? "an extension of VS Code runs it" : t.background ? "background" : "", { task: t.label }, t.inputs)),
  );
  $("run-launches").replaceChildren(
    ...listed.launches.map((l) => item(l.name, l.runs ? l.type : `${l.type}: its preLaunchTask alone`, { launch: l.name }, l.inputs)),
    ...listed.compounds.map((c) => item(c.name, `compound: ${c.configurations.join(", ")}`, { compound: c.name }, c.inputs)),
  );
}

async function runOne(request, needed) {
  const workspace = selected;
  const inputs = {};
  for (const id of needed) {
    const input = runInputs.find((i) => i.id === id);
    const about = input?.description || id;
    const options = input?.options?.length ? ` (${input.options.join(", ")})` : "";
    const answer = window.prompt(`${about}${options}`, input?.default ?? "");
    if (answer === null) return;
    if (input?.options?.length && !input.options.includes(answer)) {
      $("run-status").textContent = `'${answer}' is none of the options of ${id}`;
      return;
    }
    inputs[id] = answer;
  }
  $("run-status").textContent = "running …";
  $("run-out").textContent = "";
  let response, answer;
  try {
    response = await fetch(`/api/v1/workspaces/${encodeURIComponent(workspace.name)}/run`, {
      method: "POST",
      headers: { "Content-Type": "application/json" },
      body: JSON.stringify({ ...request, inputs }),
    });
    answer = await response.json();
  } catch (e) {
    $("run-status").textContent = `the run failed: ${e}`;
    return;
  }
  if (selected?.name !== workspace.name) return;
  const lines = [answer.log ?? "", ...(answer.notes ?? []).map((n) => `brood: ${n}`), ...(answer.opened ?? []).map((u) => `brood: opened ${u} on the host`)];
  $("run-out").textContent = lines.join("\n").trim();
  if (!response.ok) {
    $("run-status").textContent = answer.error;
    return;
  }
  $("run-status").textContent = answer.sessions?.length ? `started Session ${answer.sessions.join(", ")}` : "done";
  if (answer.sessions?.length) {
    showProcess(answer.sessions[answer.sessions.length - 1], true);
  }
}

$("refresh-run").addEventListener("click", () => loadRunnables());

// The containers of the engine that Brood did not start, watched and never changed: their list,
// kept live by their stream, and the facts, use, and logs of the one shown
// (API-foreign-containers-watched-read-only).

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
    $("container-storage").hidden = true;
    $("container-log-status").textContent = "The container is no longer there.";
    containerLogs?.close();
    return;
  }
  $("container-title").textContent = shownName(c);
  $("container-state").textContent = c.state;
  $("container-state").className = `state ${c.state}`;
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
