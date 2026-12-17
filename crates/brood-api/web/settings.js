// The settings of the web UI that concern this browser alone: they stay in its storage, and no
// request carries them. Each control of the dialog names its setting in `data-setting`.

const KEY = "brood.settings";
const DEFAULTS = { theme: "system", terminalSize: 14, terminalBlink: true };

// Whether a value read from the storage is one a setting takes; another gives the default.
const ALLOWED = {
  theme: (v) => ["system", "light", "dark"].includes(v),
  terminalSize: (v) => Number.isInteger(v) && v >= 8 && v <= 32,
  terminalBlink: (v) => typeof v === "boolean",
};

const dialog = document.getElementById("settings");
const controls = [...dialog.querySelectorAll("[data-setting]")];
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
    else control.value = value;
  }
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

function showSection(name) {
  for (const button of sections) {
    const shown = button.dataset.settingsSection === name;
    button.setAttribute("aria-current", shown);
    document.getElementById(`settings-${button.dataset.settingsSection}`).hidden = !shown;
  }
}

for (const button of sections) {
  button.addEventListener("click", () => showSection(button.dataset.settingsSection));
}

document.getElementById("open-settings").addEventListener("click", () => dialog.showModal());
document.getElementById("close-settings").addEventListener("click", () => dialog.close());
document.getElementById("reset-settings").addEventListener("click", () => change(DEFAULTS));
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
