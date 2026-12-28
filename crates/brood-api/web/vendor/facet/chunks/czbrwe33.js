import {
  r2,
  i3,
  b,
  E,
  A,
  px,
  color,
  font,
  focusRing
} from "./jpbq8dsq.js";
import {
  t,
  e,
  i2,
  r,
  p
} from "./0k6mn498.js";
import {
  Texts
} from "./0te2d7wn.js";
import {
  ControlElement
} from "./3n1cw6xd.js";
import {
  fit
} from "./9gm740w9.js";
// components/values/range-slider/spec/design.compact.json
var design_compact_default = {
  sizes: { default: { height: 24, track: 4, handle: 16, handleWidth: 16, gap: 0, valueHeight: 24, valuePadding: 8, valueGap: 4, fontSize: 12 } },
  variants: {
    slider: { active: "accent", inactive: "track", handle: "accent", value: "on-surface", valueText: "surface" }
  },
  minTouchTarget: 24,
  anatomy: [
    { name: "Inactive track", part: "track", side: "bottom", at: 0.5 },
    { name: "Handle", part: "handle", side: "top", variants: ["slider"] },
    { name: "Active track", part: "active", side: "bottom", at: 0.5 },
    { name: "Value", part: "value", side: "top", variants: ["with value"] }
  ],
  measurements: [
    { name: "Track height", size: "track", from: "active.top", to: "active.bottom", side: "right" },
    { name: "Handle height", size: "handle", from: "handle.top", to: "handle.bottom", side: "left" },
    { name: "Handle width", size: "handleWidth", from: "handle.left", to: "handle.right", side: "bottom" },
    { name: "Target height", size: "height", from: "slider.top", to: "slider.bottom", side: "left" },
    { name: "Value, height", size: "valueHeight", from: "value.top", to: "value.bottom", side: "right", variants: ["with value"] },
    { name: "Gap to value", size: "valueGap", from: "value.bottom", to: "handle.top", side: "right", zone: true, across: "value", variants: ["with value"] },
    { name: "Value, font size", size: "fontSize", part: "value", style: "font-size", variants: ["with value"] }
  ],
  states: {
    enabled: "Default appearance",
    focused: "Focus ring of 2 px in accent on the handle, for keyboard focus only, and its value above it",
    pressed: "The value appears above the handle",
    disabled: "The whole component at 45 % opacity"
  }
};

// node_modules/lit-html/directives/live.js
var l = e(class extends i2 {
  constructor(r2) {
    if (super(r2), r2.type !== t.PROPERTY && r2.type !== t.ATTRIBUTE && r2.type !== t.BOOLEAN_ATTRIBUTE)
      throw Error("The `live` directive is not allowed on child or event bindings");
    if (!r(r2))
      throw Error("`live` bindings can only contain a single expression");
  }
  render(r) {
    return r;
  }
  update(i, [t2]) {
    if (t2 === E || t2 === A)
      return t2;
    const { element: o, name: l } = i;
    if (i.type === t.PROPERTY) {
      if (t2 === o[l])
        return E;
    } else if (i.type === t.BOOLEAN_ATTRIBUTE) {
      if (!!t2 === o.hasAttribute(l))
        return E;
    } else if (i.type === t.ATTRIBUTE && o.getAttribute(l) === t2 + "")
      return E;
    return p(i), t2;
  }
});
// components/values/range-slider/behavior.ts
class RangeSliderBehavior {
  notify;
  state = { start: 0, end: 100, min: 0, max: 100, step: 1, disabled: false };
  committed = { start: 0, end: 100 };
  constructor(notify = () => {}) {
    this.notify = notify;
  }
  configure(patch) {
    Object.assign(this.state, patch);
    const a = fit(this.state.start, this.state), b = fit(this.state.end, this.state);
    [this.state.start, this.state.end] = a <= b ? [a, b] : [b, a];
    this.committed = { start: this.state.start, end: this.state.end };
    this.notify();
  }
  input(handle, value) {
    const { start, end, disabled } = this.state;
    const next = Math.min(Math.max(fit(value, this.state), handle === "end" ? start : -Infinity), handle === "start" ? end : Infinity);
    if (disabled || next === this.state[handle])
      return;
    this.state[handle] = next;
    this.notify();
    this.notify("input");
  }
  commit() {
    const { start, end, disabled } = this.state;
    if (disabled || start === this.committed.start && end === this.committed.end)
      return;
    this.committed = { start, end };
    this.notify("change");
  }
  press(value) {
    const { start, end } = this.state, at = fit(value, this.state);
    const handle = at > end || at >= start && at - start > end - at ? "end" : "start";
    this.input(handle, at);
    this.commit();
    return handle;
  }
  reset(start, end) {
    this.configure({ start, end });
  }
  fraction(handle) {
    const { min, max } = this.state;
    return max > min ? (this.state[handle] - min) / (max - min) : 0;
  }
}

