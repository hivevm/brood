// The web UI of `brood serve`: one client of the API in docs/API.md, and of nothing else
// (API-ui-through-local-http-api). The page's own requests carry the token by the cookie the
// first page set.

import { Terminal } from "/vendor/xterm.mjs";
import { FitAddon } from "/vendor/addon-fit.mjs";

const $ = (id) => document.getElementById(id);
const list = $("workspaces");
const connection = $("connection");
const pane = $("terminal");
const status = $("status");

const wsBase = `${location.protocol === "https:" ? "wss" : "ws"}://${location.host}`;
let workspaces = [];
let selected = null;
// What each running Workspace uses, by name, and the selected one's in full (API-workspace-usage).
let usage = {};
// The terminal on the page, and the process Session shown in the Sessions tab.
let session = null;
let processView = null;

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

// The list of Workspaces, kept live by the events stream.

function render() {
  $("empty").hidden = workspaces.length > 0;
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
      button.setAttribute("aria-current", String(w.name === selected?.name));
      button.dataset.name = w.name;
      button.addEventListener("click", () => select(w));
      return element("li", {}, button);
    }),
  );
  renderDetails();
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

// The middle shows one of three: the placeholder, the start of a Workspace, or the Workspace.
function showMiddle(which) {
  $("placeholder").hidden = which !== "placeholder";
  $("new-workspace").hidden = which !== "new";
  $("workspace").hidden = which !== "workspace";
  $("new").setAttribute("aria-current", String(which === "new"));
  // A start opens its Workspace only while the user still looks at it.
  if (which !== "new") startedName = null;
}

