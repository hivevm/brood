import {
  r2,
  i3,
  b,
  A,
  px,
  color,
  font,
  focusRing
} from "./jpbq8dsq.js";
import {
  ControlElement
} from "./3n1cw6xd.js";
import {
  SliderBehavior
} from "./9gm740w9.js";
// components/values/slider/spec/design.compact.json
var design_compact_default = {
  sizes: { default: { height: 24, track: 4, handle: 16, handleWidth: 16, gap: 0, valueHeight: 24, valuePadding: 8, valueGap: 4, fontSize: 12 } },
  variants: {
    slider: { active: "accent", inactive: "track", handle: "accent", value: "on-surface", valueText: "surface" }
  },
  minTouchTarget: 24,
  anatomy: [
    { name: "Active track", part: "active", side: "bottom", at: 0.3 },
    { name: "Handle", part: "handle", side: "top", variants: ["slider"] },
    { name: "Inactive track", part: "track", side: "bottom", at: 0.6 },
    { name: "Value", part: "value", side: "top", variants: ["with value"] }
  ],
  measurements: [
    { name: "Track height", size: "track", from: "track.top", to: "track.bottom", side: "right" },
    { name: "Handle height", size: "handle", from: "handle.top", to: "handle.bottom", side: "left" },
    { name: "Handle width", size: "handleWidth", from: "handle.left", to: "handle.right", side: "bottom" },
    { name: "Target height", size: "height", from: "slider.top", to: "slider.bottom", side: "left" },
    { name: "Value, height", size: "valueHeight", from: "value.top", to: "value.bottom", side: "right", variants: ["with value"] },
    { name: "Gap to value", size: "valueGap", from: "value.bottom", to: "handle.top", side: "right", zone: true, across: "value", variants: ["with value"] },
    { name: "Value, font size", size: "fontSize", part: "value", style: "font-size", variants: ["with value"] }
  ],
  states: {
    enabled: "Default appearance",
    focused: "Focus ring of 2 px in accent on the handle, for keyboard focus only, and the value above it",
    pressed: "The value appears above the handle",
    disabled: "The whole component at 45 % opacity"
  }
};

// components/values/slider/element.ts
class SliderElement extends ControlElement {
  static properties = {
    label: {},
    value: { type: Number },
    min: { type: Number },
    max: { type: Number },
    step: { type: Number },
    unit: {}
  };
  behavior = new SliderBehavior((reaction) => {
    this.value = this.behavior.state.value;
    this.requestUpdate();
    this.emit(reaction);
  });
  constructor() {
    super();
    this.label = "";
    this.value = 0;
    this.min = 0;
    this.max = 100;
    this.step = 1;
    this.unit = "";
  }
  willUpdate() {
    const { value, min, max, step, disabled } = this, s = this.behavior.state;
    if (s.value !== value || s.min !== min || s.max !== max || s.step !== step || s.disabled !== disabled)
      this.behavior.configure({ value, min, max, step, disabled });
  }
  formState() {
    this.submit(String(this.value));
  }
  formResetCallback() {
    this.behavior.reset(Number(this.getAttribute("value") ?? this.min));
  }
  ariaTargets() {
    return [{ control: this.renderRoot.querySelector("input"), named: !!this.label }];
  }
  render() {
    const { value, min, max, step } = this.behavior.state, { fraction } = this.behavior;
    const text = `${value}${this.unit}`;
    return b`<div part="slider" style="--at: ${fraction}">
      <input part="input" type="range" .min=${String(min)} .max=${String(max)} .step=${step > 0 ? String(step) : "any"} .value=${String(value)} ?disabled=${this.disabled}
        aria-label=${this.label || A} aria-valuetext=${this.unit ? text : A}
        @input=${(e) => {
      e.stopPropagation();
      this.behavior.input(e.target.valueAsNumber);
    }}
        @change=${(e) => {
      e.stopPropagation();
      this.behavior.commit();
    }}>
      <div part="active"></div><div part="track"></div>
      <div part="handle"></div>
      <div part="value" aria-hidden="true">${text}</div>
    </div>`;
  }
}