// components/values/range-slider/element.ts
class RangeSliderElement extends ControlElement {
  static properties = {
    label: {},
    start: { type: Number },
    end: { type: Number },
    min: { type: Number },
    max: { type: Number },
    step: { type: Number },
    unit: {}
  };
  texts = new Texts(this);
  behavior = new RangeSliderBehavior((reaction) => {
    this.start = this.behavior.state.start;
    this.end = this.behavior.state.end;
    this.requestUpdate();
    this.emit(reaction);
  });
  constructor() {
    super();
    this.label = "";
    this.start = 0;
    this.end = 100;
    this.min = 0;
    this.max = 100;
    this.step = 1;
    this.unit = "";
  }
  willUpdate() {
    const { start, end, min, max, step, disabled } = this, s = this.behavior.state;
    if (s.start !== start || s.end !== end || s.min !== min || s.max !== max || s.step !== step || s.disabled !== disabled) {
      this.behavior.configure({ start, end, min, max, step, disabled });
    }
  }
  formState() {
    this.submit([String(this.start), String(this.end)]);
  }
  formResetCallback() {
    const value = (name, fallback) => this.hasAttribute(name) ? Number(this.getAttribute(name)) : fallback;
    this.behavior.reset(value("start", this.min), value("end", this.max));
  }
  ariaTargets() {
    return [{ control: this.renderRoot.querySelector('[part="slider"]'), named: !!this.label }];
  }
  render() {
    const b2 = this.behavior, { start, end } = b2.state, m = this.texts.messages;
    const top = start === end && b2.fraction("start") > 0.5 ? "start" : "end";
    return b`<div part="slider" role="group" aria-label=${this.label || A}
      style="--from: ${b2.fraction("start")}; --to: ${b2.fraction("end")}" @pointerdown=${this.onTrack}>
      ${this.input("start", m.rangeStart(this.label), top)}${this.input("end", m.rangeEnd(this.label), top)}
      <div part="track start"></div><div part="active"></div><div part="track end"></div>
      <div part="handle start"></div><div part="handle end"></div>
      <div part="value start" aria-hidden="true">${start}${this.unit}</div>
      <div part="value end" aria-hidden="true">${end}${this.unit}</div>
    </div>`;
  }
  input(handle, name, top) {
    const { min, max, step } = this.behavior.state, value = this.behavior.state[handle];
    return b`<input part="input ${handle}" class=${handle === top ? "top" : ""} type="range" .min=${String(min)} .max=${String(max)}
      .step=${step > 0 ? String(step) : "any"} .value=${l(String(value))} ?disabled=${this.disabled}
      aria-label=${name} aria-valuetext=${this.unit ? `${value}${this.unit}` : A}
      @input=${(e) => {
      e.stopPropagation();
      this.behavior.input(handle, e.target.valueAsNumber);
      this.requestUpdate();
    }}
      @change=${(e) => {
      e.stopPropagation();
      this.behavior.commit();
    }}>`;
  }
  onTrack(e) {
    if (this.disabled || e.button !== 0 || e.target.matches("input"))
      return;
    const box = e.currentTarget.getBoundingClientRect();
    const handle = this.renderRoot.querySelector('[part~="handle"]').getBoundingClientRect().width;
    const fraction = Math.max(0, Math.min(1, (e.clientX - box.left - handle / 2) / Math.max(1, box.width - handle)));
    const { min, max } = this.behavior.state;
    const moved = this.behavior.press(min + fraction * (max - min));
    this.renderRoot.querySelector(`[part~="input"][part~="${moved}"]`).focus();
    e.preventDefault();
  }
}

