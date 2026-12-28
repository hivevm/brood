import {
  i3,
  b,
  A,
  px,
  color,
  font,
  focusRing
} from "./jpbq8dsq.js";
import {
  ChoiceFieldElement
} from "./cd4ewqaa.js";
import {
  Texts
} from "./5vd1y75g.js";
import {
  custom
} from "./vf8y3zjp.js";
import {
  ChoiceBehavior
} from "./7cgx8k3d.js";
// components/values/area-radio/spec/design.compact.json
var design_compact_default = {
  sizes: {
    default: { height: 24, padding: 0, container: 16, outline: 1, dot: 6, gap: 8, fontSize: 14, lineHeight: 20, labelSize: 12, labelLineHeight: 16, labelGap: 4, supportSize: 12, supportLineHeight: 16, supportGap: 4, areaPadding: 10, areaPaddingBlock: 4, areaRadius: 8, areaOutline: 1, areaOutlineFocus: 2 }
  },
  variants: {
    unselected: { container: "surface", outline: "outline-strong" },
    selected: { container: "accent", dot: "on-accent" },
    error: { container: "error", dot: "surface", outline: "error" }
  },
  colors: { label: "on-surface", text: "on-surface", supporting: "on-surface-muted", container: "surface", areaOutline: "outline-strong", hover: "on-surface-muted", focus: "accent" },
  minTouchTarget: 24,
  anatomy: [
    { name: "Area", part: "area", side: "left", ring: true },
    { name: "Radio button", part: "container", side: "left", ring: true },
    { name: "Label text", part: "text", side: "right" },
    { name: "Group label", part: "label", side: "top" },
    { name: "Supporting text (optional)", part: "support", side: "bottom" }
  ],
  measurements: [
    { name: "Radio button", size: "container", from: "container.left", to: "container.right", side: "top" },
    { name: "Dot", size: "dot", part: "dot", style: "width" },
    { name: "Gap to label text", size: "gap", from: "container.right", to: "text.left", side: "top", zone: true, across: "option" },
    { name: "Target size, height", size: "minTouchTarget", from: "option.top", to: "option.bottom", side: "left" },
    { name: "Group label line height", size: "labelLineHeight", from: "label.top", to: "label.bottom", side: "right" },
    { name: "Gap to group label", size: "labelGap", from: "label.bottom", to: "option.top", side: "left", zone: true, across: "label" },
    { name: "Label text line height", size: "lineHeight", from: "text.top", to: "text.bottom", side: "right" },
    { name: "Supporting text line height", size: "supportLineHeight", from: "support.content.top", to: "support.content.bottom", side: "right" },
    { name: "Outline", size: "outline", part: "container", style: "border-top-width" },
    { name: "Label text font size", size: "fontSize", part: "text", style: "font-size" },
    { name: "Group label font size", size: "labelSize", part: "label", style: "font-size" },
    { name: "Area, left padding", size: "areaPadding", from: "area.left", to: "container.left", side: "bottom", zone: true },
    { name: "Area, corner radius", size: "areaRadius", part: "area", style: "border-top-left-radius" }
  ],
  states: {
    enabled: "The radio buttons in an area: filled or outlined, like the field of a text field",
    hovered: "Radio button 6 % darker. The area: stronger outline",
    focused: "Focus ring of 2 px in accent, for keyboard focus only. The area: outline of 2 px in accent",
    pressed: "Radio button 12 % darker",
    error: "Radio buttons and message in the error color",
    disabled: "The whole component at 45 % opacity, also a single radio button"
  }
};

// components/values/area-radio/behavior.ts
class AreaRadioBehavior extends ChoiceBehavior {
  constructor(notify) {
    super({ options: [], value: "", disabled: false, required: false, touched: false, customError: "", error: null }, notify);
  }
  commit() {
    if (!this.state.disabled)
      this.configure({ touched: true });
  }
  reset(value) {
    this.configure({ value, touched: false });
  }
  get problem() {
    const { customError, required } = this.state;
    return custom(customError) ?? (required && this.selected < 0 ? { code: "required" } : null);
  }
  changed() {
    const { touched, customError, disabled } = this.state;
    this.state.error = !disabled && (touched || customError) ? this.problem : null;
  }
}

