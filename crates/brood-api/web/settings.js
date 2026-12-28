// The settings dialog. What concerns this browser alone stays in its storage, and no request
// carries it: each of its controls names its setting in `data-setting`. The host's settings, which
// the CLI reads too, go through the API: their controls name them in `data-host-setting`
// (API-settings-file-with-program-keys).
//
// The controls are facet's, in its design Compact: each registers its tag as it is imported.

import "/vendor/facet/button.js";
import "/vendor/facet/entry-list.js";
import "/vendor/facet/field-number.js";
import "/vendor/facet/field-text.js";
import "/vendor/facet/icon-button.js";
import "/vendor/facet/segmented-button.js";
import "/vendor/facet/select.js";
import "/vendor/facet/switch.js";

// index.html's head reads this key too, to set the scheme and the colours before the first paint.
const KEY = "brood.settings";
const DEFAULTS = {
  theme: "system", colors: "baseline", terminalSize: 14, terminalBlink: true, promptSuggestions: true,
};

// The colours: facet's baseline, or one of the presets of its `themes.css` (facet's ADR 032), as
// the settings offer them.
const COLORS = [...document.querySelectorAll('[data-setting="colors"] option')].map((o) => o.value);

// Whether a value read from the storage is one a setting takes; another gives the default.
const ALLOWED = {
  theme: (v) => ["system", "light", "dark"].includes(v),
  colors: (v) => COLORS.includes(v),
  terminalSize: (v) => Number.isInteger(v) && v >= 8 && v <= 32,
  terminalBlink: (v) => typeof v === "boolean",
  promptSuggestions: (v) => typeof v === "boolean",
};

const dialog = document.getElementById("settings");
const controls = [...dialog.querySelectorAll("[data-setting]")];
const hostControls = [...dialog.querySelectorAll("[data-host-setting]")];
const sections = [...dialog.querySelectorAll("[data-settings-section]")];
const listeners = [];

// What a control holds: on or off for a switch, a number for a number field, else its text.
const isSwitch = (control) => control.localName === "h5-switch";
const isField = (control) => ["h5-field-text", "h5-field-number"].includes(control.localName);

function show(control, value) {
  if (isSwitch(control)) control.checked = value ?? false;
  else control.value = value === null || value === undefined ? "" : String(value);
}

// The programs whose logins a Workspace can get, as a choice of logins names them.
const PROGRAMS = { claude: "Claude Code", gh: "GitHub" };

// Whether `logins` is a choice: a container's label may hold text that is no choice
// (SEC-logins-host-or-none-chosen §2, §5).
export const isChoice = (logins) =>
  /^(host|none|host:(claude|gh)(,host:(claude|gh))?)$/.test(logins ?? "");

// The source of each program's login, `host` or `none`, in a choice such as `host` or `host:gh`
// (SEC-logins-host-or-none-chosen §2).
export function loginSources(logins) {
  const host = (source) => (source === "host" ? "host" : "none");
  if (!logins.includes(":")) return { claude: host(logins), gh: host(logins) };
  const named = Object.fromEntries(logins.split(",").map((part) => part.split(":").reverse()));
  return { claude: host(named.claude), gh: host(named.gh) };
}

// The choice that names these sources, in its shortest form.
export function loginsOf({ claude, gh }) {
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
  // Without facet's attribute, its baseline holds.
  if (settings.colors === "baseline") delete document.documentElement.dataset.h5Theme;
  else document.documentElement.dataset.h5Theme = settings.colors;
  for (const control of controls) show(control, settings[control.dataset.setting]);
  showTrusted();
  showLogins();
  showGit();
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
    const value = isSwitch(control) ? control.checked
      : control.localName === "h5-field-number" ? Number(control.value) : control.value;
    // A value the setting does not take leaves it as it was, and the control shows that.
    if (ALLOWED[name](value)) change({ [name]: value });
    else apply();
  });
}

// The host's settings, by their keys, as the API answered last.
export const hostSettings = {};
let telemetryIsOn = false;

// Says that the `claude.telemetry*` keys reach no container while telemetry is off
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
// One the user changed since the answer was asked for keeps what the user chose, and so does a
// field the user is typing in.
function applyHost(control, setting) {
  const byVariable = setting && !["built-in", "file"].includes(setting.from);
  control.disabled = !setting || byVariable;
  if (!isChanging(control.dataset.hostSetting) && !typing.has(control)) show(control, setting?.value);
  const row = control.closest("label, .setting");
  for (const button of row.querySelectorAll("h5-button")) button.disabled = control.disabled;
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

// For each key of the host, the changes not yet read back: a reading asked for before the last of
// them shows the key as it was, so it leaves the control as the user set it.
const changing = {};
const isChanging = (key) => (changing[key] ?? 0) > 0;
// The text and number fields the user typed in since their last `change` event: what they hold
// is no change yet, so a reading leaves it. Their `change` ends it, and the reading after it shows
// what the API holds, a refused value's as well.
const typing = new Set();

// Makes the change `first` asks for, then reads the host's settings; one after another, so that
// the last answer is the last state. A change refused shows why, and leaves everything as it was.
// `keys` names those the change sets, as the user set them. It ends with whether nothing was
// refused.
let asked = Promise.resolve();
function askHost(first = async () => {}, keys = []) {
  for (const key of keys) changing[key] = (changing[key] ?? 0) + 1;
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
    for (const key of keys) changing[key] -= 1;
    document.getElementById("settings-error").textContent = error;
    apply();
    return !error;
  });
  return asked;
}

