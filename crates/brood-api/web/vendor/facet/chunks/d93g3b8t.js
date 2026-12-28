import {
  r2,
  i3,
  b,
  A,
  px,
  dropdown,
  color,
  tint,
  focusRing
} from "./jpbq8dsq.js";
import {
  PickerBehavior,
  compactPickerActions
} from "./2jq6mvmk.js";
import {
  icons
} from "./pxrb93fj.js";
import {
  PickerFieldElement
} from "./jq8swsvs.js";
import {
  compactFieldStyles,
  compactSideStyles
} from "./h6jsxw5k.js";
// components/values/field-color/spec/design.compact.json
var design_compact_default = {
  sizes: { default: { height: 32, padding: 10, radius: 8, outline: 1, outlineFocus: 2, fontSize: 14, lineHeight: 20, labelSize: 12, labelLineHeight: 16, labelGap: 4, supportSize: 12, supportLineHeight: 16, supportGap: 4, swatch: 16, swatchTarget: 24, swatchGap: 8, swatchRadius: 4, icon: 16, iconTarget: 24, iconGap: 8 } },
  variants: {
    outlined: { container: "surface", outline: "outline-strong" }
  },
  colors: { input: "on-surface", label: "on-surface", supporting: "on-surface-muted", swatch: "outline-strong", hover: "on-surface-muted", focus: "accent", error: "error", icon: "on-surface-muted" },
  picker: "color-picker",
  anatomy: [
    { name: "Container", part: "field", side: "left", ring: true, variants: ["outlined"] },
    { name: "Label text", part: "label", side: "top", variants: ["outlined"] },
    { name: "Input text", part: "input", side: "bottom", at: 0.8, variants: ["outlined"] },
    { name: "Supporting text", part: "support", side: "right", variants: ["outlined"] },
    { name: "Color button", part: "swatch", side: "top", variants: ["outlined"] }
  ],
  measurements: [
    { name: "Left padding", size: "padding", from: "field.left", to: "input.content.left", side: "top", zone: true, variants: ["outlined"] },
    { name: "Gap to color", size: "swatchGap", from: "input.content.right", to: "swatch.left", side: "top", zone: true, variants: ["outlined"] },
    { name: "Right padding", size: "padding", from: "swatch.right", to: "field.right", side: "top", zone: true, variants: ["outlined"] },
    { name: "Color", size: "swatch", from: "swatch.left", to: "swatch.right", side: "top", variants: ["outlined"] },
    { name: "Height", size: "height", from: "field.top", to: "field.bottom", side: "left", variants: ["outlined"] },
    { name: "Label line height", size: "labelLineHeight", from: "label.top", to: "label.bottom", side: "left", variants: ["outlined"] },
    { name: "Gap to label", size: "labelGap", from: "label.bottom", to: "field.top", side: "right", zone: true, variants: ["outlined"] },
    { name: "Supporting text line height", size: "supportLineHeight", from: "support.content.top", to: "support.content.bottom", side: "left", variants: ["outlined"] },
    { name: "Gap to supporting text", size: "supportGap", from: "field.bottom", to: "support.content.top", side: "right", zone: true, across: "support", variants: ["outlined"] },
    { name: "Corner radius", size: "radius", part: "field", style: "border-top-left-radius", variants: ["outlined"] },
    { name: "Color corner radius", size: "swatchRadius", part: "swatch", style: "border-top-left-radius", variants: ["outlined"] },
    { name: "Input font size", size: "fontSize", part: "input", style: "font-size", variants: ["outlined"] },
    { name: "Input line height", size: "lineHeight", part: "input", style: "line-height", variants: ["outlined"] },
    { name: "Label font size", size: "labelSize", part: "label", style: "font-size", variants: ["outlined"] },
    { name: "Supporting text font size", size: "supportSize", part: "support", style: "font-size", variants: ["outlined"] }
  ],
  states: {
    enabled: "Default appearance. The label always stands above the field",
    hovered: "Stronger outline",
    focused: "Outline of 2 px in accent. Focus ring of 2 px on the color button, for keyboard focus only",
    error: "Outline and message in the error color",
    disabled: "The whole component at 45 % opacity"
  }
};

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
        ${look.actions(m, () => b2.cancel(), () => b2.accept(), b2.canConfirm)}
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
  behavior = new FieldColorBehavior((reaction) => this.react(reaction));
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
// components/shared/pickers/color-picker/spec/design.compact.json
var design_compact_default2 = {
  sizes: { default: { padding: 12, labelSize: 12, labelLineHeight: 16, sliderHeight: 24, sliderGap: 4, track: 8, handle: 16, panelWidth: 240, panelRadius: 8, modelHeight: 24, modelInset: 2, modelRadius: 6, modelSize: 12, modelGap: 8, numberWidth: 48, numberHeight: 20, numberRadius: 4, preview: 16, previewRadius: 4, footerGap: 8 } },
  variants: {
    picker: { container: "container", outline: "outline", label: "on-surface", handle: "surface", handleOutline: "on-surface", models: "fill", modelCurrent: "raised", number: "on-surface", numberOutline: "outline-strong", numberFocus: "accent" }
  },
  anatomy: [
    { name: "Panel beside the field", part: "panel", side: "left", ring: true },
    { name: "Container", part: "picker", side: "left", ring: true },
    { name: "Switch between the color models", part: "models", side: "top" },
    { name: "Slider", part: "slider", side: "right" },
    { name: "Value as a number", part: "number", side: "right" },
    { name: "Chosen color", part: "preview", side: "bottom" },
    { name: "Cancel and OK", part: "actions", side: "right", ring: true }
  ],
  measurements: [
    { name: "Padding, left", size: "padding", from: "picker.left", to: "slider.left", side: "bottom", zone: true, across: "picker" },
    { name: "Padding, right", size: "padding", from: "slider.right", to: "picker.right", side: "bottom", zone: true, across: "picker" },
    { name: "Slider height", size: "sliderHeight", from: "slider.top", to: "slider.bottom", side: "left" },
    { name: "Label font size", size: "labelSize", part: "picker", style: "font-size" },
    { name: "Label line height", size: "labelLineHeight", part: "picker", style: "line-height" },
    { name: "Model switch, height", size: "modelHeight", from: "models.top", to: "models.bottom", side: "left" },
    { name: "Number, width", size: "numberWidth", from: "number.left", to: "number.right", side: "top" },
    { name: "Number, height", size: "numberHeight", from: "number.top", to: "number.bottom", side: "right" },
    { name: "Chosen color", size: "preview", from: "preview.left", to: "preview.right", side: "bottom" },
    { name: "Panel, width", size: "panelWidth", from: "panel.left", to: "panel.right", side: "bottom" },
    { name: "Panel, corner radius", size: "panelRadius", part: "panel", style: "border-top-left-radius" }
  ],
  states: {
    enabled: "Default appearance",
    focused: "Focus ring of 2 px on the handle of the slider or on the model that has the keyboard focus, for keyboard focus only. A number: outline of 2 px in accent",
    disabled: "The whole component at 45 % opacity"
  }
};

