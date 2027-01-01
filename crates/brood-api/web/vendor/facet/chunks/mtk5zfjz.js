import {
  install,
  b,
  w,
  A,
  headlessProgressSize,
  progressHeadless,
  compact,
  FacetElement
} from "./qe1tmd43.js";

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
  static component = "progress";
  static styles = progressHeadless;
  static properties = {
    variant: { reflect: true },
    value: { type: Number },
    max: { type: Number }
  };
  behavior = new ProgressBehavior;
  constructor() {
    super();
    this.variant = "linear";
    this.value = null;
    this.max = 100;
    this.internals.role = "progressbar";
    this.internals.ariaValueMin = "0";
    this.internals.ariaValueMax = "100";
  }
  circle = { diameter: headlessProgressSize.diameter, width: headlessProgressSize.circleThickness, gap: headlessProgressSize.gap };
  connectedCallback() {
    super.connectedCallback();
    this.readCircle();
  }
  designAdopted() {
    this.readCircle();
  }
  readCircle() {
    if (!this.isConnected)
      return;
    const style = getComputedStyle(this);
    const size = (name, own) => {
      const given = Number.parseFloat(style.getPropertyValue(`--h5-progress-${name}`));
      return Number.isFinite(given) ? given : own;
    };
    const circle = {
      diameter: size("diameter", headlessProgressSize.diameter),
      width: size("circle-thickness", headlessProgressSize.circleThickness),
      gap: size("gap", headlessProgressSize.gap)
    };
    const { diameter, width, gap } = this.circle;
    if (circle.diameter !== diameter || circle.width !== width || circle.gap !== gap) {
      this.circle = circle;
      this.requestUpdate();
    }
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
    const { diameter, width, gap } = this.circle;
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

// components/values/progress/tag.ts
class H5Progress2 extends ProgressElement {
}
customElements.define("h5-progress", H5Progress2);

// dist/browser/facet-compact-0.2.0.entries/progress.ts
install(compact);

export { H5Progress2 };
