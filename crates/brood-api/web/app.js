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
let session = null;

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
        ...(w.forwards ?? []).map((f) => element("div", {
          className: f.error ? "forward error" : "forward",
          textContent: f.error ? `port ${f.port}: ${f.error}` : `127.0.0.1:${f.port} → port ${f.port}`,
        })),
      );
      button.setAttribute("aria-current", String(w.name === selected?.name));
      button.addEventListener("click", () => select(w));
      return element("li", {}, button);
    }),
  );
}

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
  "fetching-feature": "Fetching the Feature",
  "installing-feature": "Installing the Features",
  "not-applied": "Not applied",
  "running-command": "Running",
  creating: "Creating the container",
  starting: "Starting the container",
  "giving-clone": "Giving the clone to its user",
  placing: "Placing the Brood Server",
};

$("start").addEventListener("submit", (event) => {
  event.preventDefault();
  const button = event.target.querySelector("button");
  const phases = $("phases");
  phases.replaceChildren();
  button.disabled = true;
  const socket = new WebSocket(`${wsBase}/api/v1/start`);
  let ended = false;
  socket.addEventListener("open", () => {
    socket.send(JSON.stringify({ source: $("source").value.trim(), into: $("into").value.trim() || null }));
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
    if (!selected) {
      $("placeholder").textContent = `${workspace.name} is ${workspace.state}; start it again to open it.`;
    }
    return;
  }
  if (selected?.name !== workspace.name) {
    session?.close();
    session = null;
    $("claude-out").textContent = "";
    $("claude-status").textContent = "";
    $("content").textContent = "";
    $("entries").replaceChildren();
    $("crumbs").replaceChildren();
  }
  selected = workspace;
  render();
  $("placeholder").hidden = true;
  $("workspace").hidden = false;
  $("title").textContent = workspace.name;
  status.textContent = workspace.source;
  if (!session) openTerminal(false);
  if (current() === "files") browse(null);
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
  });
}

$("open-shell").addEventListener("click", () => openTerminal(false));
$("open-claude").addEventListener("click", () => openTerminal(true));

// A terminal: the login shell, or Claude Code in the Workspace's folder.

function openTerminal(claude) {
  const workspace = selected;
  session?.close();
  pane.replaceChildren();
  status.textContent = `${claude ? "Claude Code" : "shell"} · connecting`;

  const terminal = new Terminal({ cursorBlink: true, fontSize: 14 });
  const fit = new FitAddon();
  terminal.loadAddon(fit);
  terminal.open(pane);
  fit.fit();

  const url = `${wsBase}/api/v1/workspaces/${encodeURIComponent(workspace.name)}/terminal`
    + `?rows=${terminal.rows}&cols=${terminal.cols}${claude ? "&claude=true" : ""}`;
  const socket = new WebSocket(url);
  socket.binaryType = "arraybuffer";
  let ended = false;
  const encoder = new TextEncoder();
  const observer = new ResizeObserver(() => fit.fit());
  observer.observe(pane);

  socket.addEventListener("open", () => {
    status.textContent = `${claude ? "Claude Code" : "shell"} · ${workspace.source}`;
    terminal.focus();
  });
  socket.addEventListener("message", (event) => {
    if (typeof event.data !== "string") {
      terminal.write(new Uint8Array(event.data));
      return;
    }
    const message = JSON.parse(event.data);
    ended = true;
    if (message.exit) {
      const how = message.exit.signal ? `signal ${message.exit.signal}` : `status ${message.exit.code}`;
      status.textContent = `${claude ? "Claude Code" : "the shell"} ended with ${how}`;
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
    if (socket.readyState === WebSocket.OPEN) socket.send(encoder.encode(data));
  });
  // Mouse reports of the X10 kind come as bytes, one character each.
  terminal.onBinary((data) => {
    if (socket.readyState === WebSocket.OPEN) {
      socket.send(Uint8Array.from(data, (c) => c.charCodeAt(0) & 0xff));
    }
  });
  terminal.onResize(({ rows, cols }) => {
    if (socket.readyState === WebSocket.OPEN) socket.send(JSON.stringify({ resize: { rows, cols } }));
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
      : `Claude Code ended with ${how}`;
    $("claude-out").textContent = answer.stdout + (answer.stderr ? `\n${answer.stderr}` : "")
      + (answer.truncated ? "\n[the output was cut at 4 MiB per stream]" : "");
  } catch (e) {
    if (still(workspace)) $("claude-status").textContent = String(e);
  } finally {
    button.disabled = false;
  }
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

function size(bytes) {
  if (bytes < 1024) return `${bytes} B`;
  if (bytes < 1024 * 1024) return `${(bytes / 1024).toFixed(1)} KiB`;
  return `${(bytes / 1024 / 1024).toFixed(1)} MiB`;
}

watch();
