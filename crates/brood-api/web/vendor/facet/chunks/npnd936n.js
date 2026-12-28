import {
  r2,
  i3,
  b,
  i4,
  px,
  color,
  tint,
  focusRing
} from "./jpbq8dsq.js";
import {
  ControlElement
} from "./3n1cw6xd.js";
import {
  ButtonBehavior
} from "./j8xmbtx5.js";
// components/actions/icon-button/spec/design.compact.json
var design_compact_default = {
  sizes: { default: { height: 28, padding: 6, icon: 16, radius: 6 } },
  variants: {
    standard: { icon: "on-surface-muted" },
    filled: { container: "accent-strong", icon: "on-accent" }
  },
  tones: { error: { standard: { icon: "error" }, filled: { container: "error-strong", icon: "on-error" } } },
  pressed: { standard: { container: "accent", icon: "on-accent" } },
  minTouchTarget: 24,
  anatomy: [
    { name: "Container", part: "container", side: "left", ring: true },
    { name: "Icon", part: "icon", side: "top" }
  ],
  measurements: [
    { name: "Height", size: "height", from: "container.top", to: "container.bottom", side: "left" },
    { name: "Left padding", size: "padding", from: "container.left", to: "icon.left", side: "top", zone: true },
    { name: "Icon", size: "icon", from: "icon.left", to: "icon.right", side: "top" },
    { name: "Right padding", size: "padding", from: "icon.right", to: "container.right", side: "top", zone: true },
    { name: "Width", size: "height", from: "container.left", to: "container.right", side: "bottom" },
    { name: "Corner radius", size: "radius", part: "container", style: "border-top-left-radius" }
  ],
  states: {
    enabled: "Default appearance. standard without a visible container; filled in accent-strong, for the one action of a view that is an icon alone. tonal and outlined look standard",
    hovered: "Container in the icon color at 10 %",
    focused: "Focus ring of 2 px in accent, for keyboard focus only",
    pressed: "Container in the icon color at 18 %",
    disabled: "The whole component at 45 % opacity",
    toned: 'tone="error": an action that destroys. standard with the icon in error, filled in error-strong. A toggle takes no tone',
    toggled: "With toggle and on: container in accent, icon in on-accent. Off: as standard, also when filled"
  }
};
// components/actions/icon-button/element.ts
class IconButtonElement extends ControlElement {
  static shadowRootOptions = i4.shadowRootOptions;
  static properties = {
    variant: { reflect: true },
    size: { reflect: true },
    type: {},
    tone: { reflect: true },
    toggle: { type: Boolean, reflect: true },
    pressed: { type: Boolean, reflect: true },
    hasPressedIcon: { state: true }
  };
  behavior = new ButtonBehavior((reaction) => {
    if (reaction === "change")
      this.changed();
    else if (reaction === "submit")
      this.internals.form?.requestSubmit();
    else
      this.internals.form?.reset();
  });
  constructor(variant) {
    super();
    this.variant = variant;
    this.size = "s";
    this.type = "button";
    this.tone = null;
    this.toggle = false;
    this.pressed = false;
    this.hasPressedIcon = false;
    this.internals.role = "button";
    this.addEventListener("click", (e) => {
      this.behavior.configure({ disabled: this.disabled, type: this.type, toggle: this.toggle, pressed: this.pressed });
      if (!this.behavior.activate()) {
        e.preventDefault();
        e.stopImmediatePropagation();
      }
    }, true);
    this.addEventListener("keydown", (e) => {
      if (e.key !== "Enter" && e.key !== " ")
        return;
      e.preventDefault();
      if (!e.repeat)
        this.click();
    });
  }
  changed() {
    this.pressed = this.behavior.state.pressed;
    const change = new Event("change", { bubbles: true, composed: true, cancelable: true });
    if (!this.dispatchEvent(change)) {
      this.behavior.revert();
      this.pressed = this.behavior.state.pressed;
    }
  }
  icon() {
    const swap = this.toggle && this.pressed && this.hasPressedIcon;
    return b`<slot ?hidden=${swap}></slot><slot name="pressed" ?hidden=${!swap} @slotchange=${this.onPressedIcon}></slot>`;
  }
  onPressedIcon(e) {
    this.hasPressedIcon = e.target.assignedElements().length > 0;
  }
  updated() {
    super.updated();
    this.tabIndex = this.disabled ? -1 : 0;
    this.internals.ariaDisabled = String(this.disabled);
    this.internals.ariaPressed = this.toggle ? String(this.pressed) : null;
  }
}

// components/actions/icon-button/renderers/compact.ts
var d = design_compact_default.sizes.default;
var on = design_compact_default.pressed.standard;
var filled = design_compact_default.variants.filled;
var error = design_compact_default.tones.error;
var solid = (host, v) => `
  :host(${host}) [part="container"] { background: ${color(v.container)}; color: ${color(v.icon)}; }
  :host(${host}:not([disabled]):hover) [part="container"] { background: ${tint(`var(--h5-compact-${v.container})`, 10)}; }
  :host(${host}:not([disabled]):active) [part="container"] { background: ${tint(`var(--h5-compact-${v.container})`, 18)}; }`;

class H5IconButton2 extends IconButtonElement {
  constructor() {
    super("standard");
  }
  render() {
    return b`<span part="container"><span part="icon">${this.icon()}</span></span>`;
  }
  static styles = [r2(solid('[variant="filled"]:not([toggle])', filled) + solid('[variant="filled"][tone="error"]:not([toggle])', error.filled) + `:host(:not([variant="filled"])[tone="error"]:not([toggle])) [part="container"] { color: ${color(error.standard.icon)}; }`), i3`
    :host { display: inline-flex; flex: none; vertical-align: middle; cursor: pointer; outline: none; -webkit-tap-highlight-color: transparent; }
    [part="container"] { display: flex; box-sizing: border-box; width: ${px(d.height)}; height: ${px(d.height)}; padding: ${px(d.padding)};
      border-radius: ${px(d.radius)}; color: ${color(design_compact_default.variants.standard.icon)}; }
    :host(:hover) [part="container"] { background: ${tint("transparent", 10)}; }
    :host(:active) [part="container"] { background: ${tint("transparent", 18)}; }
    :host(:focus-visible) [part="container"] { ${focusRing} }
    [part="icon"] { display: flex; width: ${px(d.icon)}; height: ${px(d.icon)}; }
    ::slotted(*) { width: 100%; height: 100%; fill: currentColor; pointer-events: none; }
    /* On: in the accent. Disabled, it keeps it at the opacity of the whole component, so that its state stays visible. */
    :host([toggle][pressed]) [part="container"] { background: ${color(on.container)}; color: ${color(on.icon)}; }
    :host([toggle][pressed]:not([disabled]):hover) [part="container"] { background: ${tint(`var(--h5-compact-${on.container})`, 10)}; }
    :host([toggle][pressed]:not([disabled]):active) [part="container"] { background: ${tint(`var(--h5-compact-${on.container})`, 18)}; }
    :host([disabled]) { cursor: default; opacity: .45; }
    :host([disabled]) [part="container"] { background: none; }
    @media (forced-colors: active) {
      :host([toggle][pressed]:not(:focus-visible)) [part="container"] { outline: 2px solid Highlight; outline-offset: -2px; }
    }
  `];
}
customElements.define("h5-icon-button", H5IconButton2);

export { H5IconButton2 };