const changeHost = (changes) =>
  askHost(() => request("settings", "PATCH", changes), Object.keys(changes));

// The login of Claude Code by default: a switch of `logins.claude`, which leaves `logins.gh`, a
// choice of the section of GitHub, as it is (SEC-logins-host-or-none-chosen §12). On is the
// built-in value, which is not written down.
const claudeLogin = dialog.querySelector('[data-login-switch="claude"]');

function showLogins() {
  const setting = hostSettings["logins.claude"];
  if (!isChanging("logins.claude")) claudeLogin.checked = setting?.value !== "off";
  claudeLogin.disabled = !setting;
}

claudeLogin.addEventListener("change", () => changeHost({ "logins.claude": claudeLogin.checked ? null : "off" }));

// The trusted sources, each with the logins a Git URL's new Workspace gets from it
// (SEC-logins-host-or-none-chosen §14).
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
    const remove = document.createElement("h5-button");
    gets.className = "muted";
    gets.textContent = `gets ${loginsNamed(logins)}`;
    text.append(`${source} `, gets);
    remove.textContent = "Remove";
    remove.addEventListener("click", () => changeTrusted((now) => {
      const left = without(now, source);
      // Its owner's entry holds for it then, which may give it more
      // (SEC-logins-host-or-none-chosen §16).
      const owner = sameForm(source).replace(/\/[^/]*$/, "/*");
      const wider = Object.entries(left).find(([other]) => sameForm(other) === owner);
      if (wider && !confirm(`Remove ${source}? ${wider[0]} then gives it ${loginsNamed(wider[1])}.`)) return null;
      return left;
    }));
    row.append(text, remove);
    return row;
  }));
}

// A new entry gives gh's login where its host is github.com, and withholds it elsewhere, until the
// user chooses gh's login of the entry by hand (SEC-logins-host-or-none-chosen §12).
let trustedGhChosen = false;
document.getElementById("trusted-gh").addEventListener("change", () => { trustedGhChosen = true; });
document.getElementById("trusted-source").addEventListener("input", (event) => {
  if (trustedGhChosen) return;
  const host = event.target.value.trim().split("/")[0].toLowerCase();
  document.getElementById("trusted-gh").value = host === "github.com" ? "host" : "none";
});

document.getElementById("add-trusted").addEventListener("submit", async (event) => {
  event.preventDefault();
  const field = document.getElementById("trusted-source");
  const source = field.value.trim();
  const from = (program) => document.getElementById(`trusted-${program}`).value;
  const logins = loginsOf({ claude: from("claude"), gh: from("gh") });
  // Trust is given only where the user confirms it (SEC-logins-host-or-none-chosen §16).
  if (logins !== "none" && !confirm(`Give each new Workspace from ${source} ${loginsNamed(logins)}, without asking again?\n\n`
    + (source.endsWith("/*") ? "This covers every repository there, and each one made later. " : "")
    + "Whoever can write to such a repository can then use these logins.")) return;
  if (await changeTrusted((now) => ({ ...without(now, source), [source]: logins }))) {
    // A reset, not an emptied value: facet's field keeps that the user left it, and would show an
    // empty required field as a problem.
    event.target.reset();
    trustedGhChosen = false;
  }
});

// The choices of git: the host's configuration, none, and each git profile
// (SEC-git-config-in-a-volume §2, §18).
export function gitChoices() {
  const profiles = hostSettings["git.profiles"]?.value ?? {};
  return [["host", "This host's"], ["none", "None"],
    ...Object.keys(profiles).map((name) => [name, `Git profile ${name}`])];
}

// Whether `git` is a choice of git as a container's label may name it.
export const isGitChoice = (git) => /^[a-z][a-z0-9-]{0,31}$/.test(git ?? "");

// Gives `select` the choices of git, and keeps its value where it is one still.
export function fillGitChoices(select) {
  const choices = gitChoices();
  const options = [...select.querySelectorAll("option")];
  if (options.map((o) => o.value).join() === choices.map(([value]) => value).join()) return;
  const was = select.value;
  select.replaceChildren(...choices.map(([value, text]) => new Option(text, value)));
  select.value = choices.some(([value]) => value === was) ? was : "host";
}

// The section of git: the choice of `git.default`, and a form for each git profile, which the API
// takes as a whole in `git.profiles` (SEC-git-config-in-a-volume §3, §18).
const gitDefault = document.getElementById("git-default");
const profileForm = document.getElementById("git-profile");
const profileField = (name) => document.getElementById(`git-profile-${name}`);
// The git profile the form changes; none while it adds one.
let editing = null;

