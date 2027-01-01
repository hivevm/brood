import {
  install,
  b,
  A,
  sliderHeadless,
  compact
} from "./qe1tmd43.js";
import {
  ControlElement
} from "./p6233tyh.js";
import {
  SliderBehavior
} from "./9gm740w9.js";

// components/values/slider/element.ts
class SliderElement extends ControlElement {
  static component = "slider";
  static styles = sliderHeadless;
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

// components/values/slider/tag.ts
class H5Slider2 extends SliderElement {
}
customElements.define("h5-slider", H5Slider2);

// dist/browser/facet-compact-0.2.0.entries/slider.ts
install(compact);

export { H5Slider2 };
