import {
  b,
  A,
  fieldColorHeadless
} from "./qe1tmd43.js";
import {
  PickerBehavior,
  headlessPickerButtons,
  pickerActions
} from "./e15pcmfk.js";
import {
  PickerFieldElement
} from "./jzqrj6hv.js";

// components/shared/pickers/color-picker/behavior.ts
var MODELS = ["hsv", "rgb", "hsl", "cmyk"];
var hue = { name: "hue", max: 360, unit: "°" };
var part = (name) => ({ name, max: 100, unit: " %" });
var byte = (name) => ({ name, max: 255, unit: "" });
var CHANNELS = {
  hsv: [hue, part("saturation"), part("brightness")],
  rgb: [byte("red"), byte("green"), byte("blue")],
  hsl: [hue, part("saturation"), part("lightness")],
  cmyk: [part("cyan"), part("magenta"), part("yellow"), part("black")]
};
var hex = (rgb) => `#${rgb.map((c) => Math.round(Math.max(0, Math.min(1, c)) * 255).toString(16).padStart(2, "0")).join("")}`;
var rgbOf = (value) => [1, 3, 5].map((i) => parseInt(value.slice(i, i + 2), 16) / 255);
function hueOf([r, g, b], fallback) {
  const max = Math.max(r, g, b), range = max - Math.min(r, g, b);
  if (range === 0)
    return fallback;
  return max === r ? 60 * (((g - b) / range + 6) % 6) : max === g ? 60 * ((b - r) / range + 2) : 60 * ((r - g) / range + 4);
}
function toHex({ h, s, v }) {
  const channel = (n) => {
    const k = (n + h / 60) % 6;
    return v / 100 * (1 - s / 100 * Math.max(0, Math.min(k, 4 - k, 1)));
  };
  return hex([channel(5), channel(3), channel(1)]);
}
function toHsv(value, fallback) {
  const rgb = rgbOf(value), max = Math.max(...rgb), range = max - Math.min(...rgb);
  return { h: hueOf(rgb, fallback.h), s: max === 0 ? fallback.s : range / max * 100, v: max * 100 };
}
function fromModel(model, values) {
  const [a = 0, b = 0, c = 0, d = 0] = values;
  switch (model) {
    case "hsv":
      return toHex({ h: a, s: b, v: c });
    case "rgb":
      return hex([a / 255, b / 255, c / 255]);
    case "hsl": {
      const s = b / 100, l = c / 100, x = s * Math.min(l, 1 - l);
      const f = (n) => {
        const k = (n + a / 30) % 12;
        return l - x * Math.max(-1, Math.min(k - 3, 9 - k, 1));
      };
      return hex([f(0), f(8), f(4)]);
    }
    case "cmyk": {
      const k = 1 - d / 100;
      return hex([(1 - a / 100) * k, (1 - b / 100) * k, (1 - c / 100) * k]);
    }
  }
}
function toModel(model, value, fallback) {
  const rgb = rgbOf(value), max = Math.max(...rgb), min = Math.min(...rgb), range = max - min;
  const [fa = 0, fb = 0, fc = 0] = fallback;
  switch (model) {
    case "hsv": {
      const { h, s, v } = toHsv(value, { h: fa, s: fb, v: 0 });
      return [h, s, v];
    }
    case "rgb":
      return rgb.map((c) => c * 255);
    case "hsl": {
      const l = (max + min) / 2;
      return [hueOf(rgb, fa), range === 0 ? fb : range / (1 - Math.abs(2 * l - 1)) * 100, l * 100];
    }
    case "cmyk": {
      if (max === 0)
        return [fa, fb, fc, 100];
      return [...rgb.map((c) => (max - c) / max * 100), (1 - max) * 100];
    }
  }
}
function parseHex(text) {
  const digits = /^\s*#?([0-9a-f]{6})\s*$/i.exec(text)?.[1];
  return digits && `#${digits.toLowerCase()}`;
}

