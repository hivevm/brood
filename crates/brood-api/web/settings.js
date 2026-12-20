// The settings dialog. What concerns this browser alone stays in its storage, and no request
// carries it: each of its controls names its setting in `data-setting`. The host's settings, which
// the CLI reads too, go through the API: their controls name them in `data-host-setting`
// (API-settings-name-trusted-urls).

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

// Says where the variables of the telemetry reach no container
// (OPS-telemetry-of-serve-and-workspaces §7, §9).
function showTelemetry() {
  const note = !telemetryIsOn ? "Telemetry is off: without a collector in the section Telemetry, nothing here has an effect."
    : !hostSettings["telemetry.workspaces.endpoint"]?.value ? "Nothing here has an effect until the section Telemetry names the collector's address as a container reaches it."
    : "";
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
  // A choice of logins that the CLI made and the list lacks, such as one program of a profile.
  if (control.matches("[data-login-profiles]") && setting && control.value !== setting.value) {
    control.append(new Option(setting.value, setting.value, true, true));
  }
  control.parentElement.querySelector("small").textContent = byVariable
    ? `The variable ${setting.from} of brood serve sets this.`
    : setting?.waitsForServe ? "A change waits for the next brood serve." : "";
}

async function request(path, method = "GET", body = undefined) {
  const response = await fetch(`/api/v1/${path}`, {
    method,
    ...(body && { headers: { "Content-Type": "application/json" }, body: JSON.stringify(body) }),
  });
  const answer = await response.json();
  if (!response.ok) throw new Error(answer.error ?? `refused with ${response.status}`);
  return answer;
}

// Makes the change `first` asks for, then reads the host's settings and login profiles; one after
// another, so that the last answer is the last state. A change refused shows why, and leaves
// everything as it was. It ends with whether nothing was refused.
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
      showProfiles((await request("logins")).profiles);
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

// Lists the login profiles in the dialog, and offers them in each choice of logins.
function showProfiles(profiles) {
  for (const select of document.querySelectorAll("[data-login-profiles]")) {
    const chosen = select.value;
    for (const option of select.querySelectorAll("[data-profile]")) option.remove();
    for (const { name } of profiles) {
      const option = new Option(`Profile ${name}`, name);
      option.dataset.profile = "";
      select.append(option);
    }
    select.value = [...select.options].some((o) => o.value === chosen) ? chosen : select.options[0].value;
  }
  document.getElementById("login-profiles").replaceChildren(...profiles.map((profile) => {
    const row = document.createElement("li");
    const text = document.createElement("span");
    const state = document.createElement("small");
    const remove = document.createElement("button");
    const signed = (what, has) => `${what}: ${has ? "signed in" : "no login"}`;
    state.className = "muted";
    state.textContent = `${signed("Claude Code", profile.claude)}, ${signed("gh", profile.gh)}`;
    text.append(`${profile.name} `, state);
    remove.type = "button";
    remove.textContent = "Remove";
    remove.addEventListener("click", () => {
      if (!confirm(`Remove the profile ${profile.name} with its logins and transcripts?`)) return;
      askHost(() => request(`logins/${encodeURIComponent(profile.name)}`, "DELETE"));
    });
    row.append(text, remove);
    return row;
  }));
}

document.getElementById("add-profile").addEventListener("submit", async (event) => {
  event.preventDefault();
  const name = document.getElementById("profile-name");
  if (await askHost(() => request("logins", "POST", { name: name.value.trim() }))) name.value = "";
});

// The trusted sources, each with the logins a Git URL's new Workspace gets from it
// (SEC-logins-given-by-trusted-sources §2).
function loginsNamed(logins) {
  if (logins === "none") return "no login";
  const [source, only] = logins.split(":");
  const whose = source === "host" ? "the host's own" : `the profile ${source}'s`;
  return only ? `${whose} login of ${only === "gh" ? "gh" : "Claude Code"} alone` : `${whose} logins`;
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
      // (SEC-logins-given-by-trusted-sources §4).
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
  const logins = document.getElementById("trusted-logins").value;
  // Trust is given only where the user confirms it (SEC-logins-given-by-trusted-sources §4).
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
  document.getElementById("settings-kept").textContent = shownOf(hostControls).length
    ? "Kept on the host, for the brood command too."
    : "Kept in this browser; each change holds at once.";
}

function resetSection() {
  const own = shownOf(controls).map((control) => control.dataset.setting);
  if (own.length) change(Object.fromEntries(own.map((name) => [name, DEFAULTS[name]])));
  const host = shownOf(hostControls).map((control) => control.dataset.hostSetting);
  if (host.length) changeHost(Object.fromEntries(host.map((key) => [key, null])));
}

for (const button of sections) {
  button.addEventListener("click", () => showSection(button.dataset.settingsSection));
}

document.getElementById("open-settings").addEventListener("click", () => {
  askHost();
  dialog.showModal();
});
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