// components/values/area-radio/element.ts
class AreaRadioElement extends ChoiceFieldElement {
  static properties = {
    variant: { reflect: true },
    supporting: {},
    error: {},
    required: { type: Boolean }
  };
  behavior = new AreaRadioBehavior((reaction) => this.react(reaction));
  texts = new Texts(this);
  constructor(variant) {
    super();
    this.variant = variant;
    this.supporting = "";
    this.error = "";
    this.required = false;
    this.addEventListener("focusout", () => this.behavior.commit());
  }
  config() {
    return { ...super.config(), required: this.required, customError: this.error };
  }
  formState() {
    super.formState();
    this.validate(this.disabled ? "" : this.texts.problem(this.behavior.problem), this.renderRoot.querySelector('[part="group"]'));
  }
  ariaTargets() {
    return [{ control: this.renderRoot.querySelector('[part="group"]'), named: !!this.label }];
  }
  render() {
    const { selected, entry, state } = this.behavior;
    const text = this.texts.problem(state.error) || this.supporting;
    return b`
      <div part="group" class=${state.error ? "error" : ""} role="radiogroup" aria-labelledby=${this.label ? "label" : A} aria-describedby="support"
        aria-required=${this.required} aria-invalid=${!!state.error} aria-disabled=${this.disabled}>
        <span part="label" id="label" @mousedown=${this.onLabel}>${this.label && this.required ? `${this.label} *` : this.label}</span>
        <div part="area">${state.options.map((option, i) => b`
          <button part="option" type="button" role="radio" aria-checked=${i === selected} tabindex=${i === entry ? 0 : -1}
            ?disabled=${this.disabled || option.disabled} @click=${() => this.choose(i)} @keydown=${(e) => this.onKey(e, i)}>
            ${this.circle()}<span part="text">${option.label}</span>
          </button>`)}</div>
      </div>
      <div part="support" id="support" class="${state.error ? "error" : ""} ${text ? "" : "empty"}" aria-live="polite">${text}</div>`;
  }
  onLabel(e) {
    e.preventDefault();
    this.focus();
  }
  onKey(e, index) {
    super.onKey(e, index);
    if (e.key !== "Enter")
      return;
    e.preventDefault();
    this.internals.form?.requestSubmit();
  }
}

// components/values/area-radio/renderers/compact.ts
var d = design_compact_default.sizes.default;
var { unselected, selected, error } = design_compact_default.variants;
var c = design_compact_default.colors;

class H5AreaRadio2 extends AreaRadioElement {
  constructor() {
    super("outlined");
  }
  circle() {
    return b`<span part="container"><span part="dot"></span></span>`;
  }
  static styles = [i3`
    :host { display: inline-block; vertical-align: top; font-family: ${font}; }
    [part="group"] { display: flex; flex-direction: column; align-items: stretch; }
    /* The radio buttons are in an area like the field of the other areas, the label above it. */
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
      flex: none; display: flex; align-items: center; justify-content: center; box-sizing: border-box; width: ${px(d.container)}; height: ${px(d.container)};
      border: ${px(d.outline)} solid ${color(unselected.outline)}; border-radius: 50%; background: ${color(unselected.container)};
    }
    /* Drawn as a border: backgrounds are not shown in forced colors mode. */
    [part="dot"] { box-sizing: border-box; width: ${px(d.dot)}; height: ${px(d.dot)}; border: ${px(d.dot / 2)} solid ${color(selected.dot)}; border-radius: 50%; visibility: hidden; }
    [aria-checked="true"] [part="dot"] { visibility: visible; }
    [aria-checked="true"] [part="container"] { background: ${color(selected.container)}; border-color: ${color(selected.container)}; }
    .error [part="container"] { border-color: ${color(error.outline)}; }
    .error [aria-checked="true"] [part="container"] { background: ${color(error.container)}; }
    .error [part="dot"] { border-color: ${color(error.dot)}; }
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
    @media (forced-colors: active) { [part="dot"] { border-color: CanvasText !important; } }
    @media (forced-colors: active) { [part="area"] { outline: 1px solid CanvasText; outline-offset: -1px; } }
  `];
}
customElements.define("h5-area-radio", H5AreaRadio2);
export { H5AreaRadio2 };
