// The settings dialog. What concerns this browser alone stays in its storage, and no request
// carries it: each of its controls names its setting in `data-setting`. The host's settings, which
// the CLI reads too, go through the API: their controls name them in `data-host-setting`
// (API-settings-file-with-program-keys).

const KEY = "brood.settings";
const DEFAULTS = { theme: "system", terminalSize: 14, terminalBlink: true, promptSuggestions: true };

// Whether a value read from the storage is one a setting takes; another gives the default.
const ALLOWED = {
  theme: (v) => ["system", "light", "dark"].includes(v),
  terminalSize: (v) => Number.isInteger(v) && v >= 8 && v <= 32,
  terminalBlink: (v) => typeof v === "boolean",
  promptSuggestions: (v) => typeof v === "boolean",
};

const dialog = document.getElementById("settings");
const controls = [...dialog.querySelectorAll("[data-setting]")];
const hostControls = [...dialog.querySelectorAll("[data-host-setting]")];
const sections = [...dialog.querySelectorAll("[data-settings-section]")];
const listeners = [];

// The programs whose logins a Workspace can get, as a choice of logins names them.
const PROGRAMS = { claude: "Claude Code", gh: "GitHub" };

// Whether `logins` is a choice: a container's label may hold text that is no choice
// (SEC-logins-given-from-host §2, §5).
export const isChoice = (logins) =>
  /^(host|none|host:(claude|gh)(,host:(claude|gh))?)$/.test(logins ?? "");

// The source of each program's login, `host` or `none`, in a choice such as `host` or `host:gh`
// (SEC-logins-given-from-host §2).
export function loginSources(logins) {
  const host = (source) => (source === "host" ? "host" : "none");
  if (!logins.includes(":")) return { claude: host(logins), gh: host(logins) };
  const named = Object.fromEntries(logins.split(",").map((part) => part.split(":").reverse()));
  return { claude: host(named.claude), gh: host(named.gh) };
}

// The choice that names these sources, in its shortest form.
function loginsOf({ claude, gh }) {
  if (claude === gh) return claude;
  return Object.entries({ claude, gh }).filter(([, source]) => source !== "none")
    .map(([program, source]) => `${source}:${program}`).join(",");
}

function read() {
  let kept = {};
  try {
    kept = JSON.parse(localStorage.getItem(KEY)) ?? {};
  } catch { /* Not ours: the defaults hold. */ }
  return Object.fromEntries(Object.entries(DEFAULTS).map(
    ([name, value]) => [name, ALLOWED[name](kept[name]) ? kept[name] : value]));
}

export const settings = read();

// Calls `listener` with the settings after each change.
export function onChange(listener) {
  listeners.push(listener);
}

function apply() {
  // Without the attribute the page follows the system's colours.
  if (settings.theme === "system") delete document.documentElement.dataset.theme;
  else document.documentElement.dataset.theme = settings.theme;
  for (const control of controls) {
    const value = settings[control.dataset.setting];
    if (control.type === "checkbox") control.checked = value;
    else if (control.type === "radio") control.checked = control.value === value;
    else control.value = value;
  }
  showTrusted();
  showLogins();
  showTelemetry();
  for (const control of hostControls) applyHost(control, hostSettings[control.dataset.hostSetting]);
  for (const listener of listeners) listener(settings);
}

function change(values) {
  Object.assign(settings, values);
  localStorage.setItem(KEY, JSON.stringify(settings));
  apply();
}

for (const control of controls) {
  control.addEventListener("change", () => {
    const name = control.dataset.setting;
    const value = control.type === "checkbox" ? control.checked
      : control.type === "number" ? control.valueAsNumber : control.value;
    // A value the setting does not take leaves it as it was, and the control shows that.
    if (ALLOWED[name](value)) change({ [name]: value });
    else apply();
  });
}

// The host's settings, by their keys, as the API answered last.
export const hostSettings = {};
let telemetryIsOn = false;

// Says that the `claude.*` keys reach no container while telemetry is off
// (OPS-one-collector-shown-per-signal §10).
function showTelemetry() {
  const note = telemetryIsOn ? ""
    : "Telemetry is off: without a collector in the section Telemetry, nothing here has an effect.";
  for (const line of dialog.querySelectorAll("[data-telemetry-note]")) {
    line.textContent = note;
    line.hidden = !note;
  }
}

// Shows a setting of the host. One the API did not answer, or a variable sets, takes no change.
function applyHost(control, setting) {
  const byVariable = setting && !["built-in", "file"].includes(setting.from);
  control.disabled = !setting || byVariable;
  if (control.type === "checkbox") control.checked = setting?.value ?? false;
  else control.value = setting?.value ?? "";
  const row = control.closest("label, .setting");
  for (const button of row.querySelectorAll("button")) button.disabled = control.disabled;
  row.querySelector("small").textContent = byVariable
    ? `The variable ${setting.from} of brood serve sets this.`
    : "";
}