$("new").addEventListener("click", () => {
  showMiddle("new");
  $("details").hidden = true;
  $("source").focus();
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
  "logins-withheld": "Without the host's logins",
  "selinux-off": "Without SELinux separation",
  "running-command": "Running",
  creating: "Creating the container",
  starting: "Starting the container",
  "giving-clone": "Giving the clone to its user",
  placing: "Placing the Brood Server",
  "installing-claude": "Installing Claude Code",
};

// The name of the Workspace the page started last, until the list shows it running.
let startedName = null;

$("start").addEventListener("submit", (event) => {
  event.preventDefault();
  const button = event.target.querySelector("button");
  const phases = $("phases");
  phases.replaceChildren();
  button.disabled = true;
  const socket = new WebSocket(`${wsBase}/api/v1/start`);
  let ended = false;
  socket.addEventListener("open", () => {
    socket.send(JSON.stringify({
      source: $("source").value.trim(),
      into: $("into").value.trim() || null,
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
      $("source").value = "";
      $("into").value = "";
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
  if (workspace.state !== "running") {
    if (!selected || !$("new-workspace").hidden) {
      $("placeholder").textContent = `${workspace.name} is ${workspace.state}; start it again to open it.`;
      showMiddle("placeholder");
    }
    return;
  }
  if (selected?.name !== workspace.name) {
    session?.close();
    session = null;
    processView?.close();
    processView = null;
    $("process-out").replaceChildren();
    $("process-status").textContent = "";
    $("claude-out").textContent = "";
    $("claude-status").textContent = "";
    $("content").textContent = "";
    $("entries").replaceChildren();
    $("crumbs").replaceChildren();
    $("session-list").replaceChildren();
    $("sessions").tBodies[0].replaceChildren();
    $("no-sessions").textContent = "";
    sessionsShown = "";
    showUsageDetail(null);
  }
  selected = workspace;
  showMiddle("workspace");
  render();
  $("title").textContent = workspace.name;
  status.textContent = workspace.source;
  if (detailsWanted) loadSessions();
  // A new shell; a Session that runs on is opened from the Sessions tab, so that the page takes
  // over no client's Session unasked.
  if (!session) openTerminal({});
  if (current() === "files") browse(null);
  if (current() === "sessions" && !detailsWanted) loadSessions();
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
    if (tab.dataset.tab === "sessions") loadSessions();
    if (tab.dataset.tab === "run") loadRunnables();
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

  const terminal = new Terminal({ cursorBlink: true, fontSize: 14 });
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
    close() {
      ended = true;
      observer.disconnect();
      socket.close();
      terminal.dispose();
    },
  };
}

// Whether `workspace` is still the one selected, so that a late answer writes nowhere else.
function still(workspace) {
  return selected?.name === workspace.name;
}

// Claude Code, headless with a prompt.

$("prompt").addEventListener("submit", async (event) => {
  event.preventDefault();
  const workspace = selected;
  const button = event.target.querySelector("button");
  button.disabled = true;
  $("claude-status").textContent = "Claude Code is working …";
  $("claude-out").textContent = "";
  try {
    const response = await fetch(`/api/v1/workspaces/${encodeURIComponent(workspace.name)}/claude`, {
      method: "POST",
      headers: { "Content-Type": "application/json" },
      body: JSON.stringify({ prompt: $("prompt-text").value }),
    });
    const answer = await response.json();
    if (!still(workspace)) return;
    if (!response.ok) {
      $("claude-status").textContent = answer.error ?? `refused with ${response.status}`;
      return;
    }
    const how = answer.exit.signal ? `signal ${answer.exit.signal}` : `status ${answer.exit.code}`;
    $("claude-status").textContent = answer.exit.code === 127
      ? "Claude Code did not start; is it installed in the Workspace?"
      : `Claude Code, Session ${answer.session}, ended with ${how}`;
    $("claude-out").textContent = answer.stdout + (answer.stderr ? `\n${answer.stderr}` : "")
      + (answer.truncated ? "\n[the output was cut at 4 MiB per stream]" : "");
  } catch (e) {
    if (still(workspace)) $("claude-status").textContent = String(e);
  } finally {
    button.disabled = false;
  }
});

// Ctrl+Enter, or Cmd+Enter, runs the prompt; Enter alone starts a new line.
$("prompt-text").addEventListener("keydown", (event) => {
  if (event.key === "Enter" && (event.ctrlKey || event.metaKey)) {
    event.preventDefault();
    $("prompt").requestSubmit();
  }
});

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

// Asks for the Sessions once and shows them both in the tab Sessions and in the details column.
async function loadSessions() {
  const workspace = selected;
  if (!workspace) return;
  if (!$("sessions").tBodies[0].childElementCount) $("sessions-status").textContent = "loading …";
  let listed;
  try {
    listed = await fetchSessions(workspace);
  } catch (e) {
    if (still(workspace)) {
      $("sessions-status").textContent = String(e);
      $("no-sessions").textContent = String(e);
    }
    return;
  }
  if (!still(workspace)) return;
  $("sessions-status").textContent = listed.length ? "" : "No Session runs.";
  $("no-sessions").textContent = listed.length ? "" : "No Session runs.";
  // The column's list is built again only when it changed, so that a focus or a click stays.
  const shown = JSON.stringify(listed.map((s) => [s.id, s.kind, s.exit, s.attached, s.command]));
  if (shown !== sessionsShown) {
    sessionsShown = shown;
    $("session-list").replaceChildren(...listed.map((s) => {
      const open = element("button", { type: "button", title: `${s.attached && !s.exit ? "Watch" : "Open"} Session ${s.id}` },
        element("span", { className: `state ${s.exit ? "exited" : "running"}` }),
        element("span", { className: "what", textContent: s.command.length ? s.command.join(" ") : "(login shell)" }),
        element("span", { className: "muted", textContent: `#${s.id} ${s.kind}` }));
      open.addEventListener("click", () => {
        if (s.kind !== "terminal") document.querySelector('[role="tab"][data-tab="sessions"]').click();
        // A Session another client holds is watched, so that one click takes nothing over.
        openSession(s, s.attached && !s.exit);
      });
      return element("li", { title: sessionState(s) }, open);
    }));
  }
  const now = Math.floor(Date.now() / 1000);
  const rows = listed.map((s) => {
    const state = sessionState(s);
    const open = element("button", { type: "button", textContent: "Open" });
    open.addEventListener("click", () => openSession(s, false));
    const watch = element("button", { type: "button", textContent: "Watch", disabled: Boolean(s.exit) });
    watch.addEventListener("click", () => openSession(s, true));
    const end = element("button", { type: "button", textContent: "End", disabled: Boolean(s.exit) });
    end.addEventListener("click", () => endSession(workspace, s));
    return element("tr", {},
      element("td", { textContent: String(s.id) }),
      element("td", { textContent: s.kind }),
      element("td", { textContent: state }),
      element("td", { textContent: `${s.attached ? "yes" : "no"}${s.watchers ? ` · ${s.watchers} watching` : ""}` }),
      element("td", { textContent: ago(Math.max(0, now - s.started)) }),
      element("td", { className: "command", textContent: s.command.length ? s.command.join(" ") : "(login shell)" }),
      element("td", {}, open, " ", watch, " ", end));
  });
  $("sessions").tBodies[0].replaceChildren(...rows);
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
    $("sessions-status").textContent = answer.error ?? `refused with ${response.status}`;
    return;
  }
  setTimeout(loadSessions, 500);
}
setInterval(() => {
  if (selected && (current() === "sessions" || !$("details").hidden) && !document.hidden) loadSessions();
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
    showProcess(info.id, watch);
  }
}

// A process Session in the Sessions tab: its kept output, then what it prints, then its exit.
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

// One round: the list's counts, the selected Workspace's in full, and Brood's own processes.
// The next round starts 5 seconds after this one ends.
async function pollUsage() {
  if (document.visibilityState === "visible") {
    const answer = async (url) => {
      try {
        const response = await fetch(url);
        return response.ok ? await response.json() : null;
      } catch {
        return null;
      }
    };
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

function size(bytes) {
  if (bytes < 1024) return `${bytes} B`;
  if (bytes < 1024 * 1024) return `${(bytes / 1024).toFixed(1)} KiB`;
  return `${(bytes / 1024 / 1024).toFixed(1)} MiB`;
}

// The tab Run: the Workspace's VS Code tasks and launch configurations, each run as a process
// Session shown in the tab Sessions (API-vscode-runs-with-aliases §7).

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
    document.querySelector('[role="tab"][data-tab="sessions"]').click();
    showProcess(answer.sessions[answer.sessions.length - 1], true);
  }
}

$("refresh-run").addEventListener("click", () => loadRunnables());

watch();
pollUsage();
