import {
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
  Texts
} from "./5vd1y75g.js";
import {
  ControlElement
} from "./7tark3p7.js";
import {
  tooltipLook
} from "./xv7k3pzr.js";
import {
  icons
} from "./pxrb93fj.js";
import {
  ToggleBehavior
} from "./ytv8s83n.js";
import {
  TooltipView
} from "./6gq3s85a.js";
// components/others/chip/spec/design.compact.json
var design_compact_default = {
  sizes: { default: { height: 24, padding: 8, iconPadding: 6, gap: 4, icon: 14, radius: 6, outline: 1, fontSize: 13 } },
  variants: {
    outlined: { outline: "outline-strong" }
  },
  colors: { label: "on-surface", icon: "on-surface-muted", selected: "fill", selectedLabel: "on-surface" },
  minTouchTarget: 24,
  anatomy: [
    { name: "Container", part: "container", side: "left", ring: true },
    { name: "Icon or check mark (optional)", part: "icon", side: "bottom" },
    { name: "Label text", part: "label", side: "top" },
    { name: "Remove button (optional)", part: "remove", side: "right" }
  ],
  measurements: [
    { name: "Height", size: "height", from: "container.top", to: "container.bottom", side: "left" },
    { name: "Left padding", size: "padding", from: "container.left", to: "label.left", side: "top", zone: true, variants: ["plain"] },
    { name: "Right padding", size: "padding", from: "label.right", to: "container.right", side: "top", zone: true, variants: ["plain"] },
    { name: "Left padding with an icon", size: "iconPadding", from: "container.left", to: "icon.left", side: "top", zone: true, variants: ["with icon and remove button"] },
    { name: "Icon", size: "icon", from: "icon.left", to: "icon.right", side: "top", variants: ["with icon and remove button"] },
    { name: "Gap to icon", size: "gap", from: "icon.right", to: "label.left", side: "top", zone: true, variants: ["with icon and remove button"] },
    { name: "Gap to remove button", size: "gap", from: "label.right", to: "remove.content.left", side: "top", zone: true, variants: ["with icon and remove button"] },
    { name: "Right padding with a remove button", size: "iconPadding", from: "remove.content.right", to: "container.right", side: "top", zone: true, variants: ["with icon and remove button"] },
    { name: "Corner radius", size: "radius", part: "container", style: "border-top-left-radius" },
    { name: "Font size", size: "fontSize", part: "label", style: "font-size" }
  ],
  states: {
    enabled: "Default appearance. Selected: filled, with a check mark",
    hovered: "6 % of the label color",
    focused: "Focus ring of 2 px in accent, for keyboard focus only",
    pressed: "12 % of the label color",
    disabled: "The whole component at 45 % opacity"
  }
};

// components/others/chip/behavior.ts
class ChipBehavior extends ToggleBehavior {
  notify;
  constructor(notify = () => {}) {
    super({ checked: false, disabled: false, selectable: false, removable: false }, notify);
    this.notify = notify;
  }
  get pressable() {
    return this.state.selectable || !this.state.removable;
  }
  press() {
    return this.state.selectable ? this.toggle() : !this.state.disabled;
  }
  remove() {
    if (this.state.removable && !this.state.disabled)
      this.notify("remove");
  }
}

