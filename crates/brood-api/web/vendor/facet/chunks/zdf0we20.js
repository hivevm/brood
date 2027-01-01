import {
  install,
  b,
  A,
  areaCheckboxHeadless,
  compact,
  same
} from "./qe1tmd43.js";
import {
  FieldElement
} from "./p6233tyh.js";
import {
  toggled
} from "./x3xp0sh1.js";
import {
  custom
} from "./vf8y3zjp.js";
import {
  readOptions,
  observeOptions
} from "./tptd837q.js";

// components/values/area-checkbox/behavior.ts
class AreaCheckboxBehavior {
  notify;
  state = { options: [], value: [], required: false, disabled: false, touched: false, customError: "", error: null };
  constructor(notify = () => {}) {
    this.notify = notify;
  }
  configure(patch) {
    if (patch.value)
      patch.value = [...new Set(patch.value)];
    this.update(patch);
  }
  checked(index) {
    const option = this.state.options[index];
    return !!option && this.state.value.includes(option.value);
  }
  get selected() {
    return this.state.options.flatMap((_, i) => this.checked(i) ? [i] : []);
  }
  toggle(index) {
    const option = this.state.options[index];
    if (this.state.disabled || !option || option.disabled)
      return;
    this.update({ value: toggled(this.state.options, this.state.value, option.value), touched: true });
    this.notify("input");
    this.notify("change");
  }
  commit() {
    if (!this.state.disabled)
      this.update({ touched: true });
  }
  reset(value) {
    this.update({ value: [...new Set(value)], touched: false });
  }
  get problem() {
    const { customError, required } = this.state;
    return custom(customError) ?? (required && !this.selected.length ? { code: "required" } : null);
  }
  update(patch) {
    Object.assign(this.state, patch);
    const { touched, customError, disabled } = this.state;
    this.state.error = !disabled && (touched || customError) ? this.problem : null;
    this.notify();
  }
}

// components/values/area-checkbox/element.ts
class AreaCheckboxElement extends FieldElement {
  static component = "area-checkbox";
  static styles = areaCheckboxHeadless;
  static defaults = { variant: "outlined" };
  static properties = {
    variant: { reflect: true },
    name: { reflect: true },
    value: { attribute: false }
  };
  behavior = new AreaCheckboxBehavior((reaction) => this.react(reaction));
  observer;
  started = false;
  constructor() {
    super();
    this.name = "";
    this.value = [];
    this.addEventListener("focusout", () => this.behavior.commit());
  }
  box() {
    return b`<span part="container"><span part="state"></span><svg part="icon" viewBox="0 0 24 24" aria-hidden="true">${this.designIcon("check")}</svg><span part="mark"></span></span>`;
  }
  connectedCallback() {
    super.connectedCallback();
    const read = () => {
      this.push();
      this.behavior.configure({ options: readOptions(this) });
    };
    this.observer = observeOptions(this, read);
    if (!this.started && !this.value.length)
      this.value = this.defaults();
    this.started = true;
    read();
  }
  disconnectedCallback() {
    super.disconnectedCallback();
    this.observer?.disconnect();
  }
  defaults() {
    return [...this.querySelectorAll("option")].filter((o) => o.defaultSelected).map((o) => o.value);
  }
  react(reaction) {
    if (!same(this.value, this.behavior.state.value))
      this.value = [...this.behavior.state.value];
    this.requestUpdate();
    this.emit(reaction);
  }
  push() {
    const s = this.behavior.state;
    const config = { required: this.required, disabled: this.disabled, customError: this.error };
    const changed = Object.keys(config).some((key) => s[key] !== config[key]);
    if (changed || !same(s.value, this.value))
      this.behavior.configure({ ...config, value: this.value });
  }
  willUpdate() {
    this.push();
  }
  formState() {
    this.submit(this.value);
    this.validate(this.disabled ? "" : this.texts.problem(this.behavior.problem), this.renderRoot.querySelector('[part="option"]'));
  }
  formResetCallback() {
    this.behavior.reset(this.defaults());
  }
  ariaTargets() {
    return [{ control: this.renderRoot.querySelector('[part="group"]'), named: !!this.label }];
  }
  render() {
    const { state } = this.behavior;
    return b`
      <div part="group" class=${state.error ? "error" : ""} role="group" aria-labelledby=${this.label ? "label" : A} aria-describedby="support">
        <span part="label" id="label" @mousedown=${this.onLabel}>${this.labelContent}</span>
        <div part="area">${state.options.map((option, i) => b`
          <button part="option" type="button" role="checkbox" aria-checked=${this.behavior.checked(i)} aria-invalid=${!!state.error}
            ?disabled=${this.disabled || option.disabled} @click=${() => this.toggle(i)} @keydown=${this.onKey}>
            ${this.box()}<span part="text">${option.label}</span>
          </button>`)}</div>
      </div>
      ${this.supportText(state.error, false)}`;
  }
  toggle(index) {
    this.push();
    this.behavior.toggle(index);
  }
  onLabel(e) {
    e.preventDefault();
    this.focus();
  }
  onKey(e) {
    if (e.key !== "Enter")
      return;
    e.preventDefault();
    this.internals.form?.requestSubmit();
  }
}

// components/values/area-checkbox/tag.ts
class H5AreaCheckbox2 extends AreaCheckboxElement {
}
customElements.define("h5-area-checkbox", H5AreaCheckbox2);

// dist/browser/facet-compact-0.2.0.entries/area-checkbox.ts
install(compact);

export { H5AreaCheckbox2 };