// Whether what `brood serve` sends reaches the collector, on the line of each signal's switch
// (OPS-one-collector-shown-per-signal §10, §15).
function exportSaid({ state, url, arrived, failed }) {
  const at = (seconds) => new Date(seconds * 1000).toLocaleTimeString();
  if (state === "off") return "Off";
  if (state === "waiting") return `Nothing sent yet to ${url}`;
  if (state === "arrives") return `Arrives at ${url}, last at ${at(arrived)}`;
  return `Fails at ${url}, last at ${at(failed.at)}: ${failed.reason}`;
}

async function showExport() {
  let signals, from;
  try {
    ({ signals, from } = await request("telemetry"));
  } catch { return; /* The next look shows it. */ }
  document.getElementById("export-fixed").hidden = from !== "--otlp";
  document.getElementById("export-follows").hidden = from === "--otlp";
  for (const line of document.querySelectorAll("#export-status [data-signal]")) {
    const signal = signals[line.dataset.signal];
    line.dataset.state = signal.state;
    line.querySelector("[data-said]").textContent = exportSaid(signal);
  }
}

// Looked at again while the section is in view.
const EXPORT_LOOK = 3000;
setInterval(() => {
  if (dialog.open && !document.getElementById("settings-telemetry").hidden) showExport();
}, EXPORT_LOOK);

async function request(path, method = "GET", body = undefined) {
  const response = await fetch(`/api/v1/${path}`, {
    method,
    ...(body && { headers: { "Content-Type": "application/json" }, body: JSON.stringify(body) }),
  });
  const answer = await response.json();
  if (!response.ok) throw new Error(answer.error ?? `refused with ${response.status}`);
  return answer;
}

// Makes the change `first` asks for, then reads the host's settings; one after another, so that
// the last answer is the last state. A change refused shows why, and leaves everything as it was.
// It ends with whether nothing was refused.
let asked = Promise.resolve();
function askHost(first = async () => {}) {
  asked = asked.then(async () => {
    let error = "";
    try {
      await first();
    } catch (e) {
      error = e.message;
    }
    try {
      const answer = await request("settings");
      for (const setting of answer.settings) hostSettings[setting.key] = setting;
      telemetryIsOn = answer.telemetryIsOn;
    } catch (e) {
      error ||= e.message;
    }
    document.getElementById("settings-error").textContent = error;
    apply();
    return !error;
  });
  return asked;
}

const changeHost = (changes) => askHost(() => request("settings", "PATCH", changes));

// The login of each program by default: a switch for each. Both are halves of one setting, so a
// change reads it anew and leaves the other program's half as it is (SEC-logins-given-from-host
// §12).
const loginSwitch = (program) => dialog.querySelector(`[data-login-switch="${program}"]`);

function showLogins() {
  const setting = hostSettings["logins.default"];
  const sources = loginSources(setting?.value ?? "host");
  for (const program of Object.keys(PROGRAMS)) {
    const isOn = loginSwitch(program);
    isOn.checked = sources[program] === "host";
    isOn.disabled = !setting;
  }
}

const changeLogins = (changed) => askHost(async () => {
  const { settings: now } = await request("settings");
  const sources = loginSources(now.find((s) => s.key === "logins.default").value);
  const logins = loginsOf({ ...sources, ...changed });
  // The built-in value is not written down.
  await request("settings", "PATCH", { "logins.default": logins === "host" ? null : logins });
});

for (const program of Object.keys(PROGRAMS)) {
  const isOn = loginSwitch(program);
  isOn.addEventListener("change", () => changeLogins({ [program]: isOn.checked ? "host" : "none" }));
}

// The trusted sources, each with the logins a Git URL's new Workspace gets from it
// (SEC-logins-given-from-host §14).
function loginsNamed(logins) {
  if (logins === "none") return "no login";
  const { claude, gh } = loginSources(logins);
  if (claude === gh) return claude === "host" ? "the host's own logins" : "no login";
  return Object.entries({ claude, gh }).filter(([, source]) => source === "host")
    .map(([program]) => `the host's own login of ${PROGRAMS[program]}`).join(" and ");
}

// A source in the one form in which two spellings of it compare, as the API compares them.
function sameForm(source) {
  const [, host, path] = /^([^/]*)(.*)$/.exec(source);
  return host.toLowerCase() + path.replace(/\/$/, "").replace(/\.git$/, "");
}