function showGit() {
  fillGitChoices(gitDefault);
  const profiles = hostSettings["git.profiles"]?.value ?? {};
  document.getElementById("git-profiles").replaceChildren(...Object.entries(profiles).map(([id, profile]) => {
    const row = document.createElement("li");
    const text = document.createElement("span");
    const who = document.createElement("small");
    who.className = "muted";
    who.textContent = `${profile.name} <${profile.email}>${profile.signingKey ? ", with a signing key" : ""}`;
    text.append(`${id} `, who);
    const edit = document.createElement("h5-button");
    edit.textContent = "Edit";
    edit.ariaLabel = `Edit git profile ${id}`;
    edit.addEventListener("click", () => editProfile(id, profile));
    const remove = document.createElement("h5-button");
    remove.textContent = "Remove";
    remove.ariaLabel = `Remove git profile ${id}`;
    // A git profile in use stays: the API says what names it (§15).
    remove.addEventListener("click", () => changeProfiles((now) => {
      const { [id]: _, ...left } = now;
      return left;
    }).then((done) => { if (done && editing === id) editProfile(null); }));
    row.append(text, edit, remove);
    return row;
  }));
}

function editProfile(id, profile = {}) {
  editing = id;
  // As after a trust: the fields start anew, with nothing the user left in them shown as a problem.
  profileForm.reset();
  profileField("id").value = id ?? "";
  profileField("id").readOnly = id !== null;
  profileField("name").value = profile.name ?? "";
  profileField("email").value = profile.email ?? "";
  profileField("key").value = profile.signingKey ?? "";
  document.getElementById("git-profile-title").textContent = id ? `Change git profile ${id}` : "Add a git profile";
  document.getElementById("git-profile-save").textContent = id ? "Save" : "Add";
  document.getElementById("git-profile-cancel").hidden = id === null;
  if (id !== null) profileField("name").focus();
}

// Changes the git profiles. The API takes them as a whole, so they are read anew first: one
// removed elsewhere must not come back.
const changeProfiles = (change) => askHost(async () => {
  const { settings: now } = await request("settings");
  const profiles = change(now.find((s) => s.key === "git.profiles").value ?? {});
  if (profiles) await request("settings", "PATCH", { "git.profiles": profiles });
});

profileForm.addEventListener("submit", async (event) => {
  event.preventDefault();
  const id = profileField("id").value.trim();
  const key = profileField("key").value.trim();
  const profile = {
    name: profileField("name").value.trim(),
    email: profileField("email").value.trim(),
    ...(key && { signingKey: key }),
  };
  const done = await changeProfiles((now) => {
    if (editing === null && id in now) {
      throw new Error(`A git profile named ${id} is there already; Edit changes it.`);
    }
    // One removed elsewhere while it was changed here does not come back.
    if (editing !== null && !(id in now)) throw new Error(`Git profile ${id} was removed meanwhile.`);
    return { ...now, [id]: profile };
  });
  if (done) editProfile(null);
});
document.getElementById("git-profile-cancel").addEventListener("click", () => editProfile(null));

// Why a setting takes no change stands beside its control, which names it as its description; a
// switch lies in the label that holds it already.
for (const [index, control] of hostControls.entries()) {
  if (isSwitch(control)) continue;
  const note = control.closest("label, .setting").querySelector("small");
  note.id ||= `setting-note-${index}`;
  control.setAttribute("aria-describedby", note.id);
}

for (const control of hostControls) {
  if (!isField(control)) continue;
  control.addEventListener("input", () => typing.add(control));
  // Left with no change, the field shows what the API holds.
  control.addEventListener("blur", () => {
    if (typing.delete(control)) applyHost(control, hostSettings[control.dataset.hostSetting]);
  });
}

for (const control of hostControls) {
  control.addEventListener("change", () => {
    typing.delete(control);
    // `null` takes a setting back, and so does an emptied text.
    const text = control.value.trim();
    const value = isSwitch(control) ? control.checked
      : control.localName === "h5-field-number" && text ? Number(text) : text || null;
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
    button.current = shown;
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
  // A Reset may come while focus stays in a field typed in, so no blur ends its typing.
  for (const control of shownOf(hostControls)) typing.delete(control);
  const host = shownOf(hostControls).map((control) => control.dataset.hostSetting);
  if (host.length) changeHost(Object.fromEntries(host.map((key) => [key, null])));
  if (section.contains(claudeLogin)) changeHost({ "logins.claude": null });
}

for (const button of sections) {
  button.addEventListener("action", () => showSection(button.dataset.settingsSection));
}

// Opens the dialog, at the section `name` where one is given.
export function openSettings(name) {
  if (name) showSection(name);
  askHost();
  dialog.show();
}
document.getElementById("open-settings").addEventListener("click", () => openSettings());
document.getElementById("close-settings").addEventListener("click", () => dialog.close());
document.getElementById("reset-settings").addEventListener("click", resetSection);

// Another tab of this browser changed the settings.
addEventListener("storage", (event) => {
  if (event.key !== KEY) return;
  Object.assign(settings, read());
  apply();
});

apply();
showSection("appearance");
askHost();
