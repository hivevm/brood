import {
  i3,
  b,
  w,
  A,
  FacetElement,
  px,
  color
} from "./jpbq8dsq.js";
// components/values/progress/spec/design.compact.json
var design_compact_default = {
  sizes: { default: { thickness: 4, gap: 0, diameter: 20, circleThickness: 2 } },
  variants: {
    linear: { active: "accent", track: "fill" },
    circular: { active: "accent", track: "fill" }
  },
  anatomy: [
    { name: "Active indicator", part: "active", side: "left", ring: true, variants: ["linear"] },
    { name: "Track", part: "track", side: "right", ring: true, variants: ["linear"] },
    { name: "Circle: active indicator and track", part: "circle", side: "left", ring: true, variants: ["circular"] }
  ],
  measurements: [
    { name: "Thickness", size: "thickness", from: "active.top", to: "active.bottom", side: "left", variants: ["linear"] },
    { name: "Diameter", size: "diameter", from: "circle.left", to: "circle.right", side: "top", variants: ["circular"] },
    { name: "Thickness of the circle", size: "circleThickness", part: "active", style: "stroke-width", variants: ["circular"] }
  ],
  states: {
    enabled: "Default appearance. Without a value, the active indicator moves. With reduced motion it fades in and out instead"
  }
};

// components/values/progress/behavior.ts
class ProgressBehavior {
  state = { value: null, max: 100 };
  configure(patch) {
    Object.assign(this.state, patch);
  }
  get fraction() {
    const { value, max } = this.state;
    if (value === null || !Number.isFinite(value) || !(max > 0))
      return null;
    return Math.max(0, Math.min(1, value / max));
  }
}

// components/values/progress/element.ts
class ProgressElement extends FacetElement {
  circle;
  static properties = {
    variant: { reflect: true },
    value: { type: Number },
    max: { type: Number }
  };
  behavior = new ProgressBehavior;
  constructor(circle) {
    super();
    this.circle = circle;
    this.variant = "linear";
    this.value = null;
    this.max = 100;
    this.internals.role = "progressbar";
    this.internals.ariaValueMin = "0";
    this.internals.ariaValueMax = "100";
  }
  willUpdate() {
    this.behavior.configure({ value: this.value ?? null, max: this.max });
  }
  updated() {
    super.updated();
    const { fraction } = this.behavior;
    this.internals.ariaValueNow = fraction === null ? null : String(Math.round(fraction * 100));
  }
  render() {
    const { fraction } = this.behavior;
    const state = fraction === null ? "indeterminate" : fraction === 0 ? "empty" : fraction === 1 ? "complete" : "";
    return this.variant === "circular" ? this.round(fraction, state) : b`<div part="bar" class=${state}>
      <div part="active" style="flex-grow: ${fraction ?? 1}"></div>
      <div part="track" style="flex-grow: ${1 - (fraction ?? 0)}"></div></div>`;
  }
  round(fraction, state) {
    const { diameter, circleThickness: width, gap } = this.circle;
    const center = diameter / 2, r = (diameter - width) / 2;
    const space = gap ? (gap + width) / (2 * Math.PI * r) * 100 : 0;
    const done = (fraction ?? 0.25) * 100;
    const line = (part, from, length) => length > 0 ? w`<circle part=${part} cx=${center} cy=${center} r=${r} fill="none"
      stroke-width=${width} stroke-linecap="round" pathLength="100" stroke-dasharray="${length} 100" stroke-dashoffset=${-from}></circle>` : A;
    return b`<svg part="circle" class=${state} viewBox="0 0 ${diameter} ${diameter}" aria-hidden="true">
      ${space && done ? line("track", done + space, 100 - done - 2 * space) : line("track", 0, 100)}
      ${line("active", 0, done === 100 ? 100 : done)}</svg>`;
  }
}

// components/values/progress/frame.ts
var progressFrame = (d) => i3`
  :host { display: block; min-width: 40px; }
  :host([variant="circular"]) { display: inline-block; min-width: 0; vertical-align: middle; }
  [part="bar"] { position: relative; display: flex; gap: ${px(d.gap)}; height: ${px(d.thickness)}; border-radius: ${px(d.thickness / 2)}; overflow: hidden; }
  [part="active"], [part="track"] { flex: 0 1 0; min-width: 0; border-radius: ${px(d.thickness / 2)}; }
  .empty [part="active"], .complete [part="track"] { display: none; }
  [part="circle"] { display: block; width: ${px(d.diameter)}; height: ${px(d.diameter)}; transform: rotate(-90deg); }
  @media (prefers-reduced-motion: no-preference) {
    [part="bar"]:not(.indeterminate) > * { transition: flex-grow .2s; }
    circle { transition: stroke-dasharray .2s, stroke-dashoffset .2s; }
  }

  /* Without a value: a part of the line moves over the whole track. */
  .indeterminate [part="track"] { position: absolute; inset: 0; }
  .indeterminate > div[part="active"] { position: relative; z-index: 1; flex: none; width: 40%; animation: slide 1.6s ease-in-out infinite; }
  svg.indeterminate { animation: turn 1.2s linear infinite; }
  @keyframes slide { from { translate: -100%; } to { translate: 250%; } }
  @keyframes turn { to { transform: rotate(270deg); } }
  @keyframes fade { 50% { opacity: .3; } }
  @media (prefers-reduced-motion: reduce) {
    .indeterminate > div[part="active"] { width: 100%; animation: fade 2s ease-in-out infinite; }
    svg.indeterminate { animation: none; }
    svg.indeterminate [part="active"] { animation: fade 2s ease-in-out infinite; }
  }
  @media (forced-colors: active) {
    [part="bar"] { outline: 1px solid CanvasText; outline-offset: -1px; }
    div[part="active"] { background: Highlight !important; }
    circle[part="active"] { stroke: Highlight !important; }
  }
`;

// components/values/progress/renderers/compact.ts
var d = design_compact_default.sizes.default;
var { linear, circular } = design_compact_default.variants;

class H5Progress2 extends ProgressElement {
  constructor() {
    super(d);
  }
  static styles = [progressFrame(d), i3`
    /* Without a gap, the track goes on below the round end of the active indicator. */
    [part="bar"] { background: ${color(linear.track)}; }
    div[part="active"] { background: ${color(linear.active)}; }
    circle[part="active"] { stroke: ${color(circular.active)}; }
    circle[part="track"] { stroke: ${color(circular.track)}; }
  `];
}
customElements.define("h5-progress", H5Progress2);
export { H5Progress2 };