// Changes the list of trusted sources. The API takes it as a whole, so it is read anew first: one
// taken off elsewhere must not come back.
const changeTrusted = (change) => askHost(async () => {
  const { settings: now } = await request("settings");
  const list = change(now.find((s) => s.key === "logins.trusted").value);
  if (list) await request("settings", "PATCH", { "logins.trusted": list });
});

const without = (list, source) => Object.fromEntries(
  Object.entries(list).filter(([other]) => sameForm(other) !== sameForm(source)));

function showTrusted() {
  const list = hostSettings["logins.trusted"]?.value ?? {};
  document.getElementById("trusted-sources").replaceChildren(...Object.entries(list).map(([source, logins]) => {
    const row = document.createElement("li");
    const text = document.createElement("span");
    const gets = document.createElement("small");
    const remove = document.createElement("button");
    gets.className = "muted";
    gets.textContent = `gets ${loginsNamed(logins)}`;
    text.append(`${source} `, gets);
    remove.type = "button";
    remove.textContent = "Remove";
    remove.addEventListener("click", () => changeTrusted((now) => {
      const left = without(now, source);
      // Its owner's entry holds for it then, which may give it more
      // (SEC-logins-given-from-host §16).
      const owner = sameForm(source).replace(/\/[^/]*$/, "/*");
      const wider = Object.entries(left).find(([other]) => sameForm(other) === owner);
      if (wider && !confirm(`Remove ${source}? ${wider[0]} then gives it ${loginsNamed(wider[1])}.`)) return null;
      return left;
    }));
    row.append(text, remove);
    return row;
  }));
}

document.getElementById("add-trusted").addEventListener("submit", async (event) => {
  event.preventDefault();
  const field = document.getElementById("trusted-source");
  const source = field.value.trim();
  const from = (program) => document.getElementById(`trusted-${program}`).value;
  const logins = loginsOf({ claude: from("claude"), gh: from("gh") });
  // Trust is given only where the user confirms it (SEC-logins-given-from-host §16).
  if (logins !== "none" && !confirm(`Give each new Workspace from ${source} ${loginsNamed(logins)}, without asking again?\n\n`
    + (source.endsWith("/*") ? "This covers every repository there, and each one made later. " : "")
    + "Whoever can write to such a repository can then use these logins.")) return;
  if (await changeTrusted((now) => ({ ...without(now, source), [source]: logins }))) field.value = "";
});

for (const control of hostControls) {
  control.addEventListener("change", () => {
    // `null` takes a setting back, and so does an emptied text.
    const text = control.value.trim();
    const value = control.type === "checkbox" ? control.checked
      : control.type === "number" && text ? control.valueAsNumber : text || null;
    changeHost({ [control.dataset.hostSetting]: value });
  });
}

// The controls of the section shown, of those given.
let section = null;
const shownOf = (all) => all.filter((control) => section.contains(control));

function showSection(name) {
  for (const button of sections) {
    const shown = button.dataset.settingsSection === name;
    const pane = document.getElementById(`settings-${button.dataset.settingsSection}`);
    button.setAttribute("aria-current", shown);
    pane.hidden = !shown;
    if (shown) section = pane;
  }
  if (name === "telemetry") showExport();
  document.getElementById("settings-kept").textContent = shownOf(hostControls).length
    ? "Kept on the host, for the brood command too."
    : "Kept in this browser; each change holds at once.";
}

function resetSection() {
  const own = shownOf(controls).map((control) => control.dataset.setting);
  if (own.length) change(Object.fromEntries(own.map((name) => [name, DEFAULTS[name]])));
  const host = shownOf(hostControls).map((control) => control.dataset.hostSetting);
  if (host.length) changeHost(Object.fromEntries(host.map((key) => [key, null])));
  const logins = shownOf([...dialog.querySelectorAll("[data-login-switch]")]);
  if (logins.length) changeLogins(Object.fromEntries(logins.map((s) => [s.dataset.loginSwitch, "host"])));
}

for (const button of sections) {
  button.addEventListener("click", () => showSection(button.dataset.settingsSection));
}

// Opens the dialog, at the section `name` where one is given.
export function openSettings(name) {
  if (name) showSection(name);
  askHost();
  dialog.showModal();
}
document.getElementById("open-settings").addEventListener("click", () => openSettings());
document.getElementById("close-settings").addEventListener("click", () => dialog.close());
document.getElementById("reset-settings").addEventListener("click", resetSection);
// A click beside the dialog closes it: only the backdrop has the dialog itself as its target.
dialog.addEventListener("click", (event) => {
  if (event.target === dialog) dialog.close();
});

// Another tab of this browser changed the settings.
addEventListener("storage", (event) => {
  if (event.key !== KEY) return;
  Object.assign(settings, read());
  apply();
});

apply();
showSection("appearance");
askHost();
