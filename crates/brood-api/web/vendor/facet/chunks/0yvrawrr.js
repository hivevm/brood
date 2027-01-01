import {
  b,
  A,
  same
} from "./qe1tmd43.js";
import {
  FieldElement
} from "./p6233tyh.js";
import {
  optionList
} from "./3bmpadjx.js";
import {
  reveal
} from "./9nfy9hs1.js";
import {
  readOptions,
  observeOptions
} from "./tptd837q.js";

// components/shared/options-field-element.ts
class OptionsFieldElement extends FieldElement {
  static properties = {
    variant: { reflect: true },
    value: {},
    values: { attribute: false },
    multiple: { type: Boolean, reflect: true }
  };
  observer;
  started = false;
  static defaults = { variant: "outlined" };
  constructor() {
    super();
    this.value = "";
    this.values = [];
    this.multiple = false;
  }
  react(reaction) {
    const { value, values } = this.behavior.state;
    this.value = value;
    if (!same(this.values, values))
      this.values = [...values];
    this.requestUpdate();
    this.emit(reaction);
  }
  connectedCallback() {
    super.connectedCallback();
    const read = () => {
      this.push();
      this.behavior.configure({ options: readOptions(this) });
    };
    this.observer = observeOptions(this, read);
    if (!this.started && this.multiple && !this.value && !this.values.length)
      this.values = this.defaults();
    this.started = true;
    read();
  }
  disconnectedCallback() {
    super.disconnectedCallback();
    this.observer?.disconnect();
    this.behavior.close();
  }
  defaults() {
    const value = this.getAttribute("value");
    if (value || !this.multiple)
      return value ? [value] : [];
    return [...this.querySelectorAll("option")].filter((o) => o.defaultSelected).map((o) => o.value);
  }
  config() {
    return { multiple: this.multiple, required: this.required, disabled: this.disabled, customError: this.error };
  }
  push() {
    const s = this.behavior.state, config = this.config();
    const changed = Object.entries(config).some(([key, value]) => s[key] !== value);
    if (this.value !== this.behavior.state.value)
      config.value = this.value;
    else if (!same(this.values, this.behavior.state.values))
      config.values = this.values;
    else if (!changed)
      return;
    this.behavior.configure(config);
  }
  act(action) {
    this.push();
    action();
  }
  willUpdate() {
    this.push();
  }
  formState() {
    this.submit(this.multiple ? this.values : this.value);
    this.validate(this.disabled ? "" : this.texts.problem(this.behavior.problem), this.control);
  }
  updated() {
    super.updated();
    const { open, active } = this.behavior.state;
    const list = this.find("menu");
    if (this.isConnected && open !== list.matches(":popover-open"))
      list.togglePopover(open);
    if (open)
      reveal(list, this.renderRoot.querySelector(`#option-${active}`));
  }
  formResetCallback() {
    this.behavior.reset(this.defaults());
  }
  find(name) {
    return this.renderRoot.querySelector(`[part="${name}"]`);
  }
  menu(visible) {
    const { options, active } = this.behavior.state;
    return b`<div part="menu" id="menu" role="listbox" aria-labelledby=${this.label ? "label" : A} aria-multiselectable=${this.multiple ? "true" : A} popover="manual"
      @mousedown=${(e) => e.preventDefault()}>
      ${optionList({ options, visible, active, isSelected: (i) => this.behavior.isSelected(i), select: (i) => this.act(() => this.behavior.select(i)) })}
    </div>`;
  }
}

export { OptionsFieldElement };
