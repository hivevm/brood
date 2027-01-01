import {
  install,
  b,
  checkboxHeadless,
  compact
} from "./qe1tmd43.js";
import {
  Texts
} from "./rcq8bmpf.js";
import {
  ToggleElement
} from "./memnv8q3.js";
import {
  ToggleBehavior
} from "./ytv8s83n.js";

// components/values/checkbox/behavior.ts
class CheckboxBehavior extends ToggleBehavior {
  constructor(react) {
    super({ checked: false, disabled: false, indeterminate: false, required: false, touched: false, error: null }, react);
  }
  configure(patch) {
    super.configure(patch);
    this.validate();
  }
  commit() {
    this.state.touched = true;
    this.validate();
  }
  reset(checked) {
    super.reset(checked);
    this.state.indeterminate = false;
    this.state.touched = false;
    this.validate();
  }
  get problem() {
    return this.state.required && !this.state.checked ? { code: "required" } : null;
  }
  toggled() {
    this.state.indeterminate = false;
    this.commit();
  }
  validate() {
    this.state.error = this.state.touched && !this.state.disabled ? this.problem : null;
  }
}

// components/values/checkbox/element.ts
class CheckboxElement extends ToggleElement {
  static component = "checkbox";
  static styles = checkboxHeadless;
  static properties = {
    indeterminate: { type: Boolean },
    required: { type: Boolean }
  };
  behavior = new CheckboxBehavior((reaction) => this.react(reaction));
  texts = new Texts(this);
  constructor() {
    super("checkbox");
    this.indeterminate = false;
    this.required = false;
    this.addEventListener("blur", () => {
      this.behavior.commit();
      this.requestUpdate();
    });
  }
  push() {
    this.behavior.configure({
      checked: this.checked,
      disabled: this.disabled,
      indeterminate: this.indeterminate,
      required: this.required
    });
  }
  pull() {
    super.pull();
    this.indeterminate = this.behavior.state.indeterminate;
  }
  render() {
    const on = this.checked || this.indeterminate;
    return b`<div part="root" class="${on ? "on" : ""} ${this.indeterminate ? "indeterminate" : ""} ${this.behavior.state.error ? "error" : ""}"><span part="target"></span><span part="state"></span><span part="container"><svg part="icon" viewBox="0 0 24 24" aria-hidden="true">${this.designIcon(this.indeterminate ? "indeterminate" : "check")}</svg><span part="mark"></span></span></div>`;
  }
  updated() {
    super.updated();
    if (this.indeterminate)
      this.internals.ariaChecked = "mixed";
    this.internals.ariaRequired = String(this.required);
    this.internals.ariaInvalid = String(!!this.behavior.state.error);
  }
  formState() {
    super.formState();
    this.validate(this.disabled ? "" : this.texts.problem(this.behavior.problem), null, { valueMissing: true });
  }
}

// components/values/checkbox/tag.ts
class H5Checkbox2 extends CheckboxElement {
}
customElements.define("h5-checkbox", H5Checkbox2);

// dist/browser/facet-compact-0.2.0.entries/checkbox.ts
install(compact);

export { H5Checkbox2 };
