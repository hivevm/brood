import {
  i3,
  b,
  A,
  same,
  px,
  color,
  font,
  focusRing
} from "./jpbq8dsq.js";
import {
  FieldElement
} from "./7tark3p7.js";
import {
  toggled
} from "./x3xp0sh1.js";
import {
  custom
} from "./vf8y3zjp.js";
import {
  readOptions,
  observeOptions
} from "./tptd837q.js";
// components/values/area-checkbox/spec/design.compact.json
var design_compact_default = {
  sizes: {
    default: { height: 24, padding: 0, container: 16, outline: 1, radius: 4, icon: 16, gap: 8, fontSize: 14, lineHeight: 20, labelSize: 12, labelLineHeight: 16, labelGap: 4, supportSize: 12, supportLineHeight: 16, supportGap: 4, areaPadding: 10, areaPaddingBlock: 4, areaRadius: 8, areaOutline: 1, areaOutlineFocus: 2 }
  },
  variants: {
    unselected: { container: "surface", outline: "outline-strong" },
    selected: { container: "accent", icon: "on-accent" },
    error: { container: "error", icon: "surface", outline: "error" }
  },
  colors: { label: "on-surface", text: "on-surface", supporting: "on-surface-muted", container: "surface", areaOutline: "outline-strong", hover: "on-surface-muted", focus: "accent" },
  minTouchTarget: 24,
  anatomy: [
    { name: "Area", part: "area", side: "left", ring: true },
    { name: "Checkbox", part: "container", side: "left", ring: true },
    { name: "Label text", part: "text", side: "right" },
    { name: "Group label", part: "label", side: "top" },
    { name: "Supporting text (optional)", part: "support", side: "bottom" }
  ],
  measurements: [
    { name: "Checkbox", size: "container", from: "container.left", to: "container.right", side: "top" },
    { name: "Gap to label text", size: "gap", from: "container.right", to: "text.left", side: "top", zone: true, across: "option" },
    { name: "Target size, height", size: "minTouchTarget", from: "option.top", to: "option.bottom", side: "left" },
    { name: "Group label line height", size: "labelLineHeight", from: "label.top", to: "label.bottom", side: "right" },
    { name: "Gap to group label", size: "labelGap", from: "label.bottom", to: "option.top", side: "left", zone: true, across: "label" },
    { name: "Label text line height", size: "lineHeight", from: "text.top", to: "text.bottom", side: "right" },
    { name: "Supporting text line height", size: "supportLineHeight", from: "support.content.top", to: "support.content.bottom", side: "right" },
    { name: "Corner radius", size: "radius", part: "container", style: "border-top-left-radius" },
    { name: "Label text font size", size: "fontSize", part: "text", style: "font-size" },
    { name: "Group label font size", size: "labelSize", part: "label", style: "font-size" },
    { name: "Area, left padding", size: "areaPadding", from: "area.left", to: "container.left", side: "bottom", zone: true },
    { name: "Area, corner radius", size: "areaRadius", part: "area", style: "border-top-left-radius" }
  ],
  states: {
    enabled: "The checkboxes in an area: filled or outlined, like the field of a text field",
    hovered: "Checkbox 6 % darker. The area: stronger outline",
    focused: "Focus ring of 2 px in accent, for keyboard focus only. The area: outline of 2 px in accent",
    pressed: "Checkbox 12 % darker",
    error: "Checkboxes and message in the error color",
    disabled: "The whole component at 45 % opacity, also a single checkbox"
  }
};

