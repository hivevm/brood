import {
  FacetElement
} from "./qe1tmd43.js";
import {
  readOptions,
  observeOptions
} from "./tptd837q.js";

// components/shared/choice.ts
class ChoiceBehavior {
  state;
  notify;
  constructor(state, notify = () => {}) {
    this.state = state;
    this.notify = notify;
  }
  configure(patch) {
    Object.assign(this.state, patch);
    this.changed();
    this.notify();
  }
  get selected() {
    return this.state.options.findIndex((o) => o.value === this.state.value);
  }
  get entry() {
    return this.enabled.includes(this.selected) ? this.selected : this.enabled[0] ?? -1;
  }
  select(index) {
    const option = this.state.options[index];
    if (!option || option.disabled || this.state.disabled || option.value === this.state.value)
      return;
    this.configure({ value: option.value });
    this.notify("input");
    this.notify("change");
  }
  move(step, from = this.entry) {
    const { enabled } = this;
    const at = enabled.indexOf(from);
    if (at < 0)
      return;
    this.select(Number.isFinite(step) ? enabled[(at + step + enabled.length) % enabled.length] : enabled.at(step > 0 ? -1 : 0));
  }
  reset(value) {
    this.configure({ value });
  }
  changed() {}
  get enabled() {
    return this.state.options.flatMap((o, i) => o.disabled ? [] : [i]);
  }
}

// components/shared/choice-element.ts
class ChoiceElement extends FacetElement {
  static properties = {
    label: {},
    value: {},
    disabled: { type: Boolean, reflect: true }
  };
  source = "option";
  steps = { ArrowRight: 1, ArrowDown: 1, ArrowLeft: -1, ArrowUp: -1 };
  observer;
  constructor() {
    super();
    this.label = "";
    this.value = "";
    this.disabled = false;
  }
  connectedCallback() {
    super.connectedCallback();
    const read = () => {
      this.push();
      this.behavior.configure({ options: readOptions(this, this.source) });
    };
    this.observer = observeOptions(this, read);
    read();
  }
  disconnectedCallback() {
    super.disconnectedCallback();
    this.observer?.disconnect();
  }
  config() {
    return { value: this.value, disabled: this.disabled };
  }
  push() {
    const config = this.config();
    if (Object.keys(config).some((key) => this.behavior.state[key] !== config[key]))
      this.behavior.configure(config);
  }
  react(reaction) {
    this.value = this.behavior.state.value;
    this.requestUpdate();
    this.emit(reaction);
  }
  willUpdate() {
    this.push();
  }
  focus(options) {
    this.renderRoot.querySelectorAll('[role="radio"], [role="tab"]')[this.behavior.entry]?.focus(options);
  }
  choose(index) {
    this.push();
    this.behavior.select(index);
  }
  onKey(e, index) {
    if (!Object.hasOwn(this.steps, e.key))
      return;
    e.preventDefault();
    this.push();
    this.behavior.move(this.steps[e.key], index);
    this.focus();
  }
}

export { ChoiceBehavior, ChoiceElement };