// components/values/slider/frame.ts
var sliderFrame = (d) => i3`
  :host { display: inline-block; width: 260px; max-width: 100%; vertical-align: middle; }
  [part="slider"] { --x: calc(var(--at) * (100% - ${px(d.handleWidth)})); position: relative; height: ${px(d.height)}; }
  [part="active"], [part="track"], [part="handle"] { position: absolute; top: 50%; transform: translateY(-50%); }
  [part="active"], [part="track"] { height: ${px(d.track)}; border-radius: ${px(d.track / 2)}; }
  [part="active"] { left: 0; width: max(0px, var(--x) - ${px(d.gap)}); }
  [part="track"] { left: calc(var(--x) + ${px(d.handleWidth + d.gap)}); right: 0; }
  [part="handle"] { left: var(--x); width: ${px(d.handleWidth)}; height: ${px(d.handle)}; border-radius: ${px(d.handleWidth / 2)}; }
  [part="value"] {
    display: none; position: absolute; z-index: 1; left: calc(var(--x) + ${px(d.handleWidth / 2)}); bottom: calc(50% + ${px(d.handle / 2 + d.valueGap)}); transform: translateX(-50%);
    box-sizing: border-box; height: ${px(d.valueHeight)}; padding: 0 ${px(d.valuePadding)}; border-radius: ${px(d.valueHeight / 2)};
    font-size: ${px(d.fontSize)}; line-height: ${px(d.valueHeight)}; font-weight: 500; font-variant-numeric: tabular-nums; white-space: pre; pointer-events: none;
  }
  :is([part="input"]:active, [part="input"]:focus-visible) ~ [part="value"] { display: block; }

  /* Above everything else, invisible. Its handle is as wide as the drawn one, so that both are always in the same place. */
  [part="input"] { appearance: none; position: absolute; z-index: 1; inset: 0; width: 100%; height: 100%; margin: 0; opacity: 0; cursor: pointer; }
  ${r2(["-webkit-slider-thumb", "-moz-range-thumb"].map((thumb) => `[part="input"]::${thumb} { appearance: none; box-sizing: border-box; width: ${d.handleWidth}px; height: ${d.height}px; border: 0; border-radius: 0; }`).join(`
`))}
  :host([disabled]) [part="input"] { cursor: default; }
  @media (forced-colors: active) {
    [part="active"] { background: Highlight !important; }
    [part="track"] { box-sizing: border-box; border: 1px solid CanvasText; }
    [part="handle"] { background: CanvasText !important; }
    [part="value"] { outline: 1px solid CanvasText; }
    /* Disabled: the system color for it, as the colors of the design are replaced there. */
    :host([disabled]) :is([part="active"], [part="handle"]) { background: GrayText !important; }
    :host([disabled]) [part="track"] { border-color: GrayText; }
  }
`;

// components/values/slider/renderers/compact.ts
var d = design_compact_default.sizes.default;
var { slider } = design_compact_default.variants;

class H5Slider2 extends SliderElement {
  static styles = [sliderFrame(d), i3`
    :host { width: 220px; font-family: ${font}; }
    [part="active"] { background: ${color(slider.active)}; border-top-right-radius: 0; border-bottom-right-radius: 0; }
    [part="track"] { background: ${color(slider.inactive)}; border-top-left-radius: 0; border-bottom-left-radius: 0; }
    [part="handle"] { background: ${color(slider.handle)}; }
    [part="input"]:focus-visible ~ [part="handle"] { ${focusRing} }
    [part="value"] { border-radius: ${px(6)}; background: ${color(slider.value)}; color: ${color(slider.valueText)}; }
    :host([disabled]) { opacity: .45; }
  `];
}
customElements.define("h5-slider", H5Slider2);
export { H5Slider2 };