// components/values/area-checkbox/behavior.ts
class AreaCheckboxBehavior {
  notify;
  state = { options: [], value: [], required: false, disabled: false, touched: false, customError: "", error: null };
  constructor(notify = () => {}) {
    this.notify = notify;
  }
  configure(patch) {
    if (patch.value)
      patch.value = [...new Set(patch.value)];
    this.update(patch);
  }
  checked(index) {
    const option = this.state.options[index];
    return !!option && this.state.value.includes(option.value);
  }
  get selected() {
    return this.state.options.flatMap((_, i) => this.checked(i) ? [i] : []);
  }
  toggle(index) {
    const option = this.state.options[index];
    if (this.state.disabled || !option || option.disabled)
      return;
    this.update({ value: toggled(this.state.options, this.state.value, option.value), touched: true });
    this.notify("input");
    this.notify("change");
  }
  commit() {
    if (!this.state.disabled)
      this.update({ touched: true });
  }
  reset(value) {
    this.update({ value: [...new Set(value)], touched: false });
  }
  get problem() {
    const { customError, required } = this.state;
    return custom(customError) ?? (required && !this.selected.length ? { code: "required" } : null);
  }
  update(patch) {
    Object.assign(this.state, patch);
    const { touched, customError, disabled } = this.state;
    this.state.error = !disabled && (touched || customError) ? this.problem : null;
    this.notify();
  }
}

// components/values/area-checkbox/element.ts
class AreaCheckboxElement extends FieldElement {
  static properties = {
    variant: { reflect: true },
    name: { reflect: true },
    value: { attribute: false }
  };
  behavior = new AreaCheckboxBehavior((reaction) => this.react(reaction));
  observer;
  started = false;
  constructor(variant) {
    super();
    this.variant = variant;
    this.name = "";
    this.value = [];
    this.addEventListener("focusout", () => this.behavior.commit());
  }
  connectedCallback() {
    super.connectedCallback();
    const read = () => {
      this.push();
      this.behavior.configure({ options: readOptions(this) });
    };
    this.observer = observeOptions(this, read);
    if (!this.started && !this.value.length)
      this.value = this.defaults();
    this.started = true;
    read();
  }
  disconnectedCallback() {
    super.disconnectedCallback();
    this.observer?.disconnect();
  }
  defaults() {
    return [...this.querySelectorAll("option")].filter((o) => o.defaultSelected).map((o) => o.value);
  }
  react(reaction) {
    if (!same(this.value, this.behavior.state.value))
      this.value = [...this.behavior.state.value];
    this.requestUpdate();
    this.emit(reaction);
  }
  push() {
    const s = this.behavior.state;
    const config = { required: this.required, disabled: this.disabled, customError: this.error };
    const changed = Object.keys(config).some((key) => s[key] !== config[key]);
    if (changed || !same(s.value, this.value))
      this.behavior.configure({ ...config, value: this.value });
  }
  willUpdate() {
    this.push();
  }
  formState() {
    this.submit(this.value);
    this.validate(this.disabled ? "" : this.texts.problem(this.behavior.problem), this.renderRoot.querySelector('[part="option"]'));
  }
  formResetCallback() {
    this.behavior.reset(this.defaults());
  }
  ariaTargets() {
    return [{ control: this.renderRoot.querySelector('[part="group"]'), named: !!this.label }];
  }
  render() {
    const { state } = this.behavior;
    return b`
      <div part="group" class=${state.error ? "error" : ""} role="group" aria-labelledby=${this.label ? "label" : A} aria-describedby="support">
        <span part="label" id="label" @mousedown=${this.onLabel}>${this.labelContent}</span>
        <div part="area">${state.options.map((option, i) => b`
          <button part="option" type="button" role="checkbox" aria-checked=${this.behavior.checked(i)} aria-invalid=${!!state.error}
            ?disabled=${this.disabled || option.disabled} @click=${() => this.toggle(i)} @keydown=${this.onKey}>
            ${this.box()}<span part="text">${option.label}</span>
          </button>`)}</div>
      </div>
      ${this.supportText(state.error, false)}`;
  }
  toggle(index) {
    this.push();
    this.behavior.toggle(index);
  }
  onLabel(e) {
    e.preventDefault();
    this.focus();
  }
  onKey(e) {
    if (e.key !== "Enter")
      return;
    e.preventDefault();
    this.internals.form?.requestSubmit();
  }
}

// components/values/area-checkbox/renderers/compact.ts
var d = design_compact_default.sizes.default;
var { unselected, selected, error } = design_compact_default.variants;
var c = design_compact_default.colors;

