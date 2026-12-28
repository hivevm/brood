import {
  r2,
  i3,
  b,
  A,
  FacetElement,
  px,
  color,
  font
} from "./jpbq8dsq.js";
// components/others/tag/spec/design.compact.json
var design_compact_default = {
  sizes: { default: { height: 20, padding: 8, dot: 6, gap: 6, fontSize: 12, border: 0 } },
  variants: {
    plain: { container: "fill", text: "on-surface" },
    neutral: { container: "fill", text: "on-surface", dot: "on-surface-muted" },
    accent: { container: "fill", text: "on-surface", dot: "accent" },
    success: { container: "fill", text: "on-surface", dot: "success" },
    warning: { container: "fill", text: "on-surface", dot: "warning" },
    error: { container: "fill", text: "on-surface", dot: "error" }
  },
  anatomy: [
    { name: "Container", part: "tag", side: "top", ring: true },
    { name: "Dot", part: "dot", side: "left" },
    { name: "Label", part: "label", side: "bottom" }
  ],
  measurements: [
    { name: "Height", size: "height", from: "tag.top", to: "tag.bottom", side: "left" },
    { name: "Left padding", size: "padding", from: "tag.left", to: "dot.left", side: "top", zone: true, variants: ["neutral"] },
    { name: "Diameter of the dot", size: "dot", from: "dot.left", to: "dot.right", side: "bottom", variants: ["neutral"] },
    { name: "Gap", size: "gap", from: "dot.right", to: "label.left", side: "top", zone: true, variants: ["neutral"] },
    { name: "Right padding", size: "padding", from: "label.right", to: "tag.right", side: "top", zone: true },
    { name: "Font size", size: "fontSize", part: "label", style: "font-size" }
  ],
  states: {
    enabled: "A label on the fill, fully rounded, as the status pills of a workspace. A tone adds a dot of its role. An active tag has a pulsing ring around its dot, without motion a ring that stays"
  }
};

// components/others/tag/behavior.ts
var TAG_TONES = ["neutral", "accent", "success", "warning", "error"];

class TagBehavior {
  state = { tone: null, active: false };
  configure({ tone, active }) {
    this.state.tone = TAG_TONES.includes(tone ?? "") ? tone : null;
    this.state.active = active;
  }
  get variant() {
    return this.state.tone ?? "plain";
  }
  get dot() {
    return this.state.tone !== null;
  }
  get pulsing() {
    return this.dot && this.state.active;
  }
}

// components/others/tag/element.ts
class TagElement extends FacetElement {
  static properties = {
    tone: { reflect: true },
    active: { type: Boolean, reflect: true },
    label: {}
  };
  behavior = new TagBehavior;
  constructor() {
    super();
    this.tone = null;
    this.active = false;
    this.label = "";
  }
  willUpdate() {
    this.behavior.configure({ tone: this.tone, active: this.active });
  }
  render() {
    const { variant, dot, pulsing } = this.behavior;
    return b`<span part="tag ${variant}">${dot ? b`<span part="dot${pulsing ? " active" : ""}" aria-hidden="true"></span>` : A}<span
      part="label" aria-hidden=${this.label ? "true" : A}><slot></slot></span>${this.label ? b`<span class="read">${this.label}</span>` : A}</span>`;
  }
}

// components/others/tag/frame.ts
var tagFrame = (d, variants, color) => [i3`
  :host { display: inline-flex; vertical-align: middle; max-width: 100%; }
  :host([hidden]) { display: none; }
  [part~="tag"] {
    display: inline-flex; align-items: center; gap: ${px(d.gap)}; box-sizing: border-box; max-width: 100%;
    height: ${px(d.height)}; padding: 0 ${px(d.padding)}; border: ${px(d.border)} solid transparent; border-radius: ${px(d.height / 2)};
    font-size: ${px(d.fontSize)}; line-height: 1; white-space: nowrap;
  }
  [part~="label"] { overflow: hidden; text-overflow: ellipsis; }
  [part~="dot"] { position: relative; flex: none; width: ${px(d.dot)}; height: ${px(d.dot)}; border-radius: 50%; background: currentColor; }
  [part~="active"]::after {
    content: ""; position: absolute; inset: 0; border-radius: 50%; background: inherit; animation: pulse 1.6s ease-out infinite;
  }
  @keyframes pulse { from { transform: scale(1); opacity: 0.6; } to { transform: scale(2.5); opacity: 0; } }
  @media (prefers-reduced-motion: reduce) { [part~="active"]::after { animation: none; transform: scale(1.75); opacity: 0.35; } }
  .read { position: absolute; width: 1px; height: 1px; overflow: hidden; clip-path: inset(50%); white-space: nowrap; }
  @media (forced-colors: active) {
    [part~="tag"] { border-color: CanvasText; }
    [part~="dot"] { background: CanvasText !important; }
  }
`, ...Object.entries(variants).map(([name, v]) => i3`
  [part~="${r2(name)}"] { background: ${color(v.container)}; color: ${color(v.text)};${v.border ? i3` border-color: ${color(v.border)};` : i3``} }
  ${v.dot ? i3`[part~="${r2(name)}"] [part~="dot"] { background: ${color(v.dot)}; }` : i3``}
`)];

// components/others/tag/renderers/compact.ts
class H5Tag2 extends TagElement {
  static styles = [...tagFrame(design_compact_default.sizes.default, design_compact_default.variants, color), i3`
    [part~="tag"] { font-family: ${font}; font-weight: 500; }
  `];
}
customElements.define("h5-tag", H5Tag2);
export { H5Tag2 };
