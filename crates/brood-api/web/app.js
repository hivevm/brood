// The web UI of `brood serve`: one client of the API in docs/API.md, and of nothing else
// (API-ui-through-local-http-api). The page's own requests carry the token by the cookie the
// first page set.

import { Terminal } from "/vendor/xterm.mjs";
import { FitAddon } from "/vendor/addon-fit.mjs";
import { render as renderMarkdown } from "/markdown.js";
import { Held, defaultModel, effortsOf, fixedModels, isHeld, listedModels, modelOf, moreModels, start as startHeld, takesFast } from "/claude.js";
import { History, grouped, list as listConversations, title as titleOfConversation } from "/conversations.js";
// facet's components that the page takes (ARC-web-ui-controls-from-facet).
import "/vendor/facet/breadcrumbs.js";
import "/vendor/facet/button.js";
import "/vendor/facet/checkbox.js";
import "/vendor/facet/entry-list.js";
import "/vendor/facet/dialog.js";
import "/vendor/facet/field-text.js";
import "/vendor/facet/icon-button.js";
import "/vendor/facet/menu.js";
import "/vendor/facet/progress.js";
import "/vendor/facet/segmented-button.js";
import "/vendor/facet/select.js";
import "/vendor/facet/switch.js";
import "/vendor/facet/tabs.js";
import "/vendor/facet/tag.js";
import { isImage } from "/tools.js";
import { fillGitChoices, hostSettings, isChoice, isGitChoice, loginSources, loginsOf, onChange, openSettings, settings } from "/settings.js";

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

// A state as facet's tag, whose tone says what kind of state it is (facet's ADR 023): one that goes
// on pulses. Its class keeps the state's name.
const TONES = {
  running: ["success", true], starting: ["warning", true], done: ["success", false],
  failed: ["error", false], dead: ["error", false],
};

function showState(tag, state, text) {
  const [tone, active] = TONES[state] ?? ["neutral", false];
  tag.className = `state ${state}`;
  tag.setAttribute("tone", tone);
  tag.toggleAttribute("active", active);
  if (tag.textContent !== text) tag.textContent = text;
  return tag;
}

const stateTag = (state, text) => showState(document.createElement("h5-tag"), state, text);

// facet's button with `text`; `variant` as facet's Compact names them: outlined, tonal, filled, or
// text.
const facetButton = (text, variant = "outlined", props = {}) =>
  element("h5-button", { textContent: text, variant, ...props });

// How many of a list run, as the head of a section and of a Compose project shows it.
function runningOf(items) {
  return items.length ? `${items.filter((x) => x.state === "running").length}/${items.length} running` : "";
}

// The parts of the path of `folder` for facet's breadcrumbs, from the root: each the folder it
// leads to, the last the folder shown.
function crumbsOf(folder) {
  const parts = folder.split("/").filter(Boolean);
  return ["/", ...parts].map((part, i) =>
    element("option", { value: `/${parts.slice(0, i).join("/")}`, textContent: part }));
}
$("crumbs").addEventListener("action", (event) => browse(event.detail.value));
$("chooser-crumbs").addEventListener("action", (event) => listFolders(event.detail.value));

// The list of Workspaces, kept live by the events stream.

// An entry of the list of Workspaces in facet's entry list: its name, its state as the tag, and
// where it comes from as the second line; `current` while it is the one shown.
function workspaceEntry(name, tag, source, current) {
  tag.slot = "tag";
  return element("h5-entry", { value: name, current },
    name, tag, element("span", { slot: "supporting", textContent: source }));
}

