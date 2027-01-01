import {
  install,
  b,
  A,
  areaRadioHeadless,
  compact
} from "./qe1tmd43.js";
import {
  ChoiceFieldElement
} from "./694dvwwh.js";
import {
  Texts
} from "./rcq8bmpf.js";
import {
  custom
} from "./vf8y3zjp.js";
import {
  ChoiceBehavior
} from "./2az4ps1t.js";

// components/values/area-radio/behavior.ts
class AreaRadioBehavior extends ChoiceBehavior {
  constructor(notify) {
    super({ options: [], value: "", disabled: false, required: false, touched: false, customError: "", error: null }, notify);
  }
  commit() {
    if (!this.state.disabled)
      this.configure({ touched: true });
  }
  reset(value) {
    this.configure({ value, touched: false });
  }
  get problem() {
    const { customError, required } = this.state;
    return custom(customError) ?? (required && this.selected < 0 ? { code: "required" } : null);
  }
  changed() {
    const { touched, customError, disabled } = this.state;
    this.state.error = !disabled && (touched || customError) ? this.problem : null;
  }
}

// components/values/area-radio/element.ts
class AreaRadioElement extends ChoiceFieldElement {
  static component = "area-radio";
  static styles = areaRadioHeadless;
  static defaults = { variant: "outlined" };
  static properties = {
    variant: { reflect: true },
    supporting: {},
    error: {},
    required: { type: Boolean }
  };
  behavior = new AreaRadioBehavior((reaction) => this.react(reaction));
  texts = new Texts(this);
  constructor() {
    super();
    this.supporting = "";
    this.error = "";
    this.required = false;
    this.addEventListener("focusout", () => this.behavior.commit());
  }
  circle() {
    return b`<span part="container"><span part="state"></span><span part="dot"></span></span>`;
  }
  config() {
    return { ...super.config(), required: this.required, customError: this.error };
  }
  formState() {
    super.formState();
    this.validate(this.disabled ? "" : this.texts.problem(this.behavior.problem), this.renderRoot.querySelector('[part="group"]'));
  }
  ariaTargets() {
    return [{ control: this.renderRoot.querySelector('[part="group"]'), named: !!this.label }];
  }
  render() {
    const { selected, entry, state } = this.behavior;
    const text = this.texts.problem(state.error) || this.supporting;
    return b`
      <div part="group" class=${state.error ? "error" : ""} role="radiogroup" aria-labelledby=${this.label ? "label" : A} aria-describedby="support"
        aria-required=${this.required} aria-invalid=${!!state.error} aria-disabled=${this.disabled}>
        <span part="label" id="label" @mousedown=${this.onLabel}>${this.label && this.required ? `${this.label} *` : this.label}</span>
        <div part="area">${state.options.map((option, i) => b`
          <button part="option" type="button" role="radio" aria-checked=${i === selected} tabindex=${i === entry ? 0 : -1}
            ?disabled=${this.disabled || option.disabled} @click=${() => this.choose(i)} @keydown=${(e) => this.onKey(e, i)}>
            ${this.circle()}<span part="text">${option.label}</span>
          </button>`)}</div>
      </div>
      <div part="support" id="support" class="${state.error ? "error" : ""} ${text ? "" : "empty"}" aria-live="polite">${text}</div>`;
  }
  onLabel(e) {
    e.preventDefault();
    this.focus();
  }
  onKey(e, index) {
    super.onKey(e, index);
    if (e.key !== "Enter")
      return;
    e.preventDefault();
    this.internals.form?.requestSubmit();
  }
}

// components/values/area-radio/tag.ts
class H5AreaRadio2 extends AreaRadioElement {
}
customElements.define("h5-area-radio", H5AreaRadio2);

// dist/browser/facet-compact-0.2.0.entries/area-radio.ts
install(compact);

export { H5AreaRadio2 };