class H5AreaCheckbox2 extends AreaCheckboxElement {
  constructor() {
    super("outlined");
  }
  box() {
    return b`<span part="container"><svg part="icon" viewBox="0 0 16 16" aria-hidden="true"><path d="M3.5 8.5l3 3 6-6.5"></path></svg></span>`;
  }
  static styles = [i3`
    :host { display: inline-block; vertical-align: top; font-family: ${font}; }
    [part="group"] { display: flex; flex-direction: column; align-items: stretch; }
    /* The checkboxes are in an area like the field of the other areas, the label above it. */
    [part="area"] {
      --line: ${color(c.areaOutline)}; --width: ${px(d.areaOutline)};
      display: flex; flex-direction: column; align-items: start; padding: ${px(d.areaPaddingBlock)} ${px(d.areaPadding)}; border-radius: ${px(d.areaRadius)};
      background: ${color(c.container)}; box-shadow: inset 0 0 0 var(--width) var(--line);
    }
    [part="area"]:hover { --line: ${color(c.hover)}; }
    [part="area"]:focus-within { --line: ${color(c.focus)}; --width: ${px(d.areaOutlineFocus)}; }
    .error [part="area"] { --line: ${color(error.outline)}; }
    [part="label"] { margin-bottom: ${px(d.labelGap)}; font-size: ${px(d.labelSize)}; line-height: ${px(d.labelLineHeight)}; font-weight: 500; color: ${color(c.label)}; cursor: default; }
    [part="label"]:empty { display: none; }

    [part="option"] {
      display: flex; align-items: center; gap: ${px(d.gap)}; min-height: ${px(d.height)}; margin: 0; padding: ${px((d.height - d.lineHeight) / 2)} 0; border: 0;
      background: transparent; color: ${color(c.text)}; outline: none; cursor: pointer; text-align: left;
      font: inherit; font-size: ${px(d.fontSize)}; line-height: ${px(d.lineHeight)}; -webkit-tap-highlight-color: transparent;
    }
    [part="container"] {
      position: relative; flex: none; box-sizing: border-box; width: ${px(d.container)}; height: ${px(d.container)}; border-radius: ${px(d.radius)};
      background: ${color(unselected.container)}; box-shadow: inset 0 0 0 ${px(d.outline)} ${color(unselected.outline)};
    }
    [part="icon"] { position: absolute; inset: 0; width: ${px(d.icon)}; height: ${px(d.icon)}; fill: none; stroke: ${color(selected.icon)}; stroke-width: 2; visibility: hidden; }
    [aria-checked="true"] [part="container"] { background: ${color(selected.container)}; box-shadow: none; }
    [aria-checked="true"] [part="icon"] { visibility: visible; }
    .error [part="container"] { box-shadow: inset 0 0 0 ${px(d.outline)} ${color(error.outline)}; }
    .error [aria-checked="true"] [part="container"] { background: ${color(error.container)}; }
    .error [part="icon"] { stroke: ${color(error.icon)}; }
    [part="option"]:hover [part="container"] { filter: brightness(.94); }
    [part="option"]:active [part="container"] { filter: brightness(.88); }
    [part="option"]:focus-visible [part="container"] { ${focusRing} }

    [part="support"] { padding-top: ${px(d.supportGap)}; font-size: ${px(d.supportSize)}; line-height: ${px(d.supportLineHeight)}; color: ${color(c.supporting)}; }
    [part="support"].error { color: ${color(error.outline)}; }
    [part="support"].empty { display: none; }
    [part="option"]:disabled { cursor: default; opacity: .45; }
    [part="option"]:disabled [part="container"] { filter: none; }
    :host([disabled]) { opacity: .45; }
    :host([disabled]) [part="option"] { opacity: 1; }
    @media (forced-colors: active) {
      [part="area"] { outline: 1px solid CanvasText; outline-offset: -1px; }
      [part="container"] { border: 1px solid; }
      [part="icon"] { inset: -1px; stroke: CanvasText !important; }
    }
  `];
}
customElements.define("h5-area-checkbox", H5AreaCheckbox2);
export { H5AreaCheckbox2 };