function render() {
  // A start stands in the list by itself until the engine shows its Workspace.
  const alone = starts.filter((s) => s.state !== "done" && !workspaces.some((w) => startOf(w) === s));
  $("empty").hidden = workspaces.length + alone.length > 0;
  $("count-workspaces").textContent = runningOf(workspaces);
  list.replaceChildren(
    ...alone.map((s) => {
      const entry = workspaceEntry(s.label, stateTag(s.state, startStates[s.state]),
        s.source ?? s.request?.source ?? "", s === shownStart);
      entry.addEventListener("action", () => showStart(s));
      return entry;
    }),
    ...workspaces.map((w) => {
      const start = startOf(w);
      // After a rebuild that failed or was called off, its container runs on as it was.
      const open = start && start.state !== "done" && !(start.request.rebuild && start.state === "failed") ? start : null;
      const entry = workspaceEntry(w.name,
        open ? stateTag(open.state, startStates[open.state]) : stateTag(w.state, w.state),
        w.source,
        shownStart ? start === shownStart : w.name === selected?.name && !shownContainer && !shownObject);
      entry.dataset.name = w.name;
      if (w.state === "running") {
        entry.append(element("span", {
          slot: "figures", className: "usage", textContent: usage[w.name] ? usageLine(usage[w.name]) : "",
        }));
      }
      entry.addEventListener("action", () => (open ? showStart(open) : select(w)));
      return entry;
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
  offerInMenu();
  const shown = Boolean(selected) && detailsWanted && !$("workspace").hidden;
  $("details").hidden = !shown;
  $("toggle-details").pressed = shown;
  if (!selected) return;
  const w = workspaces.find((x) => x.name === selected.name) ?? selected;
  $("env-state").textContent = w.state === "running" ? "Running" : w.state;
  $("env-source").textContent = w.source;
  $("env-container").textContent = (w.container ?? "").slice(0, 12);
  $("env-container").title = w.container ?? "";
  showStorage($("workspace-storage"), w.container, storageUrl("workspaces", w.name));
  // Each forward: one served over TCP is a link to its address on the host, opened in the tab named
  // by that address, which a second click loads again. The tab keeps its `opener`, without which
  // the browser finds it by its name no more; the server's `no-referrer` policy stands in for
  // `noreferrer` (API-app-ports-one-tab-each §14).
  const forwards = (w.forwards ?? []).map((f) => {
    const served = !f.error && !f.toHost && f.host_port != null && f.protocol !== "udp";
    return element("li", {}, served
      ? element("a", {
        className: "forward",
        href: forwardUrl(f),
        target: `brood-forward ${forwardUrl(f)}`,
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

// The menus are facet's: a choice clicks its <option>, which carries what it does.
for (const menu of [$("menu"), $("app-menu")]) {
  menu.addEventListener("action", (event) => $(event.detail.value).click());
}

// The menu of the Workspace selected offers what its state allows. facet's menu opens by a click
// and by the keys, and reads a change of its options at any time, so the state is set whenever the
// Workspace or its state changes.
function offerInMenu() {
  $("show-start").disabled = !selected || !startOf(selected);
  const listedAs = workspaces.find((w) => w.name === selected?.name);
  $("give-display").disabled = listedAs?.display ?? true;
  const runs = active(listedAs?.state);
  $("stop-workspace").disabled = !runs;
  $("start-workspace").disabled = !listedAs || runs;
}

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
}


// About, in the same menu: what Brood is, and the version of the brood serve that serves the page,
// asked each time it opens, so that a server restarted with another version shows that one.
$("open-about").addEventListener("click", async () => {
  $("about-version").textContent = "";
  $("about").show();
  let answered = null;
  try {
    const response = await fetch("/api/v1/version");
    if (response.ok) answered = await response.json();
  } catch {
    // No answer: the line says the version is unknown.
  }
  $("about-version").textContent = answered
    ? `brood serve ${answered.version}`
    : "The version is unknown: brood serve did not answer.";
});

$("new").addEventListener("click", () => {
  showMiddle("new");
  render();
  $("clone-from").focus();
});

// The badge of the connection to brood serve: its `state` gives the tone, `good`, `waiting`, or
// `bad`, and `why` its tooltip.
function showConnection(state, text, why = "") {
  connection.setAttribute("tone", { good: "success", waiting: "warning", bad: "error" }[state]);
  connection.toggleAttribute("active", state === "waiting");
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
  "logins-by-remote": "gh's login by the GitHub remote",
  "logins-replaced": "In place of the definition",
  "logins-missing": "Sign in",
  "claude-login-withheld": "Without Claude Code's login",
  "claude-data": "Claude Code's data",
  "claude-data-kept": "Claude Code's data, kept",
  "claude-data-shared": "Read-only from the host",
  "features-replaced": "In place of a Feature",
  "loading-gh": "Loading gh on the host",
  "installing-gh": "Installing gh",
  "gh-missing": "Without gh",
  "selinux-off": "Without SELinux separation",
  "running-command": "Running",
  creating: "Creating the container",
  starting: "Starting the container",
  "giving-clone": "Giving the clone to its user",
  placing: "Placing the Brood Server",
  "loading-claude": "Loading Claude Code on the host",
  "installing-claude": "Installing Claude Code",
  "claude-brought-up": "Claude Code brought up to the host's copy",
  "claude-kept": "Claude Code as the Workspace has it",
};

// The phases that say where Brood departs from the definition, or from what the user chose.
const warnings = new Set(["logins-replaced", "features-replaced", "gh-missing", "claude-kept"]);

const startStates = { starting: "starting", failed: "start failed", done: "started" };

// Each start: its request, the folder or URL its Workspace will name as its source, its state, the
// Workspace's name once it runs, and the list of its phases, which fills while it is not shown.
const starts = [];
// What a start of `source` with `into` would take, as Brood answers it: whether it is a Git URL,
// the folder it clones into, the Workspace's name, and the folder of its clone or of a local folder
// (API-ui-through-local-http-api §1).
async function previewOf(source, into = null) {
  const query = `source=${encodeURIComponent(source)}${into === null ? "" : `&into=${encodeURIComponent(into)}`}`;
  const response = await fetch(`/api/v1/start/preview?${query}`);
  if (!response.ok) throw new Error(`the preview was refused with ${response.status}`);
  return response.json();
}
// The section of the settings where a start of `source` gets the logins of `programs`, for which
// it was refused: a Git URL's by its source, a folder's by the program, Claude Code's first.
async function loginsAt(source, programs) {
  const { gitUrl } = await previewOf(source).catch(() => ({ gitUrl: false }));
  if (gitUrl) return "sources";
  return programs.includes("claude") ? "claude" : "github";
}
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

// Begins a start, or with `rebuild`, the name of a Workspace, the replacement of its container.
// `had` is that Workspace as the list showed it, for the case that its container is gone: its
// `again` holds the fields of a start that keep each choice the container kept. `label` names the
// start until it tells the Workspace's name.
function begin({ withRemote = false, rebuild = null, had = null, ...request }, source, label = null) {
  const earlier = source === null ? null : starts.find((s) => s.source === source);
  if (earlier?.state === "starting") return showStart(earlier);
  if (earlier) forgetStart(earlier);
  // What was allowed to run on the host, to be exposed, or to be reached, holds for this start
  // alone.
  const { hostCommand, allowExposure, allowHostPorts, ...repeated } = request;
  const start = {
    // With Remote Control, which the API knows nothing of: the page opens it once the Workspace
    // runs.
    request: { ...repeated, withRemote, rebuild, had },
    withRemote,
    source,
    label: rebuild ?? label ?? source,
    state: "starting",
    name: null,
    // The section of the settings that gives the login it was refused for.
    loginsAt: null,
    // The command on the host it was refused for.
    hostCommand: null,
    // The host's paths and variables it was refused for, each with whether the user checked it.
    access: null,
    // The host addresses its container exposes on, which it was refused for
    // (API-app-ports-one-tab-each §15).
    exposure: null,
    // The ports of the host's loopback it was refused for (SEC-host-ports-allowed-per-start §5).
    hostPorts: null,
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
  const told = (message) => {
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
      note(message.detail ? `${text} · ${message.detail}` : text, warnings.has(message.phase) ? "warning" : "");
    } else if (message.done) {
      start.name = message.done.name;
      // The source as the Workspace records it, where the form had no answer before the start.
      start.source = message.done.source ?? start.source;
      if (rebuild) {
        forgetRuns(start.name);
        // Its conversations stay in its folder of Claude Code's data, and so does its chat. Those
        // of a container from before stay in the host's folder, which the new one does not get
        // (OPS-claude-data-kept-per-workspace §12).
        if (!had?.claudeData) forgetChat(start.name);
      }
      // Its container stood still before this start, so that a terminal from then is gone. One
      // opened while the start went on runs, and stays.
      if (message.done.outcome !== "running" && selected?.name === start.name && (rebuild || !session?.runs())) {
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
      if (message.logins) {
        loginsAt(request.source ?? source, message.logins).then((at) => {
          start.loginsAt = at;
          render();
        });
        // The settings hold for a new Workspace: a rebuild keeps the choice of the old container.
        if (rebuild) {
          note(`A rebuild keeps the logins this Workspace has. This one gets others by: brood rebuild ${rebuild} --logins <choice>`);
        }
      }
      start.hostCommand = message.hostCommand ?? null;
      // Another one than the user allowed: a click meant for the first must not allow it.
      start.isOtherCommand = Boolean(hostCommand && start.hostCommand);
      if (start.isOtherCommand) {
        $("start-with-command").disabled = true;
        setTimeout(() => { $("start-with-command").disabled = false; }, 1000);
      }
      start.access = message.hostAccess ? accessAsked(message.hostAccess) : null;
      start.exposure = message.exposure ?? null;
      start.hostPorts = message.hostPorts ?? null;
      end("failed");
    }
    if (start === shownStart && atEnd) view.scrollTop = view.scrollHeight;
  };
  const closed = () => {
    if (start.state !== "starting") return;
    note("the connection to the start broke; it may still run to its end", "error");
    end("failed");
  };
  showStart(start);
  const startOver = (asked) => {
    const socket = new WebSocket(`${wsBase}/api/v1/start`);
    socket.addEventListener("open", () => socket.send(JSON.stringify(asked)));
    socket.addEventListener("message", (event) => told(JSON.parse(event.data)));
    socket.addEventListener("close", closed);
  };
  if (!rebuild) return startOver(request);
  rebuildOver(rebuild, request, told).then((went) => {
    if (went === "declined") {
      forgetStart(start);
      const workspace = workspaces.find((w) => w.name === rebuild);
      if (shownStart === start && workspace) select(workspace);
      else render();
    } else if (went === "gone") {
      // The container went meanwhile, or a rebuild before lost it, so a start makes the new one.
      const { noCache, ...rest } = request;
      // What the request names wins over what the container kept
      // (API-workspace-rebuilt-from-its-definition §5).
      const asked = Object.fromEntries(Object.entries(rest).filter(([, value]) => value !== undefined));
      startOver({ ...had?.again, ...asked, source, into: "" });
    } else closed();
  }, closed);
}

// The label of a Workspace's logins as a choice to send again, or undefined where it is none: one
// that cannot be read, such as one that names a profile of an older Brood, is left to the start,
// which refuses it by the label and says what to do (SEC-logins-host-or-none-chosen §5).
const asChoice = (label) => (isChoice(label) ? label : undefined);
// The label of a container's choice of git, to send again; undefined where it is none
// (SEC-git-config-in-a-volume §12, §18).
const asGit = (label) => (isGitChoice(label) ? label : undefined);

// Asks `brood serve` to rebuild the Workspace `name`, and the user where Sessions run in it. Hands
// each line of the answer to `told`. It ends with `declined` where the user keeps the container,
// and with `gone` where there is none.
async function rebuildOver(name, request, told) {
  const path = `/api/v1/workspaces/${encodeURIComponent(name)}/rebuild`;
  const ask = (query) => fetch(`${path}${query}`, {
    method: "POST",
    headers: { "Content-Type": "application/json" },
    body: JSON.stringify(request),
  });
  let response = await ask("");
  if (response.status === 409) {
    const refusal = await response.json().catch(() => ({}));
    if (!confirm(`${whyItRuns(name, refusal)}\n\nRebuild it all the same?`)) return "declined";
    response = await ask("?force=true");
  }
  if (response.status === 404) return "gone";
  if (!response.ok) {
    const refusal = await response.json().catch(() => ({}));
    told({ error: refusal.error ?? `the request was refused with ${response.status}` });
    return "ended";
  }
  const reader = response.body.pipeThrough(new TextDecoderStream()).getReader();
  let kept = "";
  for (;;) {
    const { done, value } = await reader.read();
    if (done) return "ended";
    const lines = (kept + value).split("\n");
    kept = lines.pop();
    for (const line of lines) told(JSON.parse(line));
  }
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
  showState($("start-state"), start.state, startStates[start.state]);
  // Until Brood names the source, the source as asked.
  $("start-source").textContent = start.source ?? start.request.source ?? "";
  $("start-open").hidden = start.state === "starting"
    || !workspaces.some((w) => startOf(w) === start);
  $("start-again").hidden = $("start-dismiss").hidden = start.state !== "failed";
  $("start-settings").hidden = !start.loginsAt;
  $("start-command").hidden = !start.hostCommand;
  $("start-command-text").textContent = start.hostCommand ?? "";
  $("start-command-changed").hidden = !start.isOtherCommand;
  $("start-access").hidden = !start.access;
  $("start-exposure").hidden = !start.exposure;
  $("start-exposure-addresses").textContent = (start.exposure ?? []).join(", ");
  $("start-host-ports").hidden = !start.hostPorts;
  $("start-host-ports-list").textContent = (start.hostPorts ?? []).join(", ");
  if (accessShown !== start.access) showAccess(start.access);
}

let accessShown = null;

// What a refusal names of the host, none of it checked (SEC-host-access-asked-each-start §6).
const accessAsked = ({ paths, env }) => [
  ...paths.map(({ path, writable }) => ({
    allows: "allowHostPaths", name: path, label: `${path}, ${writable ? "writable" : "read-only"}`, checked: false,
  })),
  ...env.map((name) => ({ allows: "allowHostEnv", name, label: `the variable ${name}`, checked: false })),
];

function showAccess(access) {
  accessShown = access;
  $("start-access-entries").replaceChildren(...(access ?? []).map((entry) => {
    const box = element("h5-checkbox", { checked: entry.checked });
    box.addEventListener("change", () => { entry.checked = box.checked; });
    const label = element("label", { className: "check" });
    label.append(box, ` ${entry.label}`);
    return label;
  }));
}

// The Workspace of the start shown opens once the list shows it running.
function openStarted() {
  for (const start of starts.filter((s) => s.state === "done" && s.withRemote)) {
    const workspace = workspaces.find((w) => w.name === start.name && w.state === "running");
    if (!workspace) continue;
    start.withRemote = false;
    if (start === shownStart && start.follow) {
      select(workspace);
      showTab("claude");
    }
    remoteOn(workspace);
  }
  if (shownStart?.state !== "done" || !shownStart.follow) return;
  const workspace = workspaces.find((w) => w.name === shownStart.name && w.state === "running");
  if (workspace) select(workspace);
}

$("start-open").addEventListener("click", () => {
  const workspace = workspaces.find((w) => startOf(w) === shownStart);
  if (workspace) select(workspace);
});
$("start-again").addEventListener("click", () => begin(shownStart.request, shownStart.source, shownStart.label));
// A start gives no login of its own: the settings do, and *Start again* of a new one takes them up
// (SEC-logins-host-or-none-chosen §12).
$("start-settings").addEventListener("click", () => openSettings(shownStart.loginsAt));
// The command runs on the host only where the user asks for it, and only the one shown: where the
// definition changed meanwhile, the start is refused with the new one
// (SEC-lifecycle-and-host-commands §4).
$("start-with-command").addEventListener("click", () => {
  const { request, source, label, hostCommand } = shownStart;
  begin({ ...request, hostCommand }, source, label);
});
// A Git URL's container exposes its ports only by the user's word for this start
// (API-app-ports-one-tab-each §15).
$("start-with-exposure").addEventListener("click", () => {
  const { request, source, label } = shownStart;
  begin({ ...request, allowExposure: true }, source, label);
});
// A Git URL's Workspace reaches the host's ports only by the user's word for this start, all of
// them or none (SEC-host-ports-allowed-per-start §5).
$("start-with-host-ports").addEventListener("click", () => {
  const { request, source, label } = shownStart;
  begin({ ...request, allowHostPorts: true }, source, label);
});
$("start-with-access").addEventListener("click", () => {
  const { request, source, label, access } = shownStart;
  const checked = (allows) => access.filter((e) => e.checked && e.allows === allows).map((e) => e.name);
  // The refusal names only what the request did not allow yet.
  const allowed = (allows) => [...(request[allows] ?? []), ...checked(allows)];
  begin({ ...request, allowHostPaths: allowed("allowHostPaths"), allowHostEnv: allowed("allowHostEnv") }, source, label);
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
  const start = selected && startOf(selected);
  if (!start) return;
  start.follow = false;
  showStart(start);
});

// What Brood answered for the text of the field of the Git URL: whether it is one, and the folder
// the settings clone it into. Until the answer for the text as it stands, the text counts as a URL.
let sourceTold = { source: "", gitUrl: false, into: null };
let sourceAsked = 0;

// Asks Brood what a start of the text of the field of the Git URL would take, and fills the form
// in by the answer. A slow answer that another question overtook is dropped.
async function askSource() {
  const source = $("clone-from").value.trim();
  const asked = ++sourceAsked;
  let answer = { gitUrl: false, into: null };
  if (source) {
    try {
      answer = await previewOf(source);
    } catch {
      // The form stays as it is: the text counts as a Git URL, and the start decides.
      return;
    }
  }
  if (asked !== sourceAsked) return;
  sourceTold = { ...answer, source };
  fillIn();
}

// The text of the field of the Git URL, or nothing where Brood answered that it is a folder.
function cloneText() {
  const typed = $("clone-from").value.trim();
  return sourceTold.source === typed && !sourceTold.gitUrl ? "" : typed;
}

// Says what a start does with the two fields as they are: a Git URL is cloned, into the folder
// where one is given and into Brood's volume otherwise; a folder alone is the project itself.
function showStartHint() {
  const from = $("clone-from");
  const typed = from.value.trim();
  const url = cloneText();
  const isFolder = typed && !url;
  const folder = $("folder");
  const path = folder.value.trim();
  folder.label = url ? "Clone into (optional)" : "Project folder";
  folder.required = !url;
  showUsualLogins(url);
  // facet's field shows its error at once, below it, and the form reads it at the submit.
  from.error = isFolder ? "Give a Git URL here, and a folder below." : "";
  folder.error = path && !path.startsWith("/") ? "Give the folder's absolute path on the host." : "";
  // What the start does is the folder's supporting text, with an example of a path.
  folder.supporting = !url ? "Starts the project in this folder, such as /home/me/src/app."
    : path ? "Clones the repository into a subfolder of this folder, and starts it."
      : "Clones the repository into Brood's volume dc-projects, and starts it; or name a folder, such as /home/me/src.";
}

// The programs the start installs. Until the user changes one, its switch stands as its setting,
// and the start names none, so that Brood decides (OPS-programs-current-from-host-copies §2).
const installs = { gh: $("install-gh"), claude: $("install-claude") };
let installsChosen = {};

function showInstalls() {
  for (const [program, shown] of Object.entries(installs)) {
    shown.checked = installsChosen[program] ?? hostSettings[`start.${program}`]?.value ?? true;
  }
}

for (const [program, shown] of Object.entries(installs)) {
  shown.addEventListener("change", () => { installsChosen[program] = shown.checked; });
}
// Remote Control needs Claude Code in the Workspace.
$("start-remote").addEventListener("change", () => {
  if ($("start-remote").checked) installs.claude.checked = installsChosen.claude = true;
});
installs.claude.addEventListener("change", () => {
  if (!installs.claude.checked) $("start-remote").checked = false;
});

// The choice of git of the start, for a local folder and a Git URL alike. It stands at
// `git.default` and names nothing until the user chooses another, so that the settings decide
// (SEC-git-config-in-a-volume §18).
let gitChosen = false;
const gitChoice = $("start-git");
const gitPreset = () => hostSettings["git.default"]?.value ?? "host";
function showGitChoice() {
  const was = gitChoice.value;
  fillGitChoices(gitChoice);
  // A chosen git profile that the settings removed meanwhile is no choice of the user any more.
  if (gitChoice.value !== was) gitChosen = false;
  if (!gitChosen) gitChoice.value = gitPreset();
}
gitChoice.addEventListener("change", () => { gitChosen = gitChoice.value !== gitPreset(); });
onChange(showGitChoice);

// The logins Brood gives the Workspace where the start names none: for a local folder, those of
// the settings, gh's by its GitHub remote; for a Git URL, those of a trusted source whose clone it
// knows (SEC-logins-host-or-none-chosen §2, §12, §18). The question they are shown for, and the
// number of the last one, so that a slow answer another overtook is dropped.
let usualOf = null;
let usualAsked = 0;
// What the start gives without a choice, and why.
let usual = { logins: "none", url: "", trusted: null, byRemote: null };
// Whether the user turned the switch of gh's login: only then does the start name a choice.
let ghTurned = false;
const ghSwitch = $("start-gh-login");

// The choice the start names, where the user turned the switch: the whole of it (§12).
function chosenLogins() {
  const offered = !$("start-gh-login-row").hidden;
  if (!ghTurned || !offered) return undefined;
  return loginsOf({ claude: loginSources(usual.logins).claude, gh: ghSwitch.checked ? "host" : "none" });
}

function showLogins(logins, url, trusted = null, byRemote = null) {
  usual = { logins, url, trusted, byRemote };
  // The switch is offered for a local folder, and for a Git URL a trusted source matches; an
  // untrusted Git URL gets no login, and the start names none (§12).
  const offered = !url || Boolean(trusted);
  $("start-gh-login-row").hidden = !offered;
  if (!ghTurned) ghSwitch.checked = loginSources(logins).gh === "host";
  const claude = loginSources(logins).claude;
  const gh = offered && ghSwitch.checked ? "host" : "none";
  const from = (name, source) => `${name} ${source === "none" ? "gets no login"
    : "gets the login of this host"}`;
  // Remote Control needs the login of a Claude subscription.
  $("start-remote").disabled = claude === "none";
  if (claude === "none") $("start-remote").checked = false;
  // Why the preset is what it is stays said, and a choice of the user beside it.
  const why = (byRemote ? ` ${byRemote[0].toUpperCase()}${byRemote.slice(1)}.` : "")
    + (ghTurned && offered ? " You chose GitHub's for this start." : "");
  $("logins-note").textContent = `${from("Claude Code", claude)}, and ${from("GitHub", gh)}.`
    + (trusted ? ` The trusted source ${trusted} says so.`
      : url ? " This repository is no trusted source." : "")
    + why;
}

ghSwitch.addEventListener("change", () => {
  // Turned back to its preset, it names no choice again.
  ghTurned = ghSwitch.checked !== (loginSources(usual.logins).gh === "host");
  showLogins(usual.logins, usual.url, usual.trusted, usual.byRemote);
});

// For a local folder, those of the settings `logins.claude` and `logins.gh`; with `auto`, gh's
// follows a GitHub remote of the folder's repository, which Brood reads (§18).
async function showUsualLogins(url, isAnew = false) {
  const folder = url ? "" : $("folder").value.trim();
  const asking = url ? `?url=${encodeURIComponent(url)}` : `?folder=${encodeURIComponent(folder)}`;
  if (asking === usualOf && !isAnew) return;
  // Another source: the switch stands as its preset again, told at once from the settings. The same
  // one asked anew keeps what it shows until the answer.
  const isOther = asking !== usualOf;
  if (isOther) ghTurned = false;
  usualOf = asking;
  const asked = ++usualAsked;
  // None for a Git URL, and gh's none by `auto`, until Brood says otherwise.
  const on = (program, value) => hostSettings[`logins.${program}`]?.value === value;
  const claude = url || on("claude", "off") ? "none" : "host";
  const gh = url || !on("gh", "on") ? "none" : "host";
  if (isOther) showLogins(claude === gh ? claude : claude === "host" ? "host:claude" : "host:gh", url);
  // A folder not yet named has no remote to ask.
  if (!url && !folder.startsWith("/")) return;
  try {
    const response = await fetch(`/api/v1/usual-logins${asking}`);
    const { logins, trusted, byRemote } = await response.json();
    if (response.ok && asked === usualAsked) showLogins(logins, url, trusted, byRemote);
  } catch { /* The note stays, and Brood decides at the start. */ }
}

$("change-logins").addEventListener("click", () => openSettings(cloneText() ? "sources" : "claude"));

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
    const entry = element("h5-entry", { value: to, textContent: text });
    entry.addEventListener("action", () => listFolders(to));
    return entry;
  };
  $("chooser-crumbs").replaceChildren(...crumbsOf(answer.path));
  const inside = answer.path === "/" ? "/" : `${answer.path}/`;
  const shown = answer.folders.filter((name) => !name.startsWith("."));
  const list = $("chooser-folders");
  list.replaceChildren(
    ...(answer.parent ? [step("..", answer.parent)] : []),
    ...shown.map((name) => step(`${name}/`, inside + name)));
  list.scrollTop = 0;
  const hidden = answer.folders.length - shown.length;
  note.textContent = [
    shown.length ? "" : "No folder in here.",
    hidden ? `${hidden} hidden ${hidden === 1 ? "folder is" : "folders are"} left out; type the path to use one.` : "",
  ].filter(Boolean).join(" ");
  // The first folder has the focus, not the way up. facet's entry and button take it once they
  // are drawn, the button once it shows itself enabled.
  const first = list.children[answer.parent ? 1 : 0];
  if (first) first.updateComplete.then(() => first.focus());
  else $("chooser-choose").updateComplete.then(() => $("chooser-choose").focus());
  return true;
}

// What takes the folder chosen.
let chosen = null;

// Opens the dialog with `title` at the folder `field` holds, or at the home where that cannot be
// listed. `done` takes the folder chosen.
async function chooseFolder(title, field, done) {
  $("folder-chooser").headline = title;
  $("chooser-crumbs").replaceChildren();
  $("chooser-folders").replaceChildren();
  $("chooser-choose").disabled = true;
  chooserAt = null;
  chosen = done;
  $("folder-chooser").show();
  const typed = field.value.trim();
  if (typed && await listFolders(typed)) return;
  if ($("folder-chooser").open) listFolders(null);
}

$("choose-folder").addEventListener("click", () => chooseFolder(
  $("clone-from").value.trim() ? "Clone into a folder" : "Open a project folder", $("folder"), (path) => {
    $("folder").value = path;
    showStartHint();
  }));

// The setting `start.cloneInto` takes the folder as if it were typed.
$("choose-clone-into").addEventListener("click", () => {
  const field = document.querySelector('[data-host-setting="start.cloneInto"]');
  chooseFolder("Clone Git URLs into a folder", field, (path) => {
    field.value = path;
    field.dispatchEvent(new Event("change"));
  });
});

// The setting `claude.dataFolder` too (OPS-claude-data-kept-per-workspace §1).
$("choose-claude-data").addEventListener("click", () => {
  const field = document.querySelector('[data-host-setting="claude.dataFolder"]');
  chooseFolder("Keep Claude Code's data in a folder", field, (path) => {
    field.value = path;
    field.dispatchEvent(new Event("change"));
  });
});

$("chooser-choose").addEventListener("click", () => {
  chosen?.(chooserAt);
  $("folder-chooser").close();
});

// A Git URL fills in the folder Brood answers it clones into, once for each start. As long as the
// field holds what was filled in, the start names no folder and the settings decide; emptied, it
// names the volume.
let filledIn = "";
function fillIn() {
  const folder = $("folder");
  const typed = $("clone-from").value.trim();
  if (!typed || (sourceTold.source === typed && !sourceTold.gitUrl)) {
    if (filledIn && folder.value === filledIn) folder.value = "";
    filledIn = "";
  } else if (sourceTold.source === typed && (filledIn ? folder.value === filledIn : !folder.value)) {
    // Still as filled in, or not filled in yet: the folder Brood answers now.
    folder.value = filledIn = sourceTold.into ?? "";
  }
  showStartHint();
}
$("clone-from").addEventListener("input", () => {
  fillIn();
  askSource();
});
$("folder").addEventListener("input", showStartHint);
onChange(() => {
  askSource();
  showInstalls();
  showUsualLogins(cloneText(), true);
});
showInstalls();
showStartHint();

// A start waits for what Brood says of its source, and goes ahead by that, so that one submitted at
// once is no other than one submitted after the form showed the answer. The last submit counts: one
// submitted again while an earlier one waits drops the earlier, whose fields may since have
// changed, and the form is busy until the last has its answer.
let submitted = 0;
$("start").addEventListener("submit", async (event) => {
  event.preventDefault();
  const submit = ++submitted;
  const url = $("clone-from").value.trim();
  const folder = $("folder").value.trim();
  const into = url && folder !== filledIn ? folder : null;
  $("start").ariaBusy = "true";
  // Without an answer, the start decides.
  const told = await previewOf(url || folder, into).catch(() => null);
  if (submit !== submitted) return;
  $("start").ariaBusy = null;
  if (url && told && !told.gitUrl) {
    sourceTold = { ...told, source: url };
    fillIn();
    $("start").reportValidity();
    return;
  }
  const request = {
    source: url || folder,
    into,
    ...installsChosen,
    withRemote: $("start-remote").checked,
  };
  // A choice only where the user turned the switch; otherwise Brood decides (§12).
  const logins = chosenLogins();
  if (logins) request.logins = logins;
  if (gitChosen) request.git = gitChoice.value;
  // As the Workspace will name its source, which Brood tells: a clone in a host folder names its
  // folder there, a clone in the volume its URL, and a local folder the folder its links lead to.
  // Without an answer, the start's end names it; the page works out no path of its own.
  const source = told?.clonesTo ?? told?.folder ?? (told?.gitUrl ? url : null);
  $("clone-from").value = "";
  $("folder").value = "";
  installsChosen = {};
  showInstalls();
  usualOf = null;
  ghTurned = false;
  gitChosen = false;
  showGitChoice();
  $("start-remote").checked = false;
  fillIn();
  begin(request, source, told?.name ?? (url || folder));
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
  $("tabs").disabled = locked;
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
  loadSessions();
  renderChat();
  loadRepository(workspace);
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
  return $("tabs").value;
}

// The tabs are facet's; their panels stay the page's own, beside them, since the note of a locked
// Workspace stands between the two. A choice of the user and one of the page show a tab alike;
// a locked Workspace shows none.
function showTab(name) {
  if ($("tabs").disabled) return;
  $("tabs").value = name;
  for (const other of ["terminal", "claude", "files", "run"]) $(`tab-${other}`).hidden = other !== name;
  if (name === "files" && !$("entries").childElementCount) browse(null);
  if (name === "run") loadRunnables();
  // A hidden tab has no height: the chat scrolls to its newest message, and the prompt takes the
  // height of its text, when the tab opens.
  if (name === "claude") {
    fitPrompt();
    scrollToEnd();
    lookAtConversation();
  }
}

$("tabs").addEventListener("change", () => showTab($("tabs").value));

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
  // The socket this page just closed, or had before a reload, may count as a client a moment
  // longer. One that writes on after a second is another client's.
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

// A terminal: a new login shell, or a terminal Session that runs, `isOwn` where it is the page's
// own shell. Closing it, or the page, detaches; the Session runs on.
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

// Claude Code as a chat: one process stays open for it as a Session, which takes each prompt and,
// with Remote Control on, those of claude.ai too (API-chat-holds-one-restartable-claude). The
// history
// comes from the transcript of Claude Code. The browser keeps each Workspace's options, its
// conversation, and the prompts not taken up yet, and nothing of the history.

const chats = {};
// The Claude Code this page holds open for the chat of each Workspace, by its name.
const held = {};
// The Workspaces whose Claude Code this page starts or attaches to right now.
const opening = new Set();
// The next prompt Claude Code suggests, by Workspace name.
const suggested = {};
// The options that the Claude Code of a Workspace does not know, by Workspace name.
const unknownOptions = {};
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
    const chat = kept?.messages ? kept : { form: 2, conversation: null, messages: [] };
    // A chat kept by an earlier page held the history itself. It shows until the transcript is
    // read.
    if (chat.form !== 2) {
      Object.assign(chat, { form: 2, before: chat.messages, messages: [] });
      delete chat.opened;
      delete chat.process;
    }
    chats[name] = chat;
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

// A chat begins with the mode that accepts edits, as the maintainer asked. In Claude Code's own
// default, the chat asks for each.
const presetMode = "acceptEdits";

// What each prompt hands Claude Code besides the conversation, by Workspace: `model`, `effort`,
// and the permission `mode`, empty for Claude Code's own default; and whether `fast` mode is on,
// for the models that take it. The chat keeps them.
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

// What the menus offer, each value with its name. `/model` takes any other model as well. The
// models are those of the Claude Code of the Workspace, once one answered (`modelsOf`); these are
// offered before.
const offered = {
  model: ["claude-opus-5-5", "claude-fable-5-2", "claude-sonnet-5-5", "claude-haiku-5-5"].map((id) => [id, modelName(id)]),
  effort: [["low", "Low"], ["medium", "Medium"], ["high", "High"], ["xhigh", "Extra high"], ["max", "Max"]],
  mode: [["acceptEdits", "Accept edits"], ["plan", "Plan"], ["auto", "Auto"], ["dontAsk", "Don't ask"],
    ["bypassPermissions", "Bypass permissions"]],
};

function nameOf(key, value, chat = selected && chatOf(selected.name)) {
  const listed = key === "model" && chat ? modelOf(modelsOf(chat), value)?.displayName : null;
  const known = listed ?? offered[key].find(([v]) => v === value)?.[1] ?? (key === "model" ? modelName(value) : value);
  return known[0].toUpperCase() + known.slice(1);
}

// The models the Claude Code of the Workspace offers, as it answered `initialize` last; the fixed
// list where none answered yet. `claude.js` reads them, and gives their form.
function modelsOf(chat) {
  return chat.models ?? fixedModels(offered.model);
}

// The buttons under the prompt show what is chosen. The default model shows the one Claude Code
// picked last; the default effort shows nothing; fast mode shows where the model takes it.
function showOptions(chat) {
  const { model, effort, mode } = optionsOf(chat);
  const shown = model || chat.model;
  const isFast = fastRuns(chat);
  $("chat-model").replaceChildren(shown ? nameOf("model", shown, chat) : "Default model",
    ...(effort ? [element("span", { className: "effort", textContent: nameOf("effort", effort) })] : []),
    ...(isFast ? [element("span", { className: "fast", textContent: "Fast" })] : []));
  const toggle = $("fast-entry")?.querySelector("h5-switch");
  if (toggle) toggle.checked = isFast;
  $("chat-mode").textContent = mode ? nameOf("mode", mode) : "Default mode";
  // The style sheet marks the modes that ask for nothing.
  $("chat-mode").dataset.mode = mode;
}

function setOption(key, value) {
  if (!selected) return;
  const chat = chatOf(selected.name);
  const options = optionsOf(chat);
  options[key] = value;
  // A model that does not take the chosen effort gets its own default.
  const efforts = key === "model" ? effortsOf(modelsOf(chat), value) : null;
  const { effort } = options;
  const dropped = Boolean(effort && efforts && !efforts.includes(effort));
  if (dropped) options.effort = "";
  saveChat(selected.name, chat);
  showOptions(chat);
  const claude = held[selected.name];
  if (!claude) return;
  applyOption(selected.name, chat, claude, key, value, dropped ? effort : "");
  if (dropped) applyOption(selected.name, chat, claude, "effort", "");
  if (key === "model") fastAgain(selected.name, chat, claude);
}

// Claude Code 2.1.352 leaves fast mode off on a model that takes it, where it started on one that
// does not; so one that did not report it on gets it again, once the chat picked such a model.
function fastAgain(name, chat, claude) {
  const { model, fast } = optionsOf(chat);
  if (fast && claude.fast.state !== "on" && takesFast(modelsOf(chat), model)) applyOption(name, chat, claude, "fast", true);
}

// Hands an option to the Claude Code that is open. Where it refuses, as it does a mode without
// limits that it was not started with, the next prompt starts another process with it. One that
// works or that Remote Control drives keeps the option it has, and gets back the effort `dropped`
// that the refused model took away.
async function applyOption(name, chat, claude, key, value, dropped = "") {
  const request = {
    model: { subtype: "set_model", ...(value ? { model: value } : {}) },
    effort: { subtype: "apply_flag_settings", settings: { effortLevel: value || null } },
    mode: { subtype: "set_permission_mode", mode: value || "default" },
    fast: { subtype: "apply_flag_settings", settings: { fastMode: value } },
  }[key];
  try {
    await claude.ask(request);
    claude.options[key] = value;
    claude.renew.delete(key);
    // Whether it runs in fast mode, it says only when asked.
    if (key === "fast" && value) claude.initialize().then(() => keptFast(name, chat, claude, true), () => {});
    if (key === "fast" && !value) claude.fast = { state: "off", why: null };
  } catch (e) {
    if (held[name] !== claude || optionsOf(chat)[key] !== value) return;
    // It takes fast mode by the next turn, also under Remote Control; a refusal is final.
    if (key === "fast") {
      if (value) optionsOf(chat).fast = false;
      saveChat(name, chat);
      if (selected?.name === name) showOptions(chat);
      alert(`/fast: ${e.message}`);
      return;
    }
    if (!claude.busy && claude.remote.state === "off") {
      claude.renew.add(key);
      return;
    }
    const options = optionsOf(chat);
    options[key] = claude.options[key];
    if (dropped && !options.effort) {
      options.effort = dropped;
      applyOption(name, chat, claude, "effort", dropped);
    }
    saveChat(name, chat);
    if (selected?.name === name) showOptions(chat);
    alert(`/${key}: ${e.message}\nIt can be chosen once Claude Code is idle and Remote Control is off.`);
  }
}

// What keeps fast mode off, by the code Claude Code reports it with, as the reason codes of the
// Agent SDK's TypeScript reference say.
const fastReasons = {
  free: "The account doesn't have the paid subscription or usage credits fast mode requires.",
  preference: "The organization has disabled fast mode.",
  extra_usage_disabled: "Usage credits are turned off for the account.",
  network_error: "The availability check couldn't reach api.anthropic.com.",
  unknown: "Claude Code couldn't determine availability.",
  not_first_party: "The session uses a provider that doesn't offer fast mode.",
  disabled_by_env: "CLAUDE_CODE_DISABLE_FAST_MODE is set, or the model's region on Google Cloud's Agent Platform doesn't offer fast mode.",
  model_not_allowed: "The fast mode model isn't in the organization's availableModels allowlist, or the provider refused fast mode for the session's model.",
  pending: "The availability check hasn't completed yet.",
};

// The reasons that may pass by themselves: the chat keeps fast mode on through them.
const fastForNow = new Set(["pending", "network_error", "unknown"]);

function fastWhy(why) {
  return fastReasons[why] ?? "Claude Code keeps fast mode off for this model.";
}

// Whether fast mode is on in the chat of the selected Workspace, for a model that takes it, and
// not held off for now by its Claude Code.
function fastRuns(chat) {
  const { model, fast } = optionsOf(chat);
  const reported = selected && held[selected.name]?.fast;
  return Boolean(fast) && takesFast(modelsOf(chat), model)
    && !(reported?.state === "off" && fastForNow.has(reported.why));
}

// A Claude Code that keeps fast mode off on a model that takes it, where the chat has it on,
// turns the switch off, and the chat says why: by a dialog where the user turned it on
// (`asked`), by a line otherwise. One that holds it off for now, the chat keeps it on for.
function keptFast(name, chat, claude, asked) {
  const options = optionsOf(chat);
  const { state, why } = claude.fast;
  if (held[name] !== claude || !options.fast || state !== "off" || !takesFast(modelsOf(chat), options.model)) return;
  if (!asked && fastForNow.has(why)) {
    if (selected?.name === name) showOptions(chat);
    return;
  }
  options.fast = false;
  if (!asked) chat.messages.push({ role: "error", text: `Fast mode is off: ${fastWhy(why)}` });
  saveChat(name, chat);
  if (selected?.name === name) showOptions(chat);
  draw(name);
  applyOption(name, chat, claude, "fast", false);
  if (asked) alert(`/fast: ${fastWhy(why)}`);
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

// What the menu of `key` offers in the chat: the models outside *More models*, the effort levels
// of the chosen model, or the modes.
function offeredIn(chat, key) {
  if (key === "model") return listedModels(modelsOf(chat));
  if (key !== "effort") return offered[key];
  const levels = effortsOf(modelsOf(chat), optionsOf(chat).model);
  return levels === null ? offered.effort : levels.map((level) => [level, nameOf("effort", level)]);
}

// The value of the entry that stands for the chosen `value` of `key`: a model chosen by its id,
// such as one of the fixed list, is the entry Claude Code names it by.
function chosenOf(chat, key) {
  const value = optionsOf(chat)[key];
  return key === "model" && value ? modelOf(modelsOf(chat), value)?.value ?? value : value;
}

// The entries of one option: each value, the one chosen with a check, the others with the digit
// that chooses them, and last the default. `more` are the models under *More models*, which list
// neither the default nor another one chosen.
function choicesOf(key, menu, more = null) {
  const chat = chatOf(selected.name);
  const value = chosenOf(chat, key);
  const entries = more ?? [...offeredIn(chat, key)];
  if (!more) {
    const elsewhere = key === "model" ? moreModels(modelsOf(chat)) : [];
    // One given by its command, such as another model.
    if (value && ![...entries, ...elsewhere].some(([v]) => v === value)) entries.push([value, nameOf(key, value)]);
    // The model the default stands for, as Claude Code names it, or else the one it picked last.
    const model = (chat.models && defaultModel(chat.models)) || chat.model;
    entries.push(["", key === "model" && model ? `Default (${nameOf("model", model)})` : "Default"]);
  }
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
  return [...menu.children].filter((node) => node.matches("button:not(:disabled)"));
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
  return subMenu("effort", "Effort", effort ? nameOf("effort", effort) : "Default", choicesOf("effort", $("model-menu")));
}

// The entry *More models*, where Claude Code names models there.
function moreEntry() {
  const chat = chatOf(selected.name);
  const more = moreModels(modelsOf(chat));
  if (!more.length) return [];
  const chosen = more.find(([v]) => v === chosenOf(chat, "model"));
  return subMenu("more", "More models", chosen?.[1] ?? "", choicesOf("model", $("model-menu"), more));
}

// The entry that restarts the chat's Claude Code, where the chat holds one. It waits while
// Claude Code works, asks, or runs Remote Control.
function restartEntry() {
  const workspace = selected;
  const claude = held[workspace.name];
  if (!claude) return [];
  const entry = element("button", { type: "button", id: "restart-entry", role: "menuitem", disabled: !isIdle(workspace.name, claude) },
    element("span", { className: "label", textContent: "Restart Claude Code" }));
  entry.addEventListener("click", () => {
    $("model-menu").hidePopover();
    restart(workspace);
  });
  return [element("hr"), entry];
}

// The switch of fast mode, where the chosen model takes it. It is billed at a higher rate; paused
// after a rate limit, it counts as on.
function fastEntry() {
  const { name } = selected;
  const chat = chatOf(name);
  const { model, fast } = optionsOf(chat);
  if (!takesFast(modelsOf(chat), model)) return [];
  const paused = Boolean(fast) && held[name]?.fast.state === "cooldown";
  const toggle = element("h5-switch", { checked: fastRuns(chat), ariaLabel: "Fast mode" });
  toggle.addEventListener("change", () => setOption("fast", toggle.checked));
  return [element("label", { id: "fast-entry", className: "toggle" },
    element("span", { className: "label", textContent: "Fast mode" }),
    element("span", { className: "aside", textContent: `${paused ? "Paused for now · b" : "B"}illed at a higher rate` }),
    toggle)];
}

// An entry of the model's menu that opens a menu of `entries` beside it.
function subMenu(id, label, aside, entries) {
  const sub = element("div", { id: `${id}-menu`, className: "choices", role: "menu", ariaLabel: label, popover: "auto" });
  const row = element("button", { type: "button", id: `${id}-entry`, role: "menuitem", ariaHasPopup: "menu", ariaExpanded: "false" },
    element("span", { className: "label", textContent: label }),
    element("span", { className: "aside", textContent: aside }),
    icon('<path d="M6 3.5 10.5 8 6 12.5"/>'));
  sub.append(...entries);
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
    const kept = key === "model" && chatOf(selected.name).modelsKept;
    menu.replaceChildren(...(kept ? [element("p", { className: "kept", textContent: "From the last chat" })] : []),
      ...choicesOf(key, menu),
      ...(key === "model" ? [...moreEntry(), element("hr"), ...effortEntry(), ...fastEntry(), ...restartEntry()] : []));
    const at = button.getBoundingClientRect();
    Object.assign(menu.style, { right: `${innerWidth - at.right}px`, bottom: `${innerHeight - at.top + 6}px` });
  });
  menu.addEventListener("toggle", (event) => {
    if (event.target === menu && event.newState === "open" && !menu.contains(document.activeElement)) focusChosen(menu);
  });
  menu.addEventListener("keydown", (event) => menuKeys(menu, event));
  // The pointer marks as the arrows do, and leaves the menus beside it.
  menu.addEventListener("mouseover", (event) => {
    const entry = event.target.closest("button");
    if (!entry) return;
    entry.focus();
    if (entry.parentElement !== menu) return;
    for (const id of ["effort", "more"]) if (entry.id !== `${id}-entry`) $(`${id}-menu`)?.togglePopover(false);
  });
}

// Opens the menu that holds an option, for its command without a value.
function openChoices(key) {
  $(key === "mode" ? "mode-menu" : "model-menu").togglePopover(true);
  if (key === "effort") $("effort-entry").click();
}

function argsOf({ model, effort, mode, fast }) {
  return [
    ...(model ? ["--model", model] : []),
    ...(effort ? ["--effort", effort] : []),
    ...(mode ? ["--permission-mode", mode] : []),
    ...(fast ? ["--settings", JSON.stringify({ fastMode: true })] : []),
  ];
}

// Puts `nodes` into `parent`, and leaves each one that stands there already in its place, so that
// it keeps its focus and its animation.
function place(parent, nodes) {
  const wanted = new Set(nodes);
  for (const child of [...parent.childNodes]) if (!wanted.has(child)) child.remove();
  nodes.forEach((node, i) => {
    if (parent.childNodes[i] !== node) parent.insertBefore(node, parent.childNodes[i] ?? null);
  });
}

function duration(seconds) {
  return seconds < 60 ? `${seconds}s` : `${Math.floor(seconds / 60)}m ${seconds % 60}s`;
}

// The line at the end of the chat while Claude Code works: what it does, and for how long. It is
// built once, since its animation would begin anew with each drawing. What changes in it is not
// read aloud at each change, as the answer is.
const working = element("div", { className: "message assistant working" },
  Object.assign(element("h5-progress", { ariaLabel: "Claude Code is working" }), { variant: "circular" }),
  element("span", { className: "what", ariaLive: "off" }),
  element("span", { className: "elapsed", ariaLive: "off" }));

function showWorking() {
  const { name } = selected;
  const [, what, elapsed] = working.children;
  const set = (node, text) => { if (node.textContent !== text) node.textContent = text; };
  const { text, at } = opening.has(name) || !held[name] ? { text: "Starting Claude Code", at: null } : held[name].doing;
  const seconds = at == null ? 0 : Math.floor((Date.now() - at) / 1000);
  set(what, text);
  what.title = text;
  set(elapsed, seconds < 1 ? "" : duration(seconds));
}

setInterval(() => { if (selected && working.isConnected) showWorking(); }, 1000);

// A line that opens to `text` where there is one, as a thought and a report do.
function foldNode(kind, label, { uuid, text }, opened) {
  if (!text) return element("div", { className: `message ${kind}`, textContent: label });
  const node = element("details", { className: `message ${kind}`, open: Boolean(opened?.has(uuid)) },
    element("summary", {}, label, icon('<path d="M6 3.5 10.5 8 6 12.5"/>')),
    element("div", { className: "markdown" }, markdown(text)));
  // The transcript replaces what this page heard, and an open one stays open.
  node.addEventListener("toggle", () => (node.open ? opened?.add(uuid) : opened?.delete(uuid)));
  return node;
}

const thoughtNode = (thought, opened) =>
  foldNode("thought", thought.seconds ? `Thought for ${duration(thought.seconds)}` : "Thought", thought, opened);

// What an agent or a command in the background told Claude Code, which the user did not write.
const reportNode = (report, opened) =>
  foldNode(report.failed ? "report failed" : "report", report.about, report, opened);

// Whether the chat stays at its end while what it shows grows, such as by an image that loads:
// until the reader scrolls up.
let staysAtEnd = true;
let chatTop = 0;

const chatIsAtEnd = () => {
  const box = $("chat");
  return box.scrollHeight - box.scrollTop - box.clientHeight < 40;
};

// The place is kept at once: the event comes later, and the reader may have scrolled up by then.
function scrollToEnd() {
  const box = $("chat");
  box.scrollTop = box.scrollHeight;
  chatTop = box.scrollTop;
}

// Reads the place itself, since the event of a reader who just scrolled up is still to come.
function chatStaysAtEnd() {
  if ($("chat").scrollTop < chatTop && !chatIsAtEnd()) staysAtEnd = false;
  return staysAtEnd;
}

$("chat").addEventListener("scroll", () => {
  staysAtEnd = chatIsAtEnd() || chatStaysAtEnd();
  chatTop = $("chat").scrollTop;
});

// Who opens a line of the chat reads it, so the chat does not leave it for its end.
$("chat").addEventListener("click", (event) => { if (event.target.closest("summary")) staysAtEnd = false; });

// An image in the chat: a button that shows it as large as it fits. Where it cannot be shown, such
// as one whose file is gone, `instead` takes its place. `src` may be a promise.
function pictureNode(src, name, instead) {
  const image = element("img", { alt: name, loading: "lazy" });
  const button = element("button", { type: "button", className: "picture", title: name, ariaLabel: `Show ${name}` }, image);
  // It takes its room only now.
  image.addEventListener("load", () => { if (chatStaysAtEnd()) scrollToEnd(); });
  const fail = () => button.replaceWith(instead());
  image.addEventListener("error", fail);
  Promise.resolve(src).then((address) => { image.src = address; }, fail);
  button.addEventListener("click", () => {
    $("picture").replaceChildren(element("img", { src: image.src, alt: name }));
    $("picture").headline = name;
    $("picture").show();
  });
  return button;
}

$("picture").addEventListener("click", () => $("picture").close());

const picturesNode = (images) => element("div", { className: "pictures" },
  ...images.map((src, i) => pictureNode(src, `image ${i + 1}`, () => element("span", { className: "muted", textContent: "[image]" }))));

const fileAddress = (workspace, path) => `/api/v1/workspaces/${encodeURIComponent(workspace)}/file?path=${encodeURIComponent(path)}`;

// The files of a message by their paths, which start at the Workspace's folder where they are
// relative: an image shows, and any other opens in the preview.
function filesNode(workspace, paths) {
  return element("ul", { className: "files" }, ...paths.map((path) => {
    // Without the time that an upload has before its name.
    const name = path.split("/").pop().replace(path.includes("/.brood/uploads/") ? /^\d+-/ : "", "");
    const link = () => {
      const button = element("button", { type: "button", className: "file", textContent: name, title: path });
      button.addEventListener("click", () => {
        previewOpener = button;
        openPreview(path.replace(/[%#:]/g, encodeURIComponent));
      });
      return button;
    };
    if (!isImage(path)) return element("li", {}, link());
    const address = path.startsWith("/") ? fileAddress(workspace, path)
      : folderEntries({ name: workspace }, null).then(({ path: folder }) => fileAddress(workspace, `${folder}/${path}`));
    return element("li", {}, pictureNode(address, name, link));
  }));
}

const userNode = (workspace, { text, files, images }) => element("div", { className: "message user" },
  ...(text ? [element("div", { className: "bubble", textContent: text })] : []),
  ...(images?.length ? [picturesNode(images)] : []),
  ...(files?.length ? [filesNode(workspace, files)] : []));

// What is drawn of the prompts that the history does not hold yet.
const waitingNodes = new WeakMap();

// Draws the chat. It stays at its end where it was there, or where `toEnd` asks for it.
function renderChat(toEnd = true) {
  if (!selected) return;
  const name = selected.name;
  const chat = chatOf(name);
  const claude = held[name];
  const isAtEnd = toEnd || chatStaysAtEnd() || chatIsAtEnd();
  showOptions(chat);
  showSuggestion();
  renderAttachments();
  const nodes = [...(histories[name]?.end == null ? chat.before ?? [] : []), ...chat.messages].map((m) => {
    // Built once, so that a drawing loads no image again and takes no focus.
    if (m.role === "user") {
      if (!waitingNodes.has(m)) waitingNodes.set(m, userNode(name, m));
      return waitingNodes.get(m);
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
  if (opening.has(name) || (claude?.busy && !claude.questions.size)) {
    nodes.push(working);
    showWorking();
  }
  place($("messages"), nodes);
  renderHistory();
  renderQuestions();
  showChatState();
  showRemote();
  $("chat-empty").hidden = nodes.length > 0 || $("history").childElementCount > 0;
  staysAtEnd = isAtEnd;
  if (isAtEnd) scrollToEnd();
}

// Draws the chat soon, once for all that came meanwhile.
let drawing = null;

function draw(name) {
  if (selected?.name !== name) return;
  drawing ??= setTimeout(() => {
    drawing = null;
    renderChat(false);
  }, 30);
}

// The history of the chat's conversation, read from its transcript, with what Claude Code said
// since.

const histories = {};
// What is known of the chat's conversation while this page does not hold it, by Workspace name: its
// `id`, its `state`, the `session` of Brood that runs it, whether a chat holds that one (`isHeld`)
// and a page writes to it (`isAttached`), and `why` nobody knows.
const conversationStates = {};

function historyOf(name) {
  const chat = chatOf(name);
  if (!chat.conversation) return null;
  if (histories[name]?.id !== chat.conversation) {
    // A copy shows what the conversation before it said, until its own transcript is read.
    const before = histories[name]?.shown ?? [];
    histories[name] = new History(name, chat.conversation);
    histories[name].inherited = before;
  }
  return histories[name];
}

// What was said, in order: the transcript as far as it was read, and what this page heard since. A
// message stands there once, by its `uuid` (§6). One from before what was read is left out.
function spokenIn(name) {
  const history = historyOf(name);
  const shown = [...(history?.shown ?? [])];
  const first = shown.find((message) => !message.isQueued);
  for (const message of held[name]?.live ?? []) {
    if (history?.has(message.uuid) || (first?.at && message.at && message.at < first.at)) continue;
    let place = shown.length;
    while (place > 0 && message.at && shown[place - 1].at > message.at) place -= 1;
    shown.splice(place, 0, message);
  }
  return shown;
}

function stateShown(name) {
  const known = conversationStates[name];
  return known && known.id === chatOf(name).conversation ? known : null;
}

// Whether a prompt must wait: another process writes the conversation, or may
// (API-conversations-listed-by-transcript §7, API-chat-holds-one-restartable-claude §10).
function isBlocked(name) {
  const known = stateShown(name);
  return Boolean(known && known.state !== "ended" && !chatOf(name).copy && !held[name]);
}

function showSend() {
  const { name } = selected;
  $("send").disabled = opening.has(name) || uploading(name) || isBlocked(name);
}

// A tool Claude Code used, as a line that opens to its input and its result. Both are filled in
// once it is open, since a long history holds many.
function stepNode(steps, tool, isRunning) {
  let step = steps.get(tool.id);
  if (!step) {
    const node = element("details", { className: "step" },
      element("summary", {}, element("span", { className: "step-name", textContent: tool.name }),
        element("span", { className: "step-about", textContent: tool.about, title: tool.about }),
        element("span", { className: "step-outcome" })));
    step = { node, tool };
    steps.set(tool.id, step);
    node.addEventListener("toggle", () => fillStep(step));
  }
  step.tool = tool;
  const state = tool.result ? (tool.result.failed ? "failed" : "done") : isRunning ? "running" : "open";
  if (step.node.dataset.state !== state) {
    step.node.dataset.state = state;
    // The color alone says it to nobody who cannot see it.
    step.node.querySelector(".step-outcome").textContent = { failed: "failed", running: "running" }[state] ?? "";
    fillStep(step);
  }
  return step.node;
}

function fillStep({ node, tool }) {
  if (!node.open) return;
  const part = (label, text) => [element("div", { className: "step-label", textContent: label }), element("pre", { textContent: text })];
  const resultParts = ({ text, images }) => {
    const [label, pre] = part("Result", text || "(empty)");
    return [label, ...(text || !images.length ? [pre] : []), ...(images.length ? [picturesNode(images)] : [])];
  };
  // What stands there stays, since the user may read it.
  if (tool.input && !node.querySelector(".input")) node.append(element("div", { className: "input" }, ...part("Input", tool.input)));
  if (tool.result && !node.querySelector(".result")) node.append(element("div", { className: "result" }, ...resultParts(tool.result)));
}

function renderHistory() {
  const { name } = selected;
  const history = historyOf(name);
  const metas = held[name]?.metas;
  const nodes = [];
  if (history?.earlier) {
    const earlier = facetButton("Show earlier messages", "text", { className: "earlier" });
    earlier.addEventListener("click", () => showEarlier(earlier, history));
    nodes.push(earlier);
  }
  if (history?.unreadable) {
    nodes.push(element("div", { className: "message error" },
      element("div", { className: "markdown", textContent: "This page cannot read the history of this conversation. Claude Code may have changed its form; `claude --resume` in the terminal shows it." }),
      toTerminal("Open the terminal", null)));
  }
  if (history?.error) {
    const again = facetButton("Try again");
    again.addEventListener("click", lookAtConversation);
    nodes.push(element("div", { className: "message error" },
      element("div", { className: "markdown", textContent: `The history could not be read: ${history.error}` }), again));
  }
  const steps = history?.steps ?? new Map();
  for (const message of grouped(spokenIn(name))) {
    if (message.role === "tools") {
      const key = `group ${message.tools[0].id}`;
      if (!steps.has(key)) steps.set(key, element("div", { className: "message steps", ariaLive: "off" }));
      place(steps.get(key), message.tools.map((tool) => stepNode(steps, tool, Boolean(held[name]?.runs(tool.id)))));
      nodes.push(steps.get(key));
      continue;
    }
    if (message.role === "sent") {
      const key = `sent ${message.id}`;
      if (!steps.has(key)) {
        steps.set(key, element("div", { className: "message sent" },
          ...(message.caption ? [element("div", { className: "caption", textContent: message.caption })] : []), filesNode(name, message.files)));
      }
      nodes.push(steps.get(key));
      continue;
    }
    const meta = message.role === "assistant" ? metas?.get(message.uuid) : undefined;
    // Each is built once, since a long history is drawn again with every answer.
    if (!message.node || message.metaShown !== meta || message.repository !== repositories[name]) {
      message.metaShown = meta;
      message.repository = repositories[name];
      message.node = message.role === "user"
        ? userNode(name, message)
        : message.role === "thought" ? thoughtNode(message, history?.opened)
        : message.role === "report" ? reportNode(message, history?.opened)
        : element("div", { className: "message assistant" }, element("div", { className: "markdown" }, markdown(message.text)),
          ...(meta ? [element("div", { className: "meta", textContent: meta })] : []));
    }
    nodes.push(message.node);
  }
  place($("history"), nodes);
}

// A button that goes to the tab Terminal, and opens the Session there where one is given.
function toTerminal(label, info) {
  const button = facetButton(label);
  button.addEventListener("click", () => {
    if (info) openSession(info, false);
    else showTab("terminal");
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

// What Claude Code asks and waits for (§8). Each question is built once, so that an answer typed in
// part stays while the chat goes on. Below them, a badge says that the chat waits for the user.

const questionNodes = new WeakMap();
const needsInput = Object.assign(element("h5-tag", { className: "needs-input", textContent: "Needs your input" }), { tone: "warning", active: true });

function renderQuestions() {
  const claude = held[selected.name];
  const nodes = [...(claude?.questions ?? [])].map(([id, request]) => {
    if (!questionNodes.has(request)) questionNodes.set(request, questionNode(claude, id, request));
    return questionNodes.get(request);
  });
  const shown = [...$("questions").children].filter((node) => node !== needsInput);
  if (shown.length === nodes.length && nodes.every((node, i) => node === shown[i])) return;
  $("questions").replaceChildren(...nodes, ...(nodes.length ? [needsInput] : []));
  // Where one left, the next moves under the pointer; a double click must not answer it unread.
  if (nodes.length && shown.some((node) => !nodes.includes(node))) {
    $("questions").inert = true;
    setTimeout(() => { $("questions").inert = false; }, 600);
  }
}

function questionNode(claude, id, request) {
  const input = request.input ?? {};
  const respond = (response) => {
    try {
      claude.answer(id, response);
    } catch (e) {
      alert(e.message);
    }
  };
  const button = (textContent, onClick, variant = "outlined") => {
    const made = facetButton(textContent, variant);
    made.addEventListener("click", onClick);
    return made;
  };
  const deny = (label) => button(label, () => respond({ behavior: "deny", message: "The user declined it." }), "text");
  if (request.tool_name === "AskUserQuestion" && Array.isArray(input.questions)) {
    return askingNode(input, (answers) => respond({ behavior: "allow", updatedInput: { ...input, answers } }), deny("Decline"));
  }
  const { tool_name: tool, display_name: title } = request;
  const parts = [element("div", { className: "ask", textContent: `Claude Code asks to use ${title && title !== tool ? `${title} (${tool})` : tool}` })];
  if (request.description) parts.push(element("div", { textContent: request.description }));
  if (request.decision_reason) parts.push(element("div", { className: "about", textContent: request.decision_reason }));
  // All of the input shows, since all of it is allowed. A plan and a command read better as such.
  const { plan, command: line, ...rest } = input;
  const isPlan = tool === "ExitPlanMode" && typeof plan === "string";
  const isCommand = tool === "Bash" && typeof line === "string" && plan === undefined;
  if (isPlan) parts.push(element("div", { className: "markdown" }, markdown(plan)));
  if (isCommand) parts.push(element("pre", { textContent: line }));
  const others = isPlan ? { ...rest, ...(line === undefined ? {} : { command: line }) } : isCommand ? rest : input;
  if (!(isPlan || isCommand) || Object.keys(others).length) parts.push(element("pre", { textContent: JSON.stringify(others, null, 2) }));
  return element("div", { className: "question", role: "group", ariaLabel: "A question of Claude Code" },
    element("div", { className: "body" }, ...parts),
    element("div", { className: "footer" }, deny("Deny"), element("span", { className: "spacer" }),
      button("Allow", () => respond({ behavior: "allow", updatedInput: input }), "tonal")));
}

// The questions of `AskUserQuestion` as one card, as Claude's own: one question at a time, its
// options as rows with a letter, and "Something else" last, which opens a field below it. A footer
// pages between the questions and sends them all once each has an answer.
function askingNode(input, send, decline) {
  const asked = input.questions.map((question, n) => choiceOf(question, n, () => moved(n)));
  let at = 0;
  const count = element("span", { className: "count" });
  const chevron = (d, ariaLabel) => element("h5-icon-button", { ariaLabel }, icon(`<path d="${d}"/>`));
  const previous = chevron("M10 3.5 5.5 8l4.5 4.5", "Previous question");
  const next = chevron("M6 3.5 10.5 8 6 12.5", "Next question");
  const pager = element("div", { className: "pager", hidden: asked.length < 2 }, previous, count, next);
  const sendButton = facetButton(asked.length > 1 ? "Send all" : "Send", "filled", { className: "send-answers" });
  const card = element("div", { className: "question asking", role: "group", ariaLabel: "A question of Claude Code", tabIndex: -1 },
    ...asked.map(({ node }) => node),
    element("div", { className: "footer" }, decline, element("span", { className: "spacer" }), pager, sendButton));
  // A choice and Enter in the field take the focus into the question shown (`into`); the pager
  // keeps it where it is, unless the page it was on hides or its button turns disabled.
  const show = (n, into = false) => {
    const within = card.contains(document.activeElement);
    at = Math.max(0, Math.min(asked.length - 1, n));
    asked.forEach(({ node }, i) => { node.hidden = i !== at; });
    count.textContent = `${at + 1} of ${asked.length}`;
    previous.disabled = at === 0;
    next.disabled = at === asked.length - 1;
    if (!within) return;
    if (into) asked[at].focus();
    else if (!card.contains(document.activeElement) || document.activeElement.closest("[hidden]") || document.activeElement.disabled) card.focus();
  };
  const update = () => { sendButton.disabled = asked.some(({ value }) => !value()); };
  // The next question without an answer after the nth, the nth itself last.
  const open = (n) => [...asked.keys()].map((i) => (n + 1 + i) % asked.length).find((i) => !asked[i].value());
  // A single choice moves on to the next question without an answer, where there is one.
  function moved(n) {
    update();
    if (asked[n].multiSelect || asked[n].isOther()) return;
    if (open(n) !== undefined) show(open(n), true);
  }
  previous.addEventListener("click", () => show(at - 1));
  next.addEventListener("click", () => show(at + 1));
  card.addEventListener("input", update);
  sendButton.addEventListener("click", () => {
    if (asked.some(({ value }) => !value())) return;
    send(Object.fromEntries(asked.map(({ question, value }) => [question, value()])));
  });
  // Its letter chooses a row, and the arrows page, unless the focus is in a field. Enter in the
  // field goes on to the next question without an answer, and sends where none is left.
  card.addEventListener("keydown", (event) => {
    if (event.ctrlKey || event.metaKey || event.altKey) return;
    if (event.target.matches("input, textarea, h5-field-text")) {
      if (event.key !== "Enter" || event.isComposing) return;
      event.preventDefault();
      const left = open(at);
      if (left === undefined) sendButton.click();
      else if (left !== at) show(left, true);
      return;
    }
    if (event.key === "ArrowLeft" || event.key === "ArrowRight") {
      show(at + (event.key === "ArrowLeft" ? -1 : 1));
    } else if (/^[a-z]$/i.test(event.key)) {
      const row = asked[at].rows[event.key.toLowerCase().charCodeAt(0) - 97];
      if (!row) return;
      row.click();
    } else {
      return;
    }
    event.preventDefault();
  });
  show(0);
  update();
  return card;
}

// One question: its node, the rows that choose, and what is chosen. "Something else" takes the
// place of a single choice, and stands beside several; chosen off, it keeps its text unsent. The
// rows of a single choice are one stop of Tab, as radio buttons are; the up and down arrows move
// the focus between the rows of either kind.
function choiceOf({ question, header, options, multiSelect }, n, changed) {
  const role = multiSelect ? "checkbox" : "radio";
  const letter = (i) => element("span", { className: "letter", ariaHidden: "true", textContent: String.fromCharCode(65 + i) });
  const mark = () => element("span", { className: "mark", ariaHidden: "true", textContent: "✓" });
  const listed = Array.isArray(options) ? options : [];
  const rows = listed.map((option, i) => element("div", { className: "option", role, ariaChecked: "false", tabIndex: 0 },
    letter(i), element("span", { className: "text" }, element("span", { className: "label", textContent: option.label }),
      ...(option.description ? [element("span", { className: "about", textContent: option.description })] : [])), mark()));
  rows.forEach((row, i) => { row.dataset.value = listed[i].label; });
  // facet's field, which shows no placeholder; its name says what it takes.
  const field = element("h5-field-text", { hidden: true, ariaLabel: `Something else: ${question}` });
  // The field stands beside its row, not in it: a radio's or a checkbox's children are not read.
  const other = element("div", { className: "option other", role, ariaChecked: "false", tabIndex: 0 },
    letter(rows.length), element("span", { className: "text" }, element("span", { className: "label", textContent: "Something else" })), mark());
  const all = [...rows, other];
  const isChecked = (row) => row.ariaChecked === "true";
  const check = (row, on) => {
    row.ariaChecked = String(on);
    if (row !== other) return;
    field.hidden = !on;
    if (on) field.focus();
  };
  // The row that Tab reaches in a single choice: the one last focused or chosen, else the first.
  const rove = (to) => { if (!multiSelect) for (const row of all) row.tabIndex = row === to ? 0 : -1; };
  rove(all[0]);
  for (const row of all) {
    const choose = () => {
      if (multiSelect) check(row, !isChecked(row));
      else for (const each of all) check(each, each === row);
      rove(row);
      changed();
    };
    row.addEventListener("click", choose);
    row.addEventListener("focus", () => rove(row));
    row.addEventListener("keydown", (event) => {
      if (event.key === "ArrowDown" || event.key === "ArrowUp") {
        event.preventDefault();
        all[(all.indexOf(row) + (event.key === "ArrowDown" ? 1 : all.length - 1)) % all.length].focus();
        return;
      }
      if (event.key !== " " && event.key !== "Enter") return;
      event.preventDefault();
      event.stopPropagation();
      choose();
    });
  }
  const groupRole = multiSelect ? "group" : "radiogroup";
  return {
    question,
    multiSelect,
    rows: all,
    isOther: () => isChecked(other),
    focus: () => (all.find(isChecked) ?? all[0]).focus(),
    value: () => [...rows.filter(isChecked).map((row) => row.dataset.value), isChecked(other) ? field.value.trim() : ""].filter(Boolean).join(", "),
    node: element("div", { className: "page", role: "group", ariaLabel: `Question ${n + 1}: ${question}` },
      ...(header ? [element("h5-tag", { className: "header", textContent: header })] : []),
      element("div", { className: "ask", textContent: question }),
      element("div", { className: "options", role: groupRole, ariaLabel: question }, ...all, field)),
  };
}

// What the line above the prompt says of Remote Control and of the conversation, and what it offers
// there (API-chat-holds-one-restartable-claude §7, §10, API-conversations-listed-by-transcript §7).
function showChatState() {
  const { name } = selected;
  const workspace = selected;
  const chat = chatOf(name);
  const claude = held[name];
  const known = stateShown(name);
  showSend();
  const info = known?.session == null ? null : listed.find((s) => s.id === known.session && !s.exit);
  // Built again only when it changed, so that the focus stays on its buttons.
  const key = JSON.stringify([name, known, info?.kind, chat.copy, chat.foreign, chat.conversation, chat.anew, Boolean(claude), claude?.remote, opening.has(name)]);
  if ($("chat-state").dataset.key === key) return;
  $("chat-state").dataset.key = key;
  const shown = [];
  const say = (textContent) => shown.push(element("span", { textContent }));
  const offer = (textContent, onClick) => {
    const button = facetButton(textContent);
    button.addEventListener("click", onClick);
    shown.push(button);
  };
  if (chat.anew) say("The earlier conversation was not found; a new one began.");
  const offerCopy = (label = "Go on in a copy") => offer(label, () => {
    if (chat.copy) delete chat.copy;
    else chat.copy = true;
    saveChat(name, chat);
    showChatState();
    $("prompt-text").focus();
  });
  if (claude) {
    const { state, url, why } = claude.remote;
    if (state === "connecting") say("Remote Control is connecting…");
    else if (state === "on") say(`Remote Control is on: this chat and claude.ai share the conversation.${why ? ` It could not be switched off: ${why}` : ""}`);
    else if (state === "failed") say(`Remote Control lost its connection: ${why}`);
    else if (why) say(`Remote Control is off: ${why}`);
    if (url) shown.push(element("a", { href: url, target: "_blank", rel: "noopener noreferrer", textContent: "Open it on claude.ai" }));
  } else if (known && !opening.has(name)) {
    if (chat.copy) {
      say("The next prompt goes on in a copy of this conversation.");
      offerCopy("Not in a copy");
    } else if (known.isHeld) {
      say(known.isAttached ? "Another page holds this chat, and this one follows it." : "The connection to Claude Code closed.");
      offer("Go on here", () => regain(workspace, chat, known.session));
      if (known.isAttached) offerCopy();
    } else if (known.state === "running") {
      say(known.session == null ? "Claude Code runs this conversation, and the chat follows it. It takes a prompt here once that ended."
        : `Session ${known.session} runs this conversation, and the chat follows it. It takes a prompt here once that ended.`);
      if (info?.kind === "terminal") shown.push(toTerminal("Open its terminal", info));
      offerCopy();
    } else if (known.state === "unknown") {
      say(`Whether Claude Code runs this conversation is not known: ${known.why ?? "no reason given"}. Two that write it lose messages.`);
      offerCopy();
    } else if (chat.foreign) {
      say("A Claude Code of this Workspace that Brood did not start, such as one in a terminal, may have this conversation open, which Brood does not see.");
      offerCopy();
    }
  }
  $("chat-state").replaceChildren(...shown);
  $("chat-state").hidden = !shown.length;
}

// Asks what is known of the chat's conversation now. Where the question fails, nobody knows.
async function askState(workspace, chat) {
  const id = chat.conversation;
  const known = { id, state: "ended", session: null, isHeld: false, isAttached: false, why: null };
  const answered = () => {
    if (chats[workspace.name] === chat) conversationStates[workspace.name] = known;
    return known;
  };
  // The process of this chat comes first: it may not have said its conversation yet.
  let sessions = null;
  if (chat.process) {
    try {
      sessions = await fetchSessions(workspace);
    } catch (e) {
      Object.assign(known, { state: "unknown", why: e.message ?? String(e) });
      return answered();
    }
    const own = ownOf(chat.process, sessions);
    if (own) {
      Object.assign(known, { state: "running", session: own.id, isHeld: true, isAttached: own.attached });
      return answered();
    }
    // It may have said something after the last page closed, which its transcript then holds.
    const { named } = chat.process;
    if (named && named !== id) {
      try {
        const { conversations } = await listConversations(workspace.name);
        if (chat.process?.named === named && conversations.some((c) => c.id === named)) {
          if (!chat.process.isCopy && chats[workspace.name] === chat) delete histories[workspace.name];
          chat.conversation = named;
          delete chat.process.isCopy;
          delete chat.foreign;
          return askState(workspace, chat);
        }
      } catch (e) {
        Object.assign(known, { state: "unknown", why: e.message ?? String(e) });
        return answered();
      }
    }
    known.isGone = true;
  }
  try {
    const { conversations, unknown } = id ? await listConversations(workspace.name) : { conversations: [], unknown: null };
    const found = conversations.find((c) => c.id === id);
    // One without a transcript cannot be running here, unless nobody knows what runs.
    Object.assign(known, { state: found?.state ?? (unknown ? "unknown" : "ended"), session: found?.session ?? null, why: unknown });
    // Nor can it be resumed: its transcript is gone, such as with an earlier container.
    known.isMissing = Boolean(id && !found && !unknown);
  } catch (e) {
    Object.assign(known, { state: "unknown", why: e.message ?? String(e) });
  }
  if (known.session !== null) {
    sessions ??= await fetchSessions(workspace).catch(() => []);
    const session = sessions.find((s) => s.id === known.session);
    if (session && isHeld(session)) {
      Object.assign(known, { state: "running", session: session.id, isHeld: true, isAttached: session.attached });
    }
  }
  return answered();
}

// The Session of a chat's process among those that run. The ids begin again with the Brood Server,
// so the command and the start say whether it is it.
function ownOf({ session, started }, sessions) {
  return sessions.find((s) => s.id === session && isHeld(s) && [null, s.started].includes(started));
}

// The process of the chat is gone. A copy that never said its id is still to be made.
function forget(chat) {
  if (chat.process?.isCopy) chat.copy = true;
  delete chat.process;
}

// The chat's conversation has no transcript, so it begins a new one with the options it has, and
// the line above the prompt says so until another conversation is chosen.
function begunAnew(name, chat) {
  chat.conversation = null;
  delete chat.copy;
  delete chat.foreign;
  chat.anew = true;
  delete histories[name];
  delete conversationStates[name];
  saveChat(name, chat);
}

// Looks at the chat's conversation anew: whether it runs, and what its transcript says since. The
// process of the chat that nobody writes to is attached to again (§6).
let looking = null;
async function lookAtConversation() {
  const workspace = selected;
  if (!workspace || locked) return;
  const { name } = workspace;
  const chat = chatOf(name);
  // One look at a time; the Workspace selected since gets its own.
  if (looking === chat || opening.has(name)) return;
  looking = chat;
  try {
    if (!held[name] && (chat.conversation || chat.process)) {
      const known = await askState(workspace, chat);
      if (chats[name] !== chat || held[name] || opening.has(name)) return;
      if (known.isGone && chat.process) {
        forget(chat);
        // What the transcript holds was taken up.
        const isRead = await refresh(workspace, chat);
        if (chats[name] !== chat || held[name] || opening.has(name)) return;
        noteLost(chat, () => false, isRead);
        saveChat(name, chat);
        draw(name);
        return;
      }
      // One chosen to go on in a copy leaves the original alone.
      if (known.isHeld && !known.isAttached && !chat.copy) {
        await regain(workspace, chat, known.session);
      }
    }
    await refresh(workspace, chat);
  } finally {
    if (looking === chat) looking = null;
  }
}

// Reads what the transcript says since, and takes from the chat what it holds by now. It answers
// whether the transcript was read to its end, or there is none.
async function refresh(workspace, chat) {
  const { name } = workspace;
  const history = chats[name] === chat ? historyOf(name) : null;
  let isRead = true;
  if (history) {
    try {
      await history.latest();
      history.error = null;
    } catch (e) {
      isRead = e.status === 404;
      // Claude Code writes the transcript with the first prompt.
      history.error = e.status === 404 && (held[name] || chat.process || chat.before) ? null : e.message ?? String(e);
    }
    if (chats[name] !== chat) return false;
    if (history.end !== null && !history.unreadable) delete chat.before;
  }
  settle(name, chat);
  draw(name);
  return isRead;
}

// A prompt that Claude Code took up stands in what it said, and leaves the chat's own messages.
function settle(name, chat) {
  const history = histories[name]?.id === chat.conversation ? histories[name] : null;
  const live = held[name]?.live ?? [];
  const kept = chat.messages.filter((m) => !m.uuid || !(history?.has(m.uuid) || live.some((l) => l.uuid === m.uuid)));
  if (kept.length !== chat.messages.length) chat.messages = kept;
  if (held[name] && history) held[name].live = live.filter((m) => !history.has(m.uuid));
  saveChat(name, chat);
}

// Says it of each prompt that went lost with its connection or its process; the text stays to be
// read.
function noteLost(chat, isKnown, isRead = true) {
  const lost = chat.messages.filter((m) => m.role === "user" && m.uuid && !m.isLost && !isKnown(m.uuid));
  if (!lost.length) return;
  for (const message of lost) message.isLost = true;
  chat.messages.push({ role: "error", text: isRead
    ? "Claude Code ended or lost its connection before it took up the prompt above. Send it again."
    : "Claude Code ended, and the history could not be read. Whether it took up the prompt above is not known." });
}

// Goes on with the Claude Code that a page held before: this one before a reload, or another.
async function regain(workspace, chat, session) {
  const { name } = workspace;
  if (held[name] || opening.has(name)) return;
  opening.add(name);
  draw(name);
  try {
    const claude = await attachTo(workspace, chat, session);
    setTimeout(async () => {
      if (held[name] !== claude || chats[name] !== chat) return;
      const isRead = await refresh(workspace, chat);
      if (!isRead || held[name] !== claude || chats[name] !== chat) return;
      noteLost(chat, (uuid) => claude.known.has(uuid) || claude.waiting.has(uuid));
      saveChat(name, chat);
      draw(name);
    }, 3000);
  } catch {
    // The next look says what is so then.
  } finally {
    opening.delete(name);
  }
  await refresh(workspace, chat);
}

function openConversation(workspace, id) {
  if (!newChat()) return;
  Object.assign(chatOf(workspace.name), { conversation: id, foreign: true });
  saveChat(workspace.name, chatOf(workspace.name));
  renderChat();
  lookAtConversation();
}

// What runs elsewhere is followed, while the page and the chat are in view
// (API-conversations-listed-by-transcript §7). Where nobody knew what runs, it is asked again now
// and then, since the reason may have passed.
let ticks = 0;
setInterval(() => {
  ticks += 1;
  if (!selected || locked || document.hidden || $("workspace").hidden || current() !== "claude" || held[selected.name]) return;
  const state = stateShown(selected.name)?.state;
  if (state === "running" || chatOf(selected.name).process || (state === "unknown" && ticks % 5 === 0)) lookAtConversation();
}, 3000);
document.addEventListener("visibilitychange", () => {
  if (!document.hidden && selected && !$("workspace").hidden && current() === "claude") lookAtConversation();
});

// The menu of the conversations: each by its title, or the time of its last change until that is
// read, and whether it runs. Under the chat's own stand the user's prompts.
const MOST_CONVERSATIONS = 30;

// The user's prompts in the chat's conversation, as entries that go to their place in the chat, the
// first above. Where the transcript holds earlier messages, one more entry reads them.
function promptEntries(menu, workspace) {
  const { name } = workspace;
  const history = historyOf(name);
  const entryOf = (text, onClick) => {
    const entry = element("button", { type: "button", role: "menuitem", className: "prompt-entry", title: text.slice(0, 500) },
      element("span", { className: "label", textContent: text.replace(/\s+/g, " ").slice(0, 120) }));
    entry.addEventListener("click", onClick);
    return entry;
  };
  const entries = spokenIn(name).filter((m) => m.role === "user").map((message) => entryOf(message.text || "(an image)", () => {
    menu.hidePopover();
    showMessage(message);
  }));
  if (!history?.earlier) return entries;
  const earlier = entryOf("Show earlier prompts", async () => {
    earlier.disabled = true;
    await showEarlier(earlier, history);
    if (!still(workspace) || historyOf(name) !== history || !menu.matches(":popover-open")) return;
    const isFocused = menu.contains(document.activeElement) || document.activeElement === document.body;
    const before = [...menu.querySelectorAll(".prompt-entry")];
    const anew = promptEntries(menu, workspace);
    before[0].before(...anew);
    for (const entry of before) entry.remove();
    if (isFocused) anew[0]?.focus();
  });
  earlier.classList.add("earlier-prompts");
  return [earlier, ...entries];
}

// Brings a message of the history into view and marks it for a moment.
function showMessage(message) {
  // A history drawn anew may have built the message again.
  const node = message.node;
  if (!node?.isConnected) return;
  node.scrollIntoView({ block: "start" });
  node.classList.remove("found");
  // The mark starts again where the same prompt is chosen twice.
  void node.offsetWidth;
  node.classList.add("found");
  node.addEventListener("animationend", () => node.classList.remove("found"), { once: true });
}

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
  // The chat's own stays in the list, since its prompts stand below it.
  const shown = all.filter((c, n) => n < MOST_CONVERSATIONS || c.id === chatOf(workspace.name).conversation);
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
  menu.replaceChildren(...entries.flatMap(({ c, entry }) => (c.id === chatOf(workspace.name).conversation ? [entry, ...promptEntries(menu, workspace)] : [entry])),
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

// An error with what Claude Code printed to stderr, which the chat shows with it.
function failure(text, stderr = "") {
  return Object.assign(new Error(text), { stderr: stderr.trim() });
}

// Why a Claude Code ended that nobody asked to.
function endOfHeld(claude) {
  const { exit, stderr, other, error } = claude;
  if (!exit) return failure(error ?? "The connection to Claude Code closed.", stderr);
  if (exit.code === 127) return failure("Claude Code did not start; is it installed in the Workspace?", stderr);
  const how = exit.signal ? `signal ${exit.signal}` : `status ${exit.code}`;
  return failure(`${other.trim() ? `${other.trim()}\n\n` : ""}Claude Code ended with ${how}; the next prompt starts it again.`, stderr);
}

// Attaches to the Session of an open Claude Code, which is the chat's from then on.
// `given` are the options it was started with, where this page starts it.
async function attachTo(workspace, chat, session, given = null) {
  const { name } = workspace;
  const claude = new Held(name, session, (kind, value) => heard(workspace, chat, claude, kind, value));
  claude.options = given ?? { ...optionsOf(chat) };
  // The options it refused, which need another process.
  claude.renew = new Set();
  // One that ends while it starts is told by who started it.
  claude.isStarting = given !== null;
  // The kept output may lack the link by now.
  if (chat.process?.session !== session) chat.process = { session, started: null };
  const { remote } = chat.process;
  if (remote?.url) claude.remote = { ...remote };
  held[name] = claude;
  try {
    await claude.attach(wsBase);
  } catch (e) {
    if (held[name] === claude) delete held[name];
    throw e;
  }
  saveChat(name, chat);
  if (given === null) askModels(name, chat, claude);
  // A page opened later tells by its start that the Session is the same one.
  fetchSessions(workspace).then((sessions) => {
    if (chat.process?.session !== session) return;
    chat.process.started = sessions.find((s) => s.id === session)?.started ?? null;
    saveChat(name, chat);
  }).catch(() => {});
  return claude;
}

// Asks a Claude Code that runs already for its models again, since the account may be offered
// others since its start. Claude Code 2.1.352 keeps the model, the effort, and the mode chosen
// through a repeated `initialize`. One that refuses, names none, or does not answer leaves the
// chat's models as they are.
async function askModels(name, chat, claude) {
  let models;
  try {
    models = await claude.initialize();
  } catch {
    return;
  }
  if (held[name] !== claude) return;
  tookModels(name, chat, models);
  keptFast(name, chat, claude, false);
}

// The menus offer what this Claude Code knows, from now on and after a reload. Models kept from
// the chat before give way to this answer, and lose their mark; one that names none leaves them,
// marked.
function tookModels(name, chat, models) {
  if (!models.length || chats[name] !== chat) return;
  chat.models = models;
  delete chat.modelsKept;
  saveChat(name, chat);
  if (selected?.name === name) showOptions(chat);
}

// Starts Claude Code for the chat, or goes on with the one that still runs for it. It throws where
// it does not start, and with `isBlocked` where another process writes the conversation
// (API-chat-holds-one-restartable-claude §10).
async function openClaude(workspace, chat) {
  const { name } = workspace;
  const toCopy = () => chat.copy === true && Boolean(chat.conversation);
  if (held[name] && !toCopy()) return held[name];
  opening.add(name);
  draw(name);
  try {
    if ((chat.conversation || chat.process) && !toCopy()) {
      const known = await askState(workspace, chat);
      // It may have been a copy that said nothing, which is then made anew.
      if (known.isGone) forget(chat);
      if (known.isMissing) begunAnew(name, chat);
      if (known.isHeld && !known.isAttached && !toCopy()) return await attachTo(workspace, chat, known.session);
      if (known.state !== "ended" && !toCopy()) throw Object.assign(new Error("Another Claude Code runs this conversation."), { isBlocked: true });
    }
    let isCopy = toCopy();
    for (;;) {
      const extras = [
        ...(settings.promptSuggestions ? [["--prompt-suggestions"]] : []),
        // Without it, Claude Code says that it thought, and not what.
        ["--thinking-display", "summarized"],
      ].filter(([option]) => !unknownOptions[name]?.has(option));
      // What is chosen from now on goes to it once it answers.
      const given = { ...optionsOf(chat) };
      const session = await startHeld(name, [
        ...extras.flat(),
        ...(chat.conversation ? ["--resume", chat.conversation, ...(isCopy ? ["--fork-session"] : [])] : []),
        ...argsOf(given),
      ]);
      // Kept before anything else can fail, so that the page finds it again.
      chat.process = { session, started: null, isCopy };
      delete chat.copy;
      saveChat(name, chat);
      const claude = await attachTo(workspace, chat, session, given);
      try {
        tookModels(name, chat, await claude.initialize());
        keptFast(name, chat, claude, false);
      } catch (e) {
        // One that is only slow takes the prompt once it is ready.
        if (claude.over) {
          // A conversation whose transcript the list could not tell is gone, as Claude Code says.
          if (chat.conversation && claude.startupFailure === "resume_target_not_found") {
            begunAnew(name, chat);
            isCopy = false;
            continue;
          }
          // An older Claude Code refuses an option before it reads anything.
          const [, refused] = /unknown option.*?(--[\w-]+)/.exec(claude.stderr) ?? [];
          if (extras.some(([option]) => option === refused)) {
            (unknownOptions[name] ??= new Set()).add(refused);
            continue;
          }
          throw endOfHeld(claude);
        }
        if (!e.late) throw e;
      } finally {
        claude.isStarting = false;
      }
      const chosen = optionsOf(chat);
      const changed = ["model", "effort", "mode", "fast"].filter((key) => chosen[key] !== given[key]);
      await Promise.all(changed.map((key) => applyOption(name, chat, claude, key, chosen[key])));
      if (changed.includes("model") && !changed.includes("fast")) fastAgain(name, chat, claude);
      return claude;
    }
  } finally {
    opening.delete(name);
    draw(name);
  }
}

// What the open Claude Code said, for the chat that holds it.
function heard(workspace, chat, claude, kind, value) {
  const { name } = workspace;
  // The chat was left, and its process ends.
  if (chats[name] !== chat || claude.isLeft) return;
  const options = optionsOf(chat);
  switch (kind) {
    case "conversation":
      if (chat.conversation !== value) {
        // Only a copy goes on from what stood there.
        if (!chat.process?.isCopy) delete histories[name];
        chat.conversation = value;
      }
      if (chat.process) delete chat.process.isCopy;
      delete chat.foreign;
      delete conversationStates[name];
      break;
    case "named":
      if (chat.process) chat.process.named = value;
      break;
    case "mode":
      // The remote side may have changed it.
      if (claude.renew.has("mode")) break;
      options.mode = claude.options.mode = value === "default" ? "" : value;
      break;
    case "suggestion": {
      // Too late where the user typed or sent the next prompt.
      const typed = still(workspace) ? $("prompt-text").value : drafts[name];
      if (typed || claude.busy || !settings.promptSuggestions) return;
      suggested[name] = value;
      if (still(workspace)) showSuggestion();
      return;
    }
    case "result":
      // Without a model asked for, the one it ran with is the default.
      if (!options.model && claude.model) chat.model = claude.model;
      // What went wrong before is over once an answer came. A prompt not taken up yet stays.
      if (!value.failed) {
        chat.messages = chat.messages.filter((m) => m.role === "user" && !m.isLost
          && (claude.waiting.has(m.uuid) || !claude.known.has(m.uuid)));
      }
      // The kept output says it again to a page that attaches.
      if (value.text && !(value.id && chat.messages.some((m) => m.result === value.id))) chat.messages.push({ result: value.id, role: value.failed ? "error" : "assistant", text: value.text, meta: value.meta, stderr: claude.stderr.trim() });
      claude.stderr = "";
      refresh(workspace, chat);
      break;
    case "end":
      if (held[name] === claude) delete held[name];
      if (value === "exit") {
        const { state, why } = claude.remote;
        forget(chat);
        conversationStates[name] = { id: chat.conversation, state: "ended", session: null };
        if (!claude.isStarting && (claude.busy || state !== "off")) {
          const { message, stderr } = endOfHeld(claude);
          const remote = state === "off" ? "" : ` Remote Control ended with it${why ? `: ${why}` : ""}.`;
          for (const prompt of chat.messages) if (prompt.role === "user") prompt.isLost = true;
          chat.messages.push({ role: "error", text: `${message}${remote}`, stderr });
        }
      } else if (value === "taken") {
        conversationStates[name] = { id: chat.conversation, state: "running", session: claude.session, isHeld: true, isAttached: true };
      }
      refresh(workspace, chat);
      break;
    case "change":
      if (chat.process) chat.process.remote = { ...claude.remote };
      if (claude.busy && suggested[name]) delete suggested[name];
      settle(name, chat);
      break;
  }
  saveChat(name, chat);
  draw(name);
}

// Asks a Session to end. One that is gone needs no asking.
async function killSession(name, session) {
  const response = await fetch(`/api/v1/workspaces/${encodeURIComponent(name)}/sessions/${session}/kill`, { method: "POST" });
  if (response.ok || response.status === 404) return;
  throw new Error((await response.json().catch(() => ({}))).error ?? `refused with ${response.status}`);
}

// Ends the process of a chat that this page does not hold, where it still runs.
async function endUnheld(workspace, process) {
  const own = ownOf(process, await fetchSessions(workspace));
  if (own) await killSession(workspace.name, own.id);
}

// Ends the open Claude Code of a chat, and comes back once it ended. It throws where it runs on.
async function endHeld(name, claude) {
  claude.isLeft = true;
  if (held[name] === claude) delete held[name];
  try {
    await killSession(name, claude.session);
    for (let n = 0; n < 100 && !claude.over; n += 1) await new Promise((resolve) => setTimeout(resolve, 100));
    if (!claude.over) throw new Error("it did not end within 10 seconds");
  } finally {
    claude.leave();
  }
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
  const { name } = workspace;
  let text = $("prompt-text").value.trim();
  // A command of the page runs at once; every other one goes to Claude Code.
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
  if (opening.has(name) || uploading(name) || isBlocked(name)) return;
  const files = (attached[name] ?? []).filter((f) => f.state === "done");
  if (!text && !files.length) return;
  const chat = chatOf(name);
  const typedText = text;
  const message = { role: "user", text, files: files.map((f) => f.path), uuid: newId() };
  chat.messages.push(message);
  saveChat(name, chat);
  // One that failed stays, with its error, until the user leaves it out.
  attached[name] = (attached[name] ?? []).filter((f) => f.state === "failed");
  $("prompt-text").value = "";
  fitPrompt();
  dropSuggestion();
  renderChat();
  // Claude Code reads the files where the upload put them, in the Workspace's folder.
  if (files.length) {
    text = `${text || "See the attached files."}\n\nAttached files:\n${files.map((f) => `- ${f.path}`).join("\n")}`;
  }
  try {
    const before = held[name];
    // An option it could not take needs another process.
    if (before?.renew.size && isIdle(name, before)) await endForStart(name, chat, before);
    const claude = await openClaude(workspace, chat);
    claude.prompt(text, message.uuid);
  } catch (e) {
    if (chats[name] !== chat) return;
    if (e.isBlocked) {
      // The prompt goes back, in front of what the user typed since.
      chat.messages = chat.messages.filter((m) => m !== message);
      attached[name] = [...files, ...(attached[name] ?? [])];
      const joined = (since) => [typedText, since].filter(Boolean).join("\n\n");
      if (still(workspace)) $("prompt-text").value = joined($("prompt-text").value);
      else drafts[name] = joined(drafts[name]);
      if (still(workspace)) fitPrompt();
    } else {
      message.isLost = true;
      chat.messages.push({ role: "error", text: e.message ?? String(e), stderr: e.stderr });
    }
    saveChat(name, chat);
    if (still(workspace)) renderChat();
    if (e.isBlocked) lookAtConversation();
  }
});

// The id of a prompt, by which Claude Code's output and its transcript name it. `randomUUID` is
// missing where the page came over plain HTTP from another host.
function newId() {
  if (crypto.randomUUID) return crypto.randomUUID();
  const bytes = crypto.getRandomValues(new Uint8Array(16));
  bytes[6] = (bytes[6] & 0x0f) | 0x40;
  bytes[8] = (bytes[8] & 0x3f) | 0x80;
  const hex = [...bytes].map((b) => b.toString(16).padStart(2, "0")).join("");
  return hex.replace(/^(.{8})(.{4})(.{4})(.{4})/, "$1-$2-$3-$4-");
}

// Whether the chat's Claude Code may end for another: it works on no turn, asks nothing, and runs
// no Remote Control.
function isIdle(name, claude) {
  return !opening.has(name) && !claude.busy && !claude.questions.size && claude.remote.state === "off";
}

// Ends the chat's Claude Code, so that the next start begins another on its conversation.
async function endForStart(name, chat, claude) {
  opening.add(name);
  try {
    await endHeld(name, claude);
    forget(chat);
  } finally {
    opening.delete(name);
  }
}

// Starts the chat's Claude Code anew on its conversation, with its options, so that it names the
// models offered since the one before started. A start that fails says so as a prompt's does.
async function restart(workspace) {
  const { name } = workspace;
  const chat = chatOf(name);
  const claude = held[name];
  if (!claude || !isIdle(name, claude)) return;
  try {
    await endForStart(name, chat, claude);
    await openClaude(workspace, chat);
  } catch (e) {
    if (chats[name] !== chat) return;
    chat.messages.push({ role: "error", text: e.message ?? String(e), stderr: e.stderr });
    saveChat(name, chat);
    if (still(workspace)) renderChat();
    if (e.isBlocked) lookAtConversation();
  }
}

// Begins another chat, whose Claude Code ends with it (§5), and answers whether it did. Another
// conversation keeps the options of the one before, but for the default mode.
function newChat() {
  if (!selected) return false;
  const { name } = selected;
  if (opening.has(name)) {
    alert("Claude Code is starting; try again once it runs.");
    return false;
  }
  const workspace = selected;
  const claude = held[name];
  const before = chatOf(name);
  // One this page does not hold right now, such as after a reload. One that another page took over
  // stays with that page.
  const isElsewhere = !claude && Boolean(before.process && stateShown(name)?.isAttached);
  if (isElsewhere && !confirm("Another page seems to hold the Claude Code of this chat, and it runs on there. Go on?")) return false;
  const unheld = claude || isElsewhere ? null : before.process;
  const ends = [
    unheld ? `The Claude Code of this chat may still run${unheld.remote?.url ? ", with Remote Control on" : ""}.` : "",
    claude?.busy ? "Claude Code is working." : "",
    claude && ["on", "connecting", "failed"].includes(claude.remote.state) ? "Remote Control runs in this chat." : "",
  ].filter(Boolean).join(" ");
  if (ends && !confirm(`${ends} Another conversation ends it. Go on?`)) return false;
  const ending = claude ? endHeld(name, claude) : unheld ? endUnheld(workspace, unheld) : null;
  ending?.catch((e) => alert(`Claude Code of ${name} may run on as Session ${(claude ?? unheld).session}: ${e.message ?? e}\nThe list of Sessions ends it.`));
  const options = { ...optionsOf(before) };
  options.mode ||= presetMode;
  // The models of the chat before are offered, marked as such, until its own Claude Code answers.
  const models = before.models ? { models: before.models, modelsKept: true } : {};
  chats[name] = { form: 2, conversation: null, messages: [], options, model: before.model, ...models };
  delete histories[name];
  delete conversationStates[name];
  saveChat(name, chats[name]);
  dropSuggestion();
  renderChat();
  $("prompt-text").focus();
  return true;
}

// Remote Control, which claude.ai and the Claude app drive. It runs in the chat's own Claude Code,
// so both sides write into one conversation (§7).

function showRemote() {
  const { state, why } = held[selected?.name]?.remote ?? { state: "off" };
  $("remote").pressed = state === "on";
  $("remote").disabled = !selected || opening.has(selected.name) || state === "connecting";
  $("remote").title = state === "on" && !why ? "Remote Control is on; a click ends it"
    : why ? `Remote Control: ${why}` : "Share this chat with claude.ai and the Claude app";
}

async function toggleRemote() {
  const workspace = selected;
  if (!workspace || locked || $("remote").disabled) return;
  const { name } = workspace;
  if (held[name]?.remote.state === "on") return held[name].setRemote(false);
  remoteOn(workspace);
}

// Switches Remote Control on in the chat of `workspace`, which need not be in view.
async function remoteOn(workspace) {
  const { name } = workspace;
  try {
    if (isBlocked(name)) throw new Error("another Claude Code runs this conversation, or may; go on in a copy, or end it first.");
    await (await openClaude(workspace, chatOf(name))).setRemote(true, name);
  } catch (e) {
    alert(`Remote Control of ${name}: ${e.message ?? e}`);
    if (selected?.name === name) lookAtConversation();
  }
}

// The button shows the state Claude Code reports, not the click.
$("remote").addEventListener("change", (event) => { event.preventDefault(); toggleRemote(); });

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
    const remove = element("h5-icon-button", { title: "Leave it out", ariaLabel: `Leave ${f.name} out` }, icon('<path d="M4 4l8 8M12 4l-8 8"/>'));
    remove.addEventListener("click", () => {
      attached[name] = (attached[name] ?? []).filter((other) => other !== f);
      renderAttachments();
    });
    const label = f.state === "uploading" ? `${f.name} · uploading` : f.state === "failed" ? `${f.name} · ${f.error}` : f.name;
    return element("li", { className: f.state, title: f.path ?? f.error ?? f.name },
      f.state === "done" && isImage(f.path) ? thumbOf(name, f) : label, remove);
  }));
  $("attachments").hidden = list.length === 0;
  showSend();
}

// The small image of an attachment, drawn once, or its name where it cannot be shown.
function thumbOf(workspace, file) {
  if (!file.thumb) {
    const image = element("img", { src: fileAddress(workspace, file.path), alt: file.name });
    file.thumb = element("span", {}, image);
    image.addEventListener("error", () => file.thumb.replaceChildren(file.name));
  }
  return file.thumb;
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
// A pasted file, such as a screenshot, is attached. A paste of text goes into the prompt, also
// where it brings a file, as one from a spreadsheet brings its picture.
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
  { name: "remote-control", what: "share this chat with claude.ai, or end that" },
];

// Runs `text` where it names a command of the page. It answers what is left to send to Claude Code:
// all of `text` where it names none, "" where nothing is, and null where the command was refused,
// so that the prompt keeps it.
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
      return newChat() ? "" : null;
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
      if ($("remote").disabled) return refuse("Claude Code is starting, or it is being switched; try again.");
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

// The address on GitHub of the repository in each Workspace's folder, by Workspace name, where
// its remote `origin` is there.
const repositories = Object.create(null);

const markdown = (text) => renderMarkdown(text, repositories[selected?.name]);

// The address on GitHub that the text of a `.git/config` gives `origin`, without any login in it.
function repositoryIn(config) {
  let isOrigin = false;
  for (const line of config.split("\n")) {
    if (/^\s*\[/.test(line)) isOrigin = /^\s*\[remote "origin"\]/.test(line);
    const url = isOrigin && /^\s*url\s*=\s*(\S+)/.exec(line)?.[1];
    const named = url && /^(?:(?:https?|ssh|git):\/\/)?(?:[^@/]*@)?(?:www\.|ssh\.)?github\.com(?::\d+(?=\/))?[:/]([\w-]+)\/([\w.-]+?)(?:\.git)?\/?$/i.exec(url);
    if (url) return named ? `https://github.com/${named[1]}/${named[2]}` : null;
  }
  return null;
}

// Reads it at each look at the Workspace, since it may change, and draws the chat again then.
async function loadRepository(workspace) {
  const { name } = workspace;
  const before = repositories[name];
  const read = async (path) => {
    const response = await fetch(`/api/v1/workspaces/${encodeURIComponent(name)}/file?path=${encodeURIComponent(path)}`);
    return response.ok ? response.text() : "";
  };
  try {
    const folder = (await folderEntries(workspace, null)).path;
    if (!folder) return;
    let config = await read(`${folder}/.git/config`);
    if (!config) {
      // A worktree has a file there, which names its folder in the repository.
      const dir = /^gitdir: (\/.*)\/worktrees\/[^/\s]+\s*$/.exec(await read(`${folder}/.git`))?.[1];
      if (dir) config = await read(`${dir}/config`);
    }
    // It may have been removed meanwhile.
    if (!workspaces.some((w) => w.name === name)) return;
    repositories[name] = repositoryIn(config) ?? undefined;
  } catch {
    return;
  }
  if (repositories[name] !== before && still(workspace)) renderChat(false);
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
  $("no-sessions").textContent = listed.length ? "" : "No Session runs.";
  const now = Math.floor(Date.now() / 1000);
  // The list is built again only when it changed, so that a focus or a click stays.
  const shown = JSON.stringify(listed.map((s) => [s.id, s.kind, s.exit, s.attached, s.watchers,
    s.command, Math.floor((now - s.started) / 60)]));
  if (shown === sessionsShown) return;
  sessionsShown = shown;
  const tool = (label, path, onClick, disabled = false, kind = "") => {
    const button = element("h5-icon-button", { className: `tool ${kind}`.trim(), title: label, ariaLabel: label, disabled },
      icon(path));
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

// The host of a forward on `address`: the loopback for one on every address, else that address
// (API-app-ports-one-tab-each §14).
function linkHost(address) {
  if (!address) return "localhost";
  if (address === "0.0.0.0") return "127.0.0.1";
  if (address === "::") return "[::1]";
  return address.includes(":") ? `[${address}]` : address;
}

// The address of a forward on the host, as the browser there opens it.
function forwardUrl(f) {
  return `${f.protocol === "https" ? "https" : "http"}://${linkHost(f.address)}:${f.host_port}`;
}

// A forward in one line: its host port, the port in the Workspace, its label and protocol, or
// the error that keeps it closed (API-app-ports-one-tab-each §11).
function forwardText(f) {
  // A port of the host the Workspace reaches (SEC-host-ports-allowed-per-start §7).
  if (f.toHost) {
    return f.error
      ? `host port ${f.port}: ${f.error}`
      : `localhost:${f.port} in the Workspace → host 127.0.0.1:${f.port}`;
  }
  const about = [f.label, f.found ? "found" : null].filter(Boolean).join(", ");
  const named = `port ${f.port}${about ? ` (${about})` : ""}`;
  if (f.error) return `${named}: ${f.error}`;
  const at = f.address ? (f.address.includes(":") ? `[${f.address}]` : f.address) : "127.0.0.1";
  return `${f.protocol ?? "http"}://${at}:${f.host_port} → ${named}`;
}

// Opens a Session to write to it, or watches it: a watcher sees the output and types nothing
// (API-sessions-resume-where-stopped §3).
function openSession(info, watch) {
  if (info.kind === "terminal") {
    showTab("terminal");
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
    showTab("run");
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

// What a refusal to end the Workspace `name` says of its Sessions.
function whyItRuns(name, refusal) {
  const running = (refusal.sessions ?? [])
    .map((s) => `  ${s.id}  ${s.kind}  ${s.command.length ? s.command.join(" ") : "(login shell)"}`)
    .join("\n");
  // Without a Session, the answer says why none could be listed.
  return running ? `Sessions run in ${name}:\n${running}` : `${refusal.error}\n\nWhat runs in ${name} ends.`;
}

// Forgets what the page kept of the programs in a Workspace's container, which ended with it.
function forgetRuns(name) {
  delete own[name];
  saveOwn();
  localStorage.removeItem(`brood.runs.${name}`);
  delete runChosen[name];
  for (const kept of [runLogs, runErrors, runAnswers, runEnded]) {
    for (const id of kept.keys()) if (id.startsWith(`${name}\n`)) kept.delete(id);
  }
}

// Forgets the chat of a Workspace, whose conversations went with its container.
function forgetChat(name) {
  held[name]?.leave();
  for (const kept of [held, chats, histories, conversationStates, suggested, unknownOptions]) delete kept[name];
  localStorage.removeItem(chatKey(name));
}

// Asks `brood serve` to end a Workspace, and the user where Sessions run in it. Answers whether it
// did.
async function endWorkspace(workspace, method, path, question) {
  try {
    let response = await fetch(path, { method });
    let answer = await response.json().catch(() => ({}));
    if (response.status === 409) {
      if (!confirm(`${whyItRuns(workspace.name, answer)}\n\n${question}`)) return false;
      response = await fetch(`${path}${path.includes("?") ? "&" : "?"}force=true`, { method });
      answer = await response.json().catch(() => ({}));
    }
    if (!response.ok) throw new Error(answer.error ?? `the request was refused with ${response.status}`);
  } catch (e) {
    // An alert, since the user may look at something else by now.
    alert(`${workspace.name}: ${e.message}`);
    return false;
  }
  forgetRuns(workspace.name);
  const start = startOf(workspace);
  if (start && start.state !== "starting") forgetStart(start);
  return true;
}

// Removes the container of a Workspace, and its folder of Claude Code's data where `claudeData`
// is "remove". Answers whether it went.
async function removeContainer(workspace, claudeData = "keep") {
  const path = `/api/v1/workspaces/${encodeURIComponent(workspace.name)}?claudeData=${claudeData}`;
  if (!await endWorkspace(workspace, "DELETE", path, "Remove it all the same?")) return false;
  if (still(workspace)) {
    closeTabs();
    selected = null;
  }
  return true;
}

$("stop-workspace").addEventListener("click", async () => {
  const workspace = selected;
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
  const workspace = workspaces.find((w) => w.name === selected?.name);
  if (workspace) begin({ source: workspace.source, into: null, logins: asChoice(workspace.logins), git: asGit(workspace.git) }, workspace.source, workspace.name);
}
$("start-workspace").addEventListener("click", startWorkspace);
$("locked-start").addEventListener("click", startWorkspace);

// Asks whether to remove a Workspace, and whether to keep its folder of Claude Code's data, kept
// at first (OPS-claude-data-kept-per-workspace §10).
$("remove-workspace").addEventListener("click", () => {
  const workspace = selected;
  if (!workspace) return;
  const listed = workspaces.find((w) => w.name === workspace.name) ?? workspace;
  $("remove").headline = `Remove ${workspace.name}?`;
  $("remove-source").textContent = workspace.source;
  $("remove-data").hidden = !listed.claudeData;
  $("remove-folder").textContent = listed.claudeData ?? "";
  $("remove-keep").checked = true;
  $("remove-go").onclick = () => {
    $("remove").close();
    removeWorkspace(workspace, $("remove-keep").checked || !listed.claudeData ? "keep" : "remove");
  };
  $("remove").show();
});

async function removeWorkspace(workspace, claudeData) {
  const shown = () => still(workspace) && !$("workspace").hidden;
  const looked = shown();
  if (!await removeContainer(workspace, claudeData)) return;
  // Its chat goes with it: a new Workspace of the same name starts without it.
  forgetChat(workspace.name);
  delete drafts[workspace.name];
  delete repositories[workspace.name];
  if (!looked || selected) return;
  showMiddle("placeholder");
  $("placeholder").textContent = `${workspace.name} is removed; \`brood up ${workspace.source}\` brings it back.`;
  render();
}

// Replaces the container of a Workspace with one of its definition as it is now
// (API-workspace-rebuilt-from-its-definition). The question names what goes with the old one.
$("rebuild-workspace").addEventListener("click", () => {
  const workspace = workspaces.find((w) => w.name === selected?.name);
  if (!workspace) return;
  $("rebuild").headline = `Rebuild ${workspace.name}?`;
  $("rebuild-source").textContent = workspace.source;
  $("rebuild-conversations").textContent = workspace.claudeData
    ? "Its conversations with Claude Code stay in its own folder of Claude Code's data, or without Claude Code's login in its volume, and the new container gets the one its logins ask for."
    : "Its conversations with Claude Code from before stay in the host's Claude Code folder, where Claude Code on the host finds them; the new container starts with an empty folder of its own.";
  $("rebuild-anew").checked = false;
  $("rebuild-go").onclick = () => {
    $("rebuild").close();
    begin({ rebuild: workspace.name, had: workspace, noCache: $("rebuild-anew").checked }, workspace.source);
  };
  $("rebuild").show();
});

// Rebuilds the Workspace selected with the host's display, which a container gets only when it is
// created (SEC-host-display-only-where-asked §5). It asks first, and keeps the logins the container
// had.
async function giveDisplay() {
  const workspace = workspaces.find((w) => w.name === selected?.name);
  if (!workspace) return;
  const host = await answer("/api/v1/host/display");
  if (!host?.available) {
    alert(`This host gives no display: ${host?.reason ?? "brood serve did not answer"}. Start brood serve in your desktop session.`);
    return;
  }
  if (!confirm(`Create the container of ${workspace.name} anew, with this host's display?\n\n`
    + `What runs in it ends, and what was installed in it by hand goes; ${workspace.source} and the volumes stay. `
    + "Where Brood refuses its devcontainer.json or the build fails, the container stays as it is.\n\n"
    + "Where the host has X11, any process in the Workspace can then read the screen and the keys typed.")) return;
  begin({ rebuild: workspace.name, had: workspace, display: true }, workspace.source);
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
  $("crumbs").replaceChildren(...crumbsOf(folder));
  const join = (name) => (folder === "/" ? `/${name}` : `${folder}/${name}`);
  $("entries").replaceChildren(
    ...answer.entries.map((entry) => {
      const label = entry.kind === "directory" ? `${entry.name}/` : entry.name;
      const item = element("h5-entry", { value: join(entry.name) }, label,
        ...(entry.kind === "file" ? [element("span", { slot: "figures", textContent: size(entry.size) })] : []));
      item.addEventListener("action", async () => {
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
      return item;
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
  $("content").textContent = bytes.length > MOST_TEXT ? "This file is larger than 1 MiB, which the page does not show."
    : new TextDecoder("utf-8", { fatal: false }).decode(bytes);
}

// The preview beside the chat: the file an answer names, opened by a click on its name.

// The file shown: its `path`, the `name` it is shown by, its `bytes` and their `text`, the `line`
// or `anchor` asked for, and whether its `source` is shown. While it is read, or where it could not
// be, a `note` stands in place of its content.
let preview = null;
let previewAsked = 0;
// The longest text the page draws, in bytes: more would hold it for long.
const MOST_TEXT = 1024 * 1024;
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
    shown = isImage(file.path) || bytes.includes(0)
      ? { ...file, bytes, isImage: isImage(file.path), note: "This file is binary; download it to open it." }
      : bytes.length > MOST_TEXT ? { ...file, bytes, note: "This file is larger than 1 MiB; download it to open it." }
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
  $("preview-views").value = preview.source ? "source" : "rendered";
  $("preview-download").hidden = !bytes;
  $("preview-copy").hidden = text == null;
  body.scrollTo(0, 0);
  if (text == null) {
    const said = element("p", { className: "muted", textContent: note });
    if (preview.isImage) {
      const image = element("img", { src: URL.createObjectURL(new Blob([bytes])), alt: name });
      image.addEventListener("load", () => URL.revokeObjectURL(image.src));
      image.addEventListener("error", () => {
        URL.revokeObjectURL(image.src);
        image.replaceWith(said);
      });
      body.replaceChildren(image);
    } else {
      body.replaceChildren(said);
    }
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
// The one chosen in it, and how far the file was scrolled then: near the end a heading does not
// reach the top.
let chosenHeading = null;
// The outlines drawn: each drawing names its entries anew, since facet keeps the stop of the Tab
// key by the entry's value, and a stop of another file's outline is no place in this one.
let outlines = 0;

// Draws the outline: a stroke for each heading on a rail of the page's own, and over it, under
// the pointer or the focus, facet's list of their texts, which goes to a heading on a click. Tab
// reaches the list at the heading read now alone, and the arrows the others (facet's #56). One
// heading needs none, and more than a thousand find no room.
function showOutline(headings) {
  const named = headings.filter((heading) => heading.textContent);
  outlined = named.length > 1 && named.length <= 1000 ? named : [];
  chosenHeading = null;
  const outline = $("preview-outline");
  outline.hidden = !outlined.length;
  outline.classList.remove("closed");
  outline.querySelector(".rail").replaceChildren(...outlined.map(() => element("span")));
  outlines += 1;
  outline.querySelector("h5-entry-list").replaceChildren(...outlined.map((heading, i) =>
    element("h5-entry", { value: `${outlines}:${i}`, level: Number(heading.tagName.slice(1)), textContent: heading.textContent })));
  markOutline();
}
$("preview-outline").addEventListener("action", (event) => {
  const i = [...event.target.parentElement.children].indexOf(event.target);
  outlined[i].scrollIntoView();
  chosenHeading = { i, top: $("preview-body").scrollTop };
  markOutline();
  // The list closes: for the pointer until it comes back, for the keyboard without the focus.
  $("preview-outline").classList.toggle("closed", $("preview-outline").matches(":hover"));
  $("preview-body").focus();
});

// Marks the heading read now, and on the rail those before it: the one chosen until the file is
// scrolled on, else the last one at or above the top, and at the end of the file the last.
function markOutline() {
  if (!outlined.length) return;
  const body = $("preview-body");
  const top = body.getBoundingClientRect().top + 24;
  const atEnd = body.scrollTop > 0 && body.scrollTop + body.clientHeight >= body.scrollHeight - 2;
  if (chosenHeading?.top !== body.scrollTop) chosenHeading = null;
  const now = chosenHeading ? chosenHeading.i : atEnd ? outlined.length - 1
    : Math.max(0, outlined.findLastIndex((heading) => heading.getBoundingClientRect().top <= top));
  [...$("preview-outline").querySelector(".rail").children].forEach((stroke, i) => {
    stroke.classList.toggle("read", i < now);
    stroke.classList.toggle("now", i === now);
  });
  [...$("preview-outline").querySelector("h5-entry-list").children].forEach((entry, i) => {
    entry.current = i === now ? "location" : false;
  });
}
// A list closed by a click opens again once the pointer has left the rail and the list: out of the
// outline, or onto its column beside them.
$("preview-outline").addEventListener("mouseleave", () => $("preview-outline").classList.remove("closed"));
$("preview-outline").addEventListener("mouseover", (event) => {
  if (event.target === $("preview-outline")) $("preview-outline").classList.remove("closed");
});
// A long list opens at the heading read now.
$("preview-outline").querySelector(".rail").addEventListener("mouseenter", () => {
  $("preview-outline").querySelector("h5-entry[current]").scrollIntoView({ block: "nearest" });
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
$("preview-views").addEventListener("change", () => {
  preview.source = $("preview-views").value === "source";
  renderPreview();
});
$("preview-close").addEventListener("click", () => {
  closePreview();
  // A new answer draws the chat anew, and its links with it.
  (previewOpener?.isConnected ? previewOpener : $("prompt-text")).focus();
});
// The preview's copy shows its outcome as the icon in its slot, a check or a cross, and as its
// name. Its own icon is read once, so a second click in that time does not take the check for it.
const copyIcon = $("preview-copy").querySelector("svg");
$("preview-copy").addEventListener("click", async () => {
  const button = $("preview-copy");
  const say = (text, mark) => {
    button.title = text;
    button.ariaLabel = text;
    button.replaceChildren(mark ? icon(mark) : copyIcon);
  };
  try {
    await navigator.clipboard.writeText(preview.text);
    say("Copied", '<path d="M3 8.5l3.5 3.5L13 4.5"/>');
  } catch {
    say("Copy failed", '<path d="M4 4l8 8M12 4l-8 8"/>');
  }
  setTimeout(() => say("Copy"), 1500);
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
  const button = box.querySelector("h5-button");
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
  for (const entry of list.querySelectorAll("h5-entry[data-name]")) {
    const line = entry.querySelector(".usage");
    const u = usage[entry.dataset.name];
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

// The CPUs the engine offers its containers (API-engine-capacity-shown). They stand still, so the
// page asks until one answer succeeds. They are logical CPUs, and not cores.
async function askCpus() {
  const engine = await answer("/api/v1/engine");
  if (!engine) return setTimeout(askCpus, 5000);
  $("engine-cpus").hidden = engine.cpus == null;
  $("engine-cpus").textContent = engine.cpus === 1 ? "1 CPU" : `${engine.cpus} CPUs`;
}

// The used and the free space of the disks that hold the engine's data, read again 5 seconds after
// each answer while the page is seen (API-engine-capacity-shown). Where there are no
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
// Session (API-vscode-runs-with-guessed-uri §7), which Stop signals and which outlives the page.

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
    const b = element("h5-icon-button", { className: kind, title: `${label} ${entry.name}`, ariaLabel: `${label} ${entry.name}`,
      disabled: state === "stopping" }, icon(runIcons[kind]));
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
  const focused = document.activeElement?.closest?.(".run")?.value;
  const row = (entry, { state, text }) => {
    const item = element("h5-entry", { className: "run", value: entry.key, current: entry.key === chosen, title: entry.about },
      entry.name,
      element("span", { slot: "supporting", className: state, textContent: text || entry.about }),
      element("span", { slot: "actions", className: "run-tools" }, ...runTools(workspace, entry, state)));
    item.addEventListener("action", () => chooseRun(workspace, entry));
    return item;
  };
  const rows = runnables.map((entry, i) => [entry, row(entry, states[i])]);
  $("run-launches").replaceChildren(...rows.filter(([e]) => !e.request.task).map(([, li]) => li));
  $("run-tasks").replaceChildren(...rows.filter(([e]) => e.request.task).map(([, li]) => li));
  const again = focused && rows.find(([e]) => e.key === focused)?.[1];
  if (again) again.updateComplete.then(() => again.focus());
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
// come first, by the name shown; those of a Compose project follow under its name, folded where the
// user folded it.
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

// A Compose project's group in facet's entry list, folded where the user folded it under `key`;
// `count` stands beside its name. A folded group marks by itself that it holds the entry shown.
function projectGroup(project, key, count, entries) {
  const group = element("h5-entry-group", { label: project, foldable: true, open: !foldedProjects.has(key) },
    element("span", { slot: "count", textContent: count }), ...entries);
  group.dataset.project = project;
  group.addEventListener("toggle", () => {
    if (group.open) foldedProjects.delete(key); else foldedProjects.add(key);
    localStorage.setItem("brood.folded", JSON.stringify([...foldedProjects]));
  });
  return group;
}

function containerEntry(c) {
  const name = shownName(c);
  const tag = stateTag(c.state, c.state);
  tag.slot = "tag";
  const entry = element("h5-entry", { value: c.id }, name, tag,
    ...(name === c.name ? [] : [element("span", { slot: "supporting", textContent: c.name })]),
    element("div", { slot: "figures", className: "usage" }));
  entry.addEventListener("action", () => showContainer(c.id));
  return entry;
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
      ...alone.map(containerEntry),
      ...projects.map((project) => {
        const members = containers.filter((c) => composeProject(c) === project);
        return projectGroup(project, project, runningOf(members), members.map(containerEntry));
      }),
    );
  }
  for (const entry of $("containers").querySelectorAll("h5-entry")) {
    const c = containers.find((x) => x.id === entry.value);
    entry.current = c?.id === shownContainer;
    showMiniUsage(entry.querySelector(".usage"), c?.usage);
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
    showState($("container-state"), "gone", "gone");
    showContainerActions(null);
    $("container-storage").hidden = true;
    $("container-log-status").textContent = "The container is no longer there.";
    containerLogs?.close();
    return;
  }
  $("container-title").textContent = shownName(c);
  showState($("container-state"), c.state, c.state);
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

function objectEntry(kind, o) {
  const entry = element("h5-entry", { value: o.name }, o.name,
    ...(o.brood ? [element("h5-tag", { slot: "tag", textContent: "Brood" })] : []),
    element("span", { slot: "figures", className: "usage", textContent: objectNote(kind, o) }));
  entry.addEventListener("action", () => {
    shownObject = { kind, name: o.name };
    showMiddle("object");
    render();
    renderContainers();
    renderObjects("volumes");
    renderObjects("networks");
  });
  return entry;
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
      ...alone.map((o) => objectEntry(kind, o)),
      ...projects.map((project) => {
        const members = items.filter((o) => composeProject(o) === project);
        // The fold of a project's volumes is kept apart from that of its containers.
        return projectGroup(project, `${kind}:${project}`, String(members.length),
          members.map((o) => objectEntry(kind, o)));
      }),
    );
  }
  const shown = shownObject?.kind === kind ? shownObject.name : null;
  for (const entry of list.querySelectorAll("h5-entry")) {
    entry.current = entry.value === shown;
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
    showUsers([]);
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
  showUsers(o.containers);
}

// The containers that use the volume or network shown: the others as facet's entries, which open
// their container, and Brood's own by name beneath them, since they open nothing.
function showUsers(users) {
  $("object-users").replaceChildren(...users.filter((c) => !c.brood).map((c) => {
    const known = containers.find((x) => x.id === c.id);
    const name = known ? shownName(known) : c.name;
    const entry = element("h5-entry", { value: c.id }, name,
      ...(name === c.name ? [] : [element("span", { slot: "supporting", textContent: c.name })]));
    entry.addEventListener("action", () => showContainer(c.id));
    return entry;
  }));
  const own = users.filter((c) => c.brood);
  $("object-brood-users").replaceChildren(...own.flatMap((c) =>
    [element("span", { textContent: c.name }), element("h5-tag", { textContent: "Brood" })]));
  $("object-brood-users").hidden = !own.length;
  $("no-object-users").hidden = users.length > 0;
}

watch();
watchContainers();
watchObjects("volumes");
watchObjects("networks");
pollUsage();
askCpus();
pollDisks();