class ColorPickerBehavior {
  notify;
  state = { value: "", draft: "", model: "hsv", values: [0, 0, 0], disabled: false };
  constructor(notify = () => {}) {
    this.notify = notify;
  }
  configure({ value, disabled }) {
    if (disabled !== undefined)
      this.state.disabled = disabled;
    if (value !== undefined) {
      this.state.value = parseHex(value) ?? "";
      this.start();
    }
    this.notify();
  }
  start(model = this.state.model) {
    Object.assign(this.state, { draft: this.state.value });
    this.show(model);
    this.notify();
  }
  show(model) {
    const { draft, values } = this.state, before = this.state.model;
    const fallback = before === model ? values : before !== "rgb" && before !== "cmyk" && model !== "rgb" && model !== "cmyk" ? values : [];
    const next = draft ? toModel(model, draft, fallback) : before === model ? values : toModel(model, "#000000", fallback);
    Object.assign(this.state, { model, values: next });
    this.notify();
  }
  pick(index, value) {
    const { model, values, disabled } = this.state, channel = CHANNELS[model][index];
    if (disabled || !channel || !Number.isFinite(value))
      return;
    const next = values.slice();
    next[index] = Math.max(0, Math.min(channel.max, value));
    Object.assign(this.state, { values: next, draft: fromModel(model, next) });
    this.notify();
  }
  get canConfirm() {
    return !this.state.disabled && !!this.state.draft;
  }
  accept() {
    if (this.canConfirm)
      this.notify("change");
  }
  cancel() {
    this.notify("cancel");
  }
}
// components/values/field-color/behavior.ts
class FieldColorBehavior extends PickerBehavior {
  constructor(notify) {
    super({
      value: "",
      text: "",
      open: false,
      locale: "en",
      required: false,
      disabled: false,
      touched: false,
      customError: "",
      error: null
    }, notify);
  }
  configure(patch) {
    super.configure(patch);
  }
  choose(value) {
    if (!this.locked)
      this.change(value, value);
  }
  confirm(value) {
    this.confirmChoice(value);
  }
  hint = "#6750a4";
  parse(text) {
    return parseHex(text);
  }
  format(value) {
    return value;
  }
  normalize(value) {
    return parseHex(value) ?? "";
  }
  allowed(value) {
    return !!parseHex(value);
  }
}

// components/shared/pickers/color-picker/view.ts
var STOPS = 7;

