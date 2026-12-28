import {
  r2,
  i3,
  b,
  A,
  px,
  color,
  tint,
  font,
  focusRing
} from "./jpbq8dsq.js";
import {
  ControlElement
} from "./7tark3p7.js";
import {
  ButtonBehavior
} from "./j8xmbtx5.js";
// components/actions/button/spec/design.compact.json
var design_compact_default = {
  sizes: { default: { height: 32, padding: 12, icon: 16, gap: 6, outline: 1, radius: 8, fontSize: 14, lineHeight: 20, fontWeight: 400 } },
  variants: {
    outlined: { container: "surface", label: "on-surface", outline: "outline" },
    filled: { container: "accent-strong", label: "on-accent" },
    tonal: { container: "on-surface", label: "surface" },
    text: { label: "on-surface" }
  },
  tones: {
    error: {
      outlined: { container: "surface", label: "error", outline: "error" },
      filled: { container: "error-strong", label: "on-error" },
      tonal: { container: "error-strong", label: "on-error" },
      text: { label: "error" }
    }
  },
  pressed: {
    outlined: { container: "accent-strong", label: "on-accent", outline: "accent" },
    filled: { container: "accent-strong", label: "on-accent", outline: "accent" },
    tonal: { container: "accent-strong", label: "on-accent", outline: "accent" },
    text: { container: "accent-strong", label: "on-accent", outline: "accent" }
  },
  minTouchTarget: 24,
  anatomy: [
    { name: "Container", part: "button", side: "left", ring: true },
    { name: "Icon (optional)", part: "icon", side: "top" },
    { name: "Label text", part: "label", side: "bottom" }
  ],
  measurements: [
    { name: "Height", size: "height", from: "button.top", to: "button.bottom", side: "left" },
    { name: "Left padding", size: "padding", from: "button.left", to: "icon|label.left", side: "top", zone: true },
    { name: "Gap", size: "gap", from: "icon.right", to: "label.left", side: "top", zone: true },
    { name: "Right padding", size: "padding", from: "label.right", to: "button.right", side: "top", zone: true },
    { name: "Icon", size: "icon", from: "icon.left", to: "icon.right", side: "top" },
    { name: "Corner radius", size: "radius", part: "button", style: "border-top-left-radius" },
    { name: "Font size", size: "fontSize", part: "button", style: "font-size" }
  ],
  states: {
    enabled: "Default appearance",
    hovered: "6 % of the label color mixed into the container",
    focused: "Focus ring of 2 px in accent, for keyboard focus only",
    pressed: "12 % of the label color mixed into the container",
    disabled: "The whole component at 45 % opacity",
    toggled: "With toggle, off: filled and tonal look outlined, as they look on otherwise. On: container in accent-strong with an outline in accent, which stands out from the page also in dark, label in on-accent",
    toned: 'tone="error": an action that destroys. filled and tonal in error-strong, outlined and text with the label in error, outlined with its outline in error. A toggle takes no tone'
  }
};

// components/actions/button/element.ts
class ButtonElement extends ControlElement {
  static properties = {
    variant: { reflect: true },
    size: { reflect: true },
    type: {},
    tone: { reflect: true },
    toggle: { type: Boolean, reflect: true },
    pressed: { type: Boolean, reflect: true },
    hasIcon: { state: true },
    accessibleLabel: { attribute: "aria-label" },
    popup: { attribute: "aria-haspopup" },
    expanded: { attribute: "aria-expanded" },
    description: { attribute: "aria-description" }
  };
  behavior = new ButtonBehavior((reaction) => {
    if (reaction === "change")
      this.changed();
    else if (reaction === "submit")
      this.internals.form?.requestSubmit();
    else if (reaction === "reset")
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
    this.hasIcon = false;
    this.addEventListener("click", (e) => {
      this.behavior.configure({ disabled: this.disabled, type: this.type, toggle: this.toggle, pressed: this.pressed });
      if (!this.behavior.activate()) {
        e.preventDefault();
        e.stopImmediatePropagation();
      }
    }, true);
  }
  changed() {
    this.pressed = this.behavior.state.pressed;
    const change = new Event("change", { bubbles: true, composed: true, cancelable: true });
    if (!this.dispatchEvent(change)) {
      this.behavior.revert();
      this.pressed = this.behavior.state.pressed;
    }
  }
  ariaTargets() {
    return [{ control: this.renderRoot.querySelector("button"), named: false }];
  }
  render() {
    return b`
      <button part="button" type="button" ?disabled=${this.disabled} aria-label=${this.accessibleLabel ?? A}
        aria-haspopup=${this.popup ?? A} aria-expanded=${this.expanded ?? A} aria-pressed=${this.toggle ? String(this.pressed) : A}
        aria-description=${this.description ?? A}>
        <span part="icon" ?hidden=${!this.hasIcon}><slot name="icon" @slotchange=${this.onIcon}></slot></span>
        <span part="label"><slot></slot></span>
      </button>`;
  }
  onIcon(e) {
    this.hasIcon = e.target.assignedElements().length > 0;
  }
}

// components/actions/button/renderers/compact.ts
var d = design_compact_default.sizes.default;
var { outlined } = design_compact_default.variants;
var look = (host, v) => `
  :host(${host}) button {
    --container: ${v.container ? color(v.container) : "transparent"};
    color: ${color(v.label)}; border-color: ${v.outline ? color(v.outline) : "transparent"};
  }`;
var variants = { ...design_compact_default.variants, elevated: outlined };
var tones = { ...design_compact_default.tones.error, elevated: design_compact_default.tones.error.outlined };
var pressed = { ...design_compact_default.pressed, elevated: design_compact_default.pressed.outlined };
var variantCss = Object.entries(variants).map(([name, v]) => look(`[variant="${name}"]`, v)).join("") + Object.entries(tones).map(([name, v]) => look(`[variant="${name}"][tone="error"]:not([toggle])`, v)).join("") + look(':is([variant="filled"], [variant="tonal"])[toggle]:not([pressed])', outlined) + Object.entries(pressed).map(([name, v]) => look(`[variant="${name}"][toggle][pressed]`, v)).join("");

class H5Button2 extends ButtonElement {
  constructor() {
    super("outlined");
  }
  static styles = [i3`
    :host { display: inline-block; vertical-align: middle; }
    button {
      display: inline-flex; align-items: center; justify-content: center; gap: ${px(d.gap)};
      box-sizing: border-box; height: ${px(d.height)}; margin: 0; padding: 0 ${px(d.padding - d.outline)};
      border: ${px(d.outline)} solid; border-radius: ${px(d.radius)}; background: var(--container);
      font-family: ${font}; font-size: ${px(d.fontSize)}; line-height: ${px(d.lineHeight)}; font-weight: ${d.fontWeight};
      white-space: nowrap; cursor: pointer;
    }
    button:hover { background: ${tint("var(--container)", 6)}; }
    button:active { background: ${tint("var(--container)", 12)}; }
    button:focus-visible { ${focusRing} }
    [part="icon"] { display: inline-flex; width: ${px(d.icon)}; height: ${px(d.icon)}; }
    [part="icon"][hidden] { display: none; }
    ::slotted([slot="icon"]) { width: 100%; height: 100%; fill: currentColor; pointer-events: none; }
    :host([disabled]) button { cursor: default; opacity: .45; background: var(--container); }
    @media (forced-colors: active) {
      :host([toggle][pressed]) button:not(:focus-visible) { outline: 2px solid Highlight; outline-offset: -2px; }
    }
  `, r2(variantCss)];
}
customElements.define("h5-button", H5Button2);

export { H5Button2 };
