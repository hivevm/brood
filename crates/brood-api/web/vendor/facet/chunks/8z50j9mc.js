import {
  install,
  b,
  E,
  A,
  rangeSliderHeadless,
  compact
} from "./qe1tmd43.js";
import {
  t,
  e,
  i2,
  r,
  p
} from "./2gzwt4d7.js";
import {
  Texts
} from "./rcq8bmpf.js";
import {
  ControlElement
} from "./p6233tyh.js";
import {
  fit
} from "./9gm740w9.js";

// node_modules/.bun/lit-html@3.3.3/node_modules/lit-html/directives/live.js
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
  static component = "range-slider";
  static styles = rangeSliderHeadless;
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

// components/values/range-slider/tag.ts
class H5RangeSlider2 extends RangeSliderElement {
}
customElements.define("h5-range-slider", H5RangeSlider2);

// dist/browser/facet-compact-0.2.0.entries/range-slider.ts
install(compact);

export { H5RangeSlider2 };
