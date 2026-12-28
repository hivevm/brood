import {
  i3,
  b,
  A,
  FacetElement,
  px,
  color,
  font
} from "./jpbq8dsq.js";
// components/others/badge/spec/design.compact.json
var design_compact_default = {
  sizes: { default: { small: 6, height: 14, padding: 4, fontSize: 10, overlapX: 8, overlapY: 8 } },
  variants: {
    small: { container: "accent" },
    large: { container: "accent-strong", text: "on-accent" }
  },
  anatomy: [
    { name: "Container", part: "badge", side: "left", ring: true },
    { name: "Text", part: "badge", side: "bottom", variants: ["large"] }
  ],
  measurements: [
    { name: "Diameter", size: "small", from: "small.left", to: "small.right", side: "top", variants: ["small"] },
    { name: "Height", size: "height", from: "large.top", to: "large.bottom", side: "left", variants: ["large"] },
    { name: "Left padding", size: "padding", from: "large.left", to: "large.content.left", side: "top", zone: true, variants: ["large"] },
    { name: "Right padding", size: "padding", from: "large.content.right", to: "large.right", side: "top", zone: true, variants: ["large"] },
    { name: "Smallest width", size: "height", part: "large", style: "min-width", variants: ["large"] },
    { name: "Font size", size: "fontSize", part: "large", style: "font-size", variants: ["large"] }
  ],
  states: {
    enabled: "On an icon, a dot sits in the corner. A text covers 8 px of its width and height"
  }
};

// components/others/badge/behavior.ts
class BadgeBehavior {
  state = { value: null, max: 999 };
  configure(patch) {
    Object.assign(this.state, patch);
  }
  get size() {
    const { value } = this.state;
    return value === null ? "none" : value === "" ? "small" : "large";
  }
  get text() {
    const { value, max } = this.state;
    return value && Number(value) > max ? `${max}+` : value ?? "";
  }
}

// components/others/badge/element.ts
class BadgeElement extends FacetElement {
  static properties = {
    value: {},
    max: { type: Number },
    label: {},
    attached: { type: Boolean, state: true }
  };
  behavior = new BadgeBehavior;
  constructor() {
    super();
    this.value = null;
    this.max = 999;
    this.label = "";
    this.attached = false;
  }
  willUpdate() {
    this.behavior.configure({ value: this.value == null ? null : String(this.value), max: this.max });
  }
  render() {
    const { size, text } = this.behavior;
    return b`<slot @slotchange=${this.onSlot}></slot>${size === "none" ? A : b`<span part="badge ${size}" class=${this.attached ? "attached" : ""}
      role=${this.label ? "img" : A} aria-label=${this.label || A} aria-hidden=${!this.label && !text ? "true" : A}>${text}</span>`}`;
  }
  onSlot(e) {
    this.attached = e.target.assignedElements().length > 0;
  }
}

// components/others/badge/frame.ts
var badgeFrame = (d) => i3`
  :host { position: relative; display: inline-flex; vertical-align: middle; }
  ::slotted(svg) { width: 100%; height: 100%; fill: currentColor; }
  [part~="badge"] { flex: none; box-sizing: border-box; pointer-events: none; }
  [part~="small"] { width: ${px(d.small)}; height: ${px(d.small)}; border-radius: 50%; }
  [part~="large"] {
    min-width: ${px(d.height)}; height: ${px(d.height)}; padding: 0 ${px(d.padding)}; border-radius: ${px(d.height / 2)};
    font-size: ${px(d.fontSize)}; line-height: ${px(d.height)}; font-weight: 500; text-align: center; white-space: nowrap;
  }
  .attached { position: absolute; z-index: 1; }
  .attached[part~="small"] { top: 0; right: 0; }
  .attached[part~="large"] { left: calc(100% - ${px(d.overlapX)}); bottom: calc(100% - ${px(d.overlapY)}); }
  @media (forced-colors: active) {
    [part~="small"] { background: CanvasText !important; }
    [part~="large"] { outline: 1px solid CanvasText; }
  }
`;

// components/others/badge/renderers/compact.ts
var { small, large } = design_compact_default.variants;

class H5Badge2 extends BadgeElement {
  static styles = [badgeFrame(design_compact_default.sizes.default), i3`
    [part~="small"] { background: ${color(small.container)}; }
    [part~="large"] { background: ${color(large.container)}; color: ${color(large.text)}; font-family: ${font}; }
  `];
}
customElements.define("h5-badge", H5Badge2);
export { H5Badge2 };
