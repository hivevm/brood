// The web UI of `brood serve`: one client of the API in docs/API.md, and of nothing else
// (API-ui-through-local-http-api). The page's own requests carry the token by the cookie the
// first page set.

import { Terminal } from "/vendor/xterm.mjs";
import { FitAddon } from "/vendor/addon-fit.mjs";

const list = document.getElementById("workspaces");
const empty = document.getElementById("empty");
const connection = document.getElementById("connection");
const placeholder = document.getElementById("placeholder");
const status = document.getElementById("status");
const pane = document.getElementById("terminal");

const wsBase = `${location.protocol === "https:" ? "wss" : "ws"}://${location.host}`;
let selected = null;
let session = null;

// The token leaves the address bar, so that it is not copied by accident. The browser's history
// may still hold the first address; the token is new at each start of `brood serve`.
if (location.search.includes("token=")) {
  history.replaceState(null, "", "/");
}

function render(workspaces) {
  empty.hidden = workspaces.length > 0;
  list.replaceChildren(
    ...workspaces.map((w) => {
      const item = document.createElement("li");
      const button = document.createElement("button");
      button.type = "button";
      button.setAttribute("aria-current", String(w.name === selected));
      const name = document.createElement("div");
      name.className = "name";
      const title = document.createElement("span");
      title.textContent = w.name;
      const state = document.createElement("span");
      state.className = `state ${w.state}`;
      state.textContent = w.state;
      name.append(title, state);
      const source = document.createElement("div");
      source.className = "source";
      source.textContent = w.source;
      button.append(name, source);
      button.addEventListener("click", () => open(w));
      item.append(button);
      return item;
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
      render(message.workspaces);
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

function open(workspace) {
  if (workspace.state !== "running") {
    // An open terminal keeps its own status line.
    if (!session) {
      status.hidden = false;
      status.textContent = `${workspace.name} is ${workspace.state}; start it with brood up.`;
    }
    return;
  }
  session?.close();
  selected = workspace.name;
  for (const button of list.querySelectorAll("button")) {
    button.setAttribute("aria-current", String(button.querySelector(".name span").textContent === selected));
  }
  placeholder.hidden = true;
  status.hidden = false;
  status.textContent = `${workspace.name} · connecting`;
  pane.replaceChildren();

  const terminal = new Terminal({ cursorBlink: true, fontSize: 14 });
  const fit = new FitAddon();
  terminal.loadAddon(fit);
  terminal.open(pane);
  fit.fit();

  const url = `${wsBase}/api/v1/workspaces/${encodeURIComponent(workspace.name)}/terminal`
    + `?rows=${terminal.rows}&cols=${terminal.cols}`;
  const socket = new WebSocket(url);
  socket.binaryType = "arraybuffer";
  let ended = false;
  const encoder = new TextEncoder();
  const observer = new ResizeObserver(() => fit.fit());
  observer.observe(pane);

  socket.addEventListener("open", () => {
    status.textContent = `${workspace.name} · ${workspace.source}`;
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
      status.textContent = `${workspace.name} · the shell ended with ${message.exit.signal ? `signal ${message.exit.signal}` : `status ${message.exit.code}`}`;
    } else if (message.error) {
      status.textContent = `${workspace.name} · ${message.error}`;
    }
  });
  socket.addEventListener("close", () => {
    observer.disconnect();
    // A socket refused before it opened, or one that broke, says nothing else.
    if (!ended && selected === workspace.name) {
      status.textContent = `${workspace.name} · the terminal closed; select it again to reopen`;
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

watch();