class ColorPickerView {
  host;
  texts;
  callbacks;
  behavior = new ColorPickerBehavior((reaction) => {
    if (this.quiet)
      return;
    this.host.requestUpdate();
    if (reaction === "change")
      this.callbacks.change(this.behavior.state.draft);
    else if (reaction === "cancel")
      this.callbacks.cancel();
  });
  quiet = false;
  constructor(host, texts, callbacks) {
    this.host = host;
    this.texts = texts;
    this.callbacks = callbacks;
  }
  open() {
    this.behavior.start();
  }
  render(config, look) {
    const b2 = this.behavior, st = b2.state;
    if (st.value !== config.value || st.disabled !== config.disabled) {
      this.quiet = true;
      try {
        b2.configure(config);
      } finally {
        this.quiet = false;
      }
    }
    const m = this.texts.messages, { model, draft, disabled } = st;
    return b`<div part="picker" class=${disabled ? "disabled" : ""} @keydown=${(e) => this.onKey(e)}>
      <div part="models" role="radiogroup" aria-label=${m.colorModel} @keydown=${(e) => this.onModelKey(e)}>
        ${MODELS.map((name) => b`<button part="model${name === model ? " current" : ""}" type="button" role="radio" aria-checked=${name === model}
          tabindex=${name === model ? 0 : -1} ?disabled=${disabled} @click=${() => b2.show(name)}>${name.toUpperCase()}</button>`)}
      </div>
      ${CHANNELS[model].map((_, i) => this.slider(i))}
      <div part="footer">
        <span part="preview" class=${draft ? "" : "empty"} style=${draft ? `background: ${draft}` : ""}></span>
        <span part="hex">${draft}</span>
        ${pickerActions(m, look.buttons, () => b2.cancel(), () => b2.accept(), b2.canConfirm)}
      </div>
    </div>`;
  }
  slider(index) {
    const { model, values, disabled } = this.behavior.state, channel = CHANNELS[model][index];
    const name = this.texts.messages[channel.name], value = Math.round(values[index] ?? 0), id = `color-${index}`;
    const stops = Array.from({ length: STOPS }, (_, i) => fromModel(model, values.map((v, j) => j === index ? i * channel.max / (STOPS - 1) : v)));
    const pick = (e) => {
      e.stopPropagation();
      this.behavior.pick(index, Number(e.target.value));
    };
    return b`<div class="slider">
      <label for=${id}>${name}</label>
      <span class="number"><input part="number" type="number" min="0" max=${channel.max} step="1" .value=${String(value)} ?disabled=${disabled}
        aria-label=${name} @input=${pick} @change=${(e) => e.stopPropagation()}>${channel.unit.trim()}</span>
      <input part="slider" id=${id} type="range" min="0" max=${channel.max} .value=${String(value)} ?disabled=${disabled} aria-valuetext="${value}${channel.unit}"
        style="--track: linear-gradient(to right, ${stops.join(", ")})" @input=${pick} @change=${(e) => e.stopPropagation()}></div>`;
  }
  onKey(e) {
    if (e.key !== "Enter" || e.isComposing || !e.target.matches("input"))
      return;
    e.preventDefault();
    this.behavior.accept();
  }
  onModelKey(e) {
    const step = { ArrowRight: 1, ArrowDown: 1, ArrowLeft: -1, ArrowUp: -1 }[e.key];
    if (!step || this.behavior.state.disabled)
      return;
    e.preventDefault();
    const at = MODELS.indexOf(this.behavior.state.model), next = MODELS[(at + step + MODELS.length) % MODELS.length];
    this.behavior.show(next);
    const group = e.currentTarget;
    this.host.updateComplete.then(() => group.querySelector('[aria-checked="true"]')?.focus());
  }
}

// components/values/field-color/element.ts
class FieldColorElement extends PickerFieldElement {
  static component = "field-color";
  static styles = fieldColorHeadless;
  static defaults = { variant: "outlined" };
  behavior = new FieldColorBehavior((reaction) => this.react(reaction));
  get colorPicker() {
    return { buttons: this.option("buttons", headlessPickerButtons) };
  }
  picker = new ColorPickerView(this, this.texts, {
    change: (value) => {
      this.behavior.confirm(value);
      this.find("button").focus();
    },
    cancel: () => {
      this.behavior.close();
      this.find("button").focus();
    }
  });
  get hint() {
    return this.behavior.hint;
  }
  get action() {
    return this.texts.messages.chooseColor;
  }
  inputAttributes() {
    return { ...super.inputAttributes(), autocapitalize: "off", maxlength: 7 };
  }
  trigger() {
    const { value } = this.behavior.state;
    return b`<span part="swatch" class=${value ? "" : "empty"} style=${value ? `background: ${value}` : A}></span>`;
  }
  opened(panel) {
    this.picker.open();
    this.updateComplete.then(() => panel.querySelector('[part="slider"]').focus());
  }
  popup() {
    const { value } = this.behavior.state, m = this.texts.messages;
    return b`<div part="panel" id="popup" role="dialog" aria-label=${this.label || m.color} popover="manual"
      @keydown=${this.onEscape} @mousedown=${this.keepFocus}>
      ${this.picker.render({ value, disabled: this.disabled }, this.colorPicker)}
    </div>`;
  }
  keepFocus(e) {
    if (!e.target.closest("input, button, h5-button"))
      e.preventDefault();
  }
}

// components/values/field-color/tag.ts
class H5FieldColor2 extends FieldColorElement {
}
customElements.define("h5-field-color", H5FieldColor2);

export { H5FieldColor2 };