// components/others/chip/element.ts
class ChipElement extends ControlElement {
  static properties = {
    variant: { reflect: true },
    selectable: { type: Boolean },
    selected: { type: Boolean, reflect: true },
    removable: { type: Boolean },
    value: {},
    hasIcon: { state: true }
  };
  heir;
  texts = new Texts(this);
  tooltip = new TooltipView(this);
  behavior = new ChipBehavior((reaction) => {
    this.selected = this.behavior.state.checked;
    this.emit(reaction);
  });
  constructor(variant) {
    super();
    this.variant = variant;
    this.selectable = false;
    this.selected = false;
    this.removable = false;
    this.value = "on";
    this.hasIcon = false;
    this.addEventListener("keydown", (e) => {
      if (e.key !== "Delete" && e.key !== "Backspace")
        return;
      this.push();
      this.onRemove(e);
    });
  }
  push() {
    const { selected: checked, disabled, selectable, removable } = this;
    this.behavior.configure({ checked, disabled, selectable, removable });
  }
  willUpdate() {
    this.push();
  }
  formState() {
    this.submit(this.selectable && this.selected ? this.value : null);
  }
  formResetCallback() {
    this.selected = this.initial;
  }
  initial = false;
  firstUpdated() {
    this.initial = this.selected;
  }
  disconnectedCallback() {
    super.disconnectedCallback();
    if (this.heir?.isConnected && document.activeElement === document.body)
      this.heir.focus();
    this.heir = undefined;
  }
  render() {
    const { pressable } = this.behavior, selected = this.selectable && this.selected, remove = this.texts.messages.remove(this.textContent.trim());
    const content = b`
      ${selected ? b`<svg part="icon" viewBox="0 0 24 24" aria-hidden="true">${this.icons.selected}</svg>` : A}
      <span part="icon" ?hidden=${selected || !this.hasIcon}><slot name="icon" @slotchange=${this.onIcon}></slot></span>
      <span part="label"><slot @slotchange=${() => this.requestUpdate()}></slot></span>`;
    return b`<div part="container" class="${selected ? "selected" : ""} ${selected || this.hasIcon ? "with-icon" : ""} ${this.removable ? "removable" : ""}">
      ${pressable ? b`<button part="action" type="button" ?disabled=${this.disabled} aria-pressed=${this.selectable ? String(selected) : A}
        @click=${this.onPress}>${content}</button>` : b`<span part="action">${content}</span>`}
      ${this.removable ? b`<button part="remove" type="button" ?disabled=${this.disabled} aria-label=${remove} data-tooltip=${remove} @click=${this.onRemove}>
        <svg viewBox="0 0 24 24" aria-hidden="true">${this.icons.remove}</svg></button>` : A}
    </div>${this.removable ? this.tooltip.render() : A}`;
  }
  onPress(e) {
    this.push();
    if (!this.behavior.press())
      e.stopPropagation();
  }
  onRemove(e) {
    e.stopPropagation();
    if (this.matches(":focus-within")) {
      const near = [this.nextElementSibling, this.previousElementSibling].find((el) => el?.localName === this.localName);
      this.heir = near;
    }
    this.behavior.remove();
  }
  onIcon(e) {
    this.hasIcon = e.target.assignedElements().length > 0;
  }
}

// components/others/chip/frame.ts
var chipFrame = (d) => i3`
  :host { display: inline-flex; max-width: 100%; vertical-align: middle; -webkit-tap-highlight-color: transparent; }
  [part="container"] { position: relative; display: flex; box-sizing: border-box; min-width: 0; height: ${px(d.height)}; border-radius: ${px(d.radius)}; }
  button { margin: 0; border: 0; background: transparent; color: inherit; font: inherit; cursor: pointer; }
  button:disabled { cursor: default; }
  [part="action"] {
    position: relative; display: flex; align-items: center; gap: ${px(d.gap)}; box-sizing: border-box; min-width: 0; padding: 0 ${px(d.padding)}; border-radius: inherit;
    font-size: ${px(d.fontSize)}; font-weight: 500;
  }
  .with-icon [part="action"] { padding-left: ${px(d.iconPadding)}; }
  .removable [part="action"] { padding-right: 0; }
  [part="icon"] { flex: none; display: flex; width: ${px(d.icon)}; height: ${px(d.icon)}; fill: currentColor; }
  [part="icon"][hidden] { display: none; }
  ::slotted(svg) { width: 100%; height: 100%; fill: currentColor; }
  [part="label"] { overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  [part="remove"] {
    position: relative; flex: none; display: flex; align-items: center; box-sizing: content-box; width: ${px(d.icon)}; padding: 0 ${px(d.iconPadding)} 0 ${px(d.gap)};
    border-radius: inherit; font-size: ${px(d.fontSize)};
  }
  [part="remove"] svg { width: 100%; fill: currentColor; }
  @media (forced-colors: active) {
    [part="container"] { outline: 1px solid ButtonText; outline-offset: -1px; }
    .selected { outline: 2px solid Highlight; outline-offset: -2px; }
  }
`;

// components/others/chip/renderers/compact.ts
var d = design_compact_default.sizes.default;
var { colors: c, variants: { outlined } } = design_compact_default;

class H5Chip2 extends ChipElement {
  icons = { selected: icons.check, remove: icons.close };
  constructor() {
    super("outlined");
  }
  static styles = [tooltipLook, chipFrame(d), i3`
    :host { font-family: ${font}; }
    [part="container"] { color: ${color(c.label)}; box-shadow: inset 0 0 0 ${px(d.outline)} ${color(outlined.outline)}; }
    [part="container"].selected { background: ${color(c.selected)}; color: ${color(c.selectedLabel)}; }
    [part="container"]:not(.selected) [part="icon"], [part="remove"] { color: ${color(c.icon)}; }
    button:not(:disabled):hover { background: ${tint("transparent", 6)}; }
    button:not(:disabled):active { background: ${tint("transparent", 12)}; }
    button:focus-visible { z-index: 1; ${focusRing} }
    [part="remove"]:focus-visible { outline-offset: -2px; }
    :host([disabled]) { opacity: .45; }
  `];
}
customElements.define("h5-chip", H5Chip2);

export { design_compact_default, H5Chip2 };