// components/shared/compact/color-picker.ts
var d = design_compact_default2.sizes.default;
var c = design_compact_default2.variants.picker;
var track = `box-sizing: border-box; height: ${px(d.track)}; border-radius: ${px(d.track / 2)}; background: var(--track);
  box-shadow: inset 0 0 0 1px ${color(c.outline)};`;
var thumb = `appearance: none; box-sizing: border-box; width: ${px(d.handle)}; height: ${px(d.handle)}; border: 2px solid ${color(c.handleOutline)};
  border-radius: 50%; background: ${color(c.handle)};`;
var parts = [["-webkit-slider-runnable-track", "-webkit-slider-thumb"], ["-moz-range-track", "-moz-range-thumb"]].map(([line, handle]) => `
  [part="slider"]::${line} { ${track} }
  [part="slider"]::${handle} { ${thumb} }
  [part="slider"]:focus-visible::${handle} { ${focusRing} }`).join("");
var compactColorPickerStyles = (fieldHeight) => [i3`
  [part="panel"] {
    ${dropdown} padding: 0;
    width: ${px(d.panelWidth)}; max-height: calc(50dvh - ${px(fieldHeight / 2 + 4)});
    border-radius: ${px(d.panelRadius)}; background: ${color(c.container)}; color: ${color(c.label)};
    box-shadow: inset 0 0 0 1px ${color(c.outline)}, 0 4px 16px rgb(0 0 0 / .16);
    font-size: ${px(d.labelSize)}; line-height: ${px(d.labelLineHeight)};
  }
  @media (forced-colors: active) { [part="panel"] { border: 1px solid CanvasText; } }
  [part="picker"] { box-sizing: border-box; padding: ${px(d.padding)}; color: ${color(c.label)}; font-size: ${px(d.labelSize)}; line-height: ${px(d.labelLineHeight)}; }
  [part="picker"].disabled { opacity: .45; }
  [part="models"] { display: flex; padding: ${px(d.modelInset)}; margin-bottom: ${px(d.modelGap)}; border-radius: ${px(d.modelRadius)}; background: ${color(c.models)}; }
  [part~="model"] {
    flex: 1; box-sizing: border-box; height: ${px(d.modelHeight - 2 * d.modelInset)}; margin: 0; padding: 0; border: 0; border-radius: ${px(d.modelRadius - d.modelInset)};
    background: transparent; color: inherit; font: inherit; font-size: ${px(d.modelSize)}; font-weight: 500; cursor: pointer;
  }
  [part~="model"]:not(:disabled, [part~="current"]):hover { background: ${tint("transparent", 6)}; }
  [part~="model"][part~="current"] { background: ${color(c.modelCurrent)}; box-shadow: 0 1px 2px rgb(0 0 0 / .16); }
  [part~="model"]:focus-visible { ${focusRing} }
  .slider { display: flex; flex-wrap: wrap; align-items: center; justify-content: space-between; }
  .number { display: flex; align-items: center; gap: 4px; }
  [part="number"] {
    box-sizing: border-box; width: ${px(d.numberWidth)}; height: ${px(d.numberHeight)}; margin: 0; padding: 0 4px; border: 0; border-radius: ${px(d.numberRadius)};
    box-shadow: inset 0 0 0 1px ${color(c.numberOutline)}; background: transparent; color: ${color(c.number)}; font: inherit; text-align: end; outline: none; -moz-appearance: textfield;
  }
  [part="number"]::-webkit-inner-spin-button { margin: 0; }
  [part="number"]:focus { box-shadow: inset 0 0 0 2px ${color(c.numberFocus)}; }
  [part="footer"] { display: flex; align-items: center; gap: ${px(d.footerGap)}; margin-top: ${px(d.footerGap)}; }
  [part="preview"] { flex: none; box-sizing: border-box; width: ${px(d.preview)}; height: ${px(d.preview)}; border-radius: ${px(d.previewRadius)}; border: 1px solid ${color(c.outline)}; forced-color-adjust: none; }
  [part="preview"].empty { background: linear-gradient(to top right, transparent calc(50% - 1px), ${color(c.outline)} 50%, transparent calc(50% + 1px)); }
  [part="hex"] { font-variant-numeric: tabular-nums; }
  [part="actions"] { display: flex; align-items: center; gap: 8px; margin-left: auto; }
  @media (forced-colors: active) { [part~="model"][part~="current"] { outline: 2px solid Highlight; outline-offset: -2px; } }
  .slider + .slider { margin-top: ${px(d.sliderGap)}; }
  [part="slider"] {
    appearance: none; width: 100%; height: ${px(d.sliderHeight)}; margin: 0; background: none; cursor: pointer; outline: none; forced-color-adjust: none;
  }
  [part="slider"]::-webkit-slider-thumb { margin-top: ${px((d.track - d.handle) / 2)}; }
`, r2(parts)];
var compactColorPicker = { actions: (m, cancel, confirm, canConfirm) => compactPickerActions(m, cancel, confirm, canConfirm) };

