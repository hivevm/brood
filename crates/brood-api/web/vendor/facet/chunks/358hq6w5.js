import {
  i3,
  b,
  px,
  color,
  focusRing
} from "./jpbq8dsq.js";
import {
  Texts
} from "./5vd1y75g.js";
import {
  ToggleElement
} from "./9vtzh0f5.js";
import {
  ToggleBehavior
} from "./ytv8s83n.js";
// components/values/checkbox/spec/design.compact.json
var design_compact_default = {
  sizes: { default: { height: 16, padding: 0, icon: 16, radius: 4, outline: 1 } },
  variants: {
    unselected: { container: "surface", outline: "outline-strong" },
    selected: { container: "accent", icon: "on-accent" },
    indeterminate: { container: "accent", icon: "on-accent" },
    error: { container: "error", icon: "surface", outline: "error" }
  },
  minTouchTarget: 24,
  anatomy: [
    { name: "Container", part: "container", side: "left", ring: true },
    { name: "Icon", part: "icon", side: "top" }
  ],
  measurements: [
    { name: "Container", size: "height", from: "container.left", to: "container.right", side: "top" },
    { name: "Height", size: "height", from: "container.top", to: "container.bottom", side: "left" },
    { name: "Touch target", size: "minTouchTarget", from: "target.left", to: "target.right", side: "bottom" },
    { name: "Corner radius", size: "radius", part: "container", style: "border-top-left-radius" }
  ],
  states: {
    enabled: "Default appearance",
    hovered: "Container 6 % darker",
    focused: "Focus ring of 2 px in accent, for keyboard focus only",
    pressed: "Container 12 % darker",
    disabled: "The whole component at 45 % opacity"
  }
};

// components/values/checkbox/behavior.ts
class CheckboxBehavior extends ToggleBehavior {
  constructor(react) {
    super({ checked: false, disabled: false, indeterminate: false, required: false, touched: false, error: null }, react);
  }
  configure(patch) {
    super.configure(patch);
    this.validate();
  }
  commit() {
    this.state.touched = true;
    this.validate();
  }
  reset(checked) {
    super.reset(checked);
    this.state.indeterminate = false;
    this.state.touched = false;
    this.validate();
  }
  get problem() {
    return this.state.required && !this.state.checked ? { code: "required" } : null;
  }
  toggled() {
    this.state.indeterminate = false;
    this.commit();
  }
  validate() {
    this.state.error = this.state.touched && !this.state.disabled ? this.problem : null;
  }
}

// components/values/checkbox/element.ts
class CheckboxElement extends ToggleElement {
  static properties = {
    indeterminate: { type: Boolean },
    required: { type: Boolean }
  };
  behavior = new CheckboxBehavior((reaction) => this.react(reaction));
  texts = new Texts(this);
  constructor() {
    super("checkbox");
    this.indeterminate = false;
    this.required = false;
    this.addEventListener("blur", () => {
      this.behavior.commit();
      this.requestUpdate();
    });
  }
  push() {
    this.behavior.configure({
      checked: this.checked,
      disabled: this.disabled,
      indeterminate: this.indeterminate,
      required: this.required
    });
  }
  pull() {
    super.pull();
    this.indeterminate = this.behavior.state.indeterminate;
  }
  updated() {
    super.updated();
    if (this.indeterminate)
      this.internals.ariaChecked = "mixed";
    this.internals.ariaRequired = String(this.required);
    this.internals.ariaInvalid = String(!!this.behavior.state.error);
  }
  formState() {
    super.formState();
    this.validate(this.disabled ? "" : this.texts.problem(this.behavior.problem), null, { valueMissing: true });
  }
}

// components/values/checkbox/renderers/compact.ts
var d = design_compact_default.sizes.default;
var { unselected, selected, error } = design_compact_default.variants;

class H5Checkbox2 extends CheckboxElement {
  render() {
    const on = this.checked || this.indeterminate;
    return b`<span part="container" class="${on ? "on" : ""} ${this.behavior.state.error ? "error" : ""}">
      <span part="target"></span>
      <svg part="icon" viewBox="0 0 16 16" aria-hidden="true"><path d=${this.indeterminate ? "M4 8h8" : "M3.5 8.5l3 3 6-6.5"}></path></svg>
    </span>`;
  }
  static styles = [i3`
    :host { display: inline-flex; flex: none; vertical-align: middle; cursor: pointer; outline: none; -webkit-tap-highlight-color: transparent; }
    [part="container"] { position: relative; box-sizing: border-box; width: ${px(d.height)}; height: ${px(d.height)}; border-radius: ${px(d.radius)};
      background: ${color(unselected.container)}; box-shadow: inset 0 0 0 ${px(d.outline)} ${color(unselected.outline)}; }
    [part="target"] { position: absolute; top: 50%; left: 50%; width: ${px(design_compact_default.minTouchTarget)}; height: ${px(design_compact_default.minTouchTarget)}; transform: translate(-50%, -50%); }
    [part="icon"] { position: absolute; inset: 0; width: ${px(d.icon)}; height: ${px(d.icon)}; fill: none; stroke: ${color(selected.icon)}; stroke-width: 2;
      visibility: hidden; pointer-events: none; }
    .on[part="container"] { background: ${color(selected.container)}; box-shadow: none; }
    .on [part="icon"] { visibility: visible; }
    .error[part="container"] { box-shadow: inset 0 0 0 ${px(d.outline)} ${color(error.outline)}; }
    .error.on[part="container"] { background: ${color(error.container)}; }
    .error [part="icon"] { stroke: ${color(error.icon)}; }
    :host(:hover) [part="container"] { filter: brightness(.94); }
    :host(:active) [part="container"] { filter: brightness(.88); }
    :host(:focus-visible) [part="container"] { ${focusRing} }
    :host([disabled]) { cursor: default; opacity: .45; }
    :host([disabled]) [part="container"] { filter: none; }
    @media (forced-colors: active) {
      [part="container"] { border: 1px solid; }
      [part="icon"] { inset: -1px; stroke: CanvasText; }
    }
  `];
}
customElements.define("h5-checkbox", H5Checkbox2);
export { H5Checkbox2 };