// components/values/range-slider/frame.ts
var rangeSliderFrame = (d) => i3`
  :host { display: inline-block; width: 260px; max-width: 100%; vertical-align: middle; }
  [part="slider"] {
    --a: calc(var(--from) * (100% - ${px(d.handleWidth)})); --b: calc(var(--to) * (100% - ${px(d.handleWidth)}));
    position: relative; height: ${px(d.height)}; cursor: pointer;
  }
  [part~="track"], [part="active"], [part~="handle"] { position: absolute; top: 50%; transform: translateY(-50%); }
  [part~="track"], [part="active"] { height: ${px(d.track)}; border-radius: ${px(d.track / 2)}; }
  [part~="track"][part~="start"] { left: 0; width: max(0px, var(--a) - ${px(d.gap)}); }
  [part="active"] { left: calc(var(--a) + ${px(d.handleWidth + d.gap)}); width: max(0px, var(--b) - var(--a) - ${px(d.handleWidth + 2 * d.gap)}); }
  [part~="track"][part~="end"] { left: calc(var(--b) + ${px(d.handleWidth + d.gap)}); right: 0; }
  [part~="handle"] { width: ${px(d.handleWidth)}; height: ${px(d.handle)}; border-radius: ${px(d.handleWidth / 2)}; }
  [part~="handle"][part~="start"] { left: var(--a); }
  [part~="handle"][part~="end"] { left: var(--b); }
  [part~="value"] {
    display: none; position: absolute; z-index: 2; bottom: calc(50% + ${px(d.handle / 2 + d.valueGap)}); transform: translateX(-50%);
    box-sizing: border-box; height: ${px(d.valueHeight)}; padding: 0 ${px(d.valuePadding)}; border-radius: ${px(d.valueHeight / 2)};
    font-size: ${px(d.fontSize)}; line-height: ${px(d.valueHeight)}; font-weight: 500; font-variant-numeric: tabular-nums; white-space: pre; pointer-events: none;
  }
  [part~="value"][part~="start"] { left: calc(var(--a) + ${px(d.handleWidth / 2)}); }
  [part~="value"][part~="end"] { left: calc(var(--b) + ${px(d.handleWidth / 2)}); }
  [part~="input"][part~="start"]:is(:active, :focus-visible) ~ [part~="value"][part~="start"],
  [part~="input"][part~="end"]:is(:active, :focus-visible) ~ [part~="value"][part~="end"] { display: block; }

  /*
   * Above everything else, invisible, one above the other. Only their handles take the pointer, a press beside them goes to the track.
   * Each handle is as wide as the drawn one, so that both are always in the same place.
   */
  [part~="input"] { appearance: none; position: absolute; z-index: 1; inset: 0; width: 100%; height: 100%; margin: 0; opacity: 0; pointer-events: none; }
  [part~="input"].top { z-index: 2; }
  ${r2(["-webkit-slider-thumb", "-moz-range-thumb"].map((thumb) => `[part~="input"]::${thumb} { appearance: none; box-sizing: border-box; width: ${d.handleWidth}px; height: ${d.height}px; border: 0; border-radius: 0; pointer-events: auto; cursor: pointer; }`).join(`
`))}
  :host([disabled]) [part="slider"] { cursor: default; pointer-events: none; }
  @media (forced-colors: active) {
    [part="active"] { background: Highlight !important; }
    [part~="track"] { box-sizing: border-box; border: 1px solid CanvasText; }
    [part~="handle"] { background: CanvasText !important; }
    [part~="value"] { outline: 1px solid CanvasText; }
    /* Disabled: the system color for it, as the colors of the design are replaced there. */
    :host([disabled]) :is([part="active"], [part~="handle"]) { background: GrayText !important; }
    :host([disabled]) [part~="track"] { border-color: GrayText; }
  }
`;

// components/values/range-slider/renderers/compact.ts
var d = design_compact_default.sizes.default;
var { slider } = design_compact_default.variants;

class H5RangeSlider2 extends RangeSliderElement {
  static styles = [rangeSliderFrame(d), i3`
    :host { width: 220px; font-family: ${font}; }
    [part="active"] { background: ${color(slider.active)}; border-radius: 0; }
    [part~="track"] { background: ${color(slider.inactive)}; }
    [part~="track"][part~="start"] { border-top-right-radius: 0; border-bottom-right-radius: 0; }
    [part~="track"][part~="end"] { border-top-left-radius: 0; border-bottom-left-radius: 0; }
    [part~="handle"] { background: ${color(slider.handle)}; }
    [part~="input"][part~="start"]:focus-visible ~ [part~="handle"][part~="start"],
    [part~="input"][part~="end"]:focus-visible ~ [part~="handle"][part~="end"] { ${focusRing} }
    [part~="value"] { border-radius: ${px(6)}; background: ${color(slider.value)}; color: ${color(slider.valueText)}; }
    :host([disabled]) { opacity: .45; }
  `];
}
customElements.define("h5-range-slider", H5RangeSlider2);
export { H5RangeSlider2 };