// components/values/field-color/renderers/compact.ts
var d2 = design_compact_default.sizes.default;

class H5FieldColor2 extends FieldColorElement {
  colorPicker = compactColorPicker;
  clearIcon = icons.close;
  constructor() {
    super("outlined");
  }
  static styles = [compactFieldStyles(d2, { ...design_compact_default.colors, ...design_compact_default.variants.outlined }), compactSideStyles(d2, design_compact_default.colors), i3`
    [part="field"] { anchor-name: --field; }
    /* The color button: the swatch instead of an icon, with the focus ring around it. */
    [part="button"] { border-radius: ${px(d2.swatchRadius)}; padding: ${px((d2.iconTarget - d2.swatch) / 2)}; }
    [part="button"]:focus-visible { outline: none; }
    [part="button"]:focus-visible [part="swatch"] { ${focusRing} }
    [part="swatch"] {
      display: block; box-sizing: border-box; width: ${px(d2.swatch)}; height: ${px(d2.swatch)}; border-radius: ${px(d2.swatchRadius)};
      border: 1px solid ${color(design_compact_default.colors.swatch)}; forced-color-adjust: none;
    }
    /* No color: empty, struck through. */
    [part="swatch"].empty { background: linear-gradient(to top right, transparent calc(50% - 1px), ${color(design_compact_default.colors.swatch)} 50%, transparent calc(50% + 1px)); }
  `, ...compactColorPickerStyles(d2.height)];
}
customElements.define("h5-field-color", H5FieldColor2);

export { H5FieldColor2 };
