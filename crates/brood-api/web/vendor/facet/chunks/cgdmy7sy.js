import {
  install,
  b,
  A,
  selectHeadless,
  compact
} from "./qe1tmd43.js";
import {
  OptionsFieldElement
} from "./0yvrawrr.js";
import {
  inOrder,
  toggled
} from "./x3xp0sh1.js";
import {
  custom
} from "./vf8y3zjp.js";
import {
  ListBehavior
} from "./t95grjeq.js";

// components/values/select/behavior.ts
class SelectBehavior extends ListBehavior {
  notify;
  state = {
    options: [],
    value: "",
    values: [],
    multiple: false,
    open: false,
    active: -1,
    required: false,
    disabled: false,
    touched: false,
    customError: "",
    error: null
  };
  constructor(notify = () => {}) {
    super();
    this.notify = notify;
  }
  configure({ value, values, ...patch }) {
    Object.assign(this.state, patch);
    const next = values ?? (value === undefined ? this.state.values : value ? [value] : []);
    this.update(this.choose(next));
    this.settle();
  }
  get selected() {
    return this.state.options.findIndex((o) => this.state.values.includes(o.value));
  }
  isSelected(index) {
    const option = this.state.options[index];
    return !!option && this.state.values.includes(option.value);
  }
  select(index = this.state.active) {
    const option = this.state.options[index];
    if (this.state.disabled || option?.disabled)
      return;
    if (this.state.multiple) {
      if (!option)
        return;
      this.update({ ...this.choose(toggled(this.state.options, this.state.values, option.value)), active: index });
      this.notify("input");
      this.notify("change");
      return;
    }
    const changed = option !== undefined && option.value !== this.state.value;
    if (changed)
      this.update({ value: option.value, values: [option.value] });
    this.close();
    if (!changed)
      return;
    this.notify("input");
    this.notify("change");
  }
  commit() {
    if (this.state.disabled)
      return;
    this.close();
    this.update({ touched: true });
  }
  reset(values) {
    this.close();
    this.update({ ...this.choose(typeof values === "string" ? values ? [values] : [] : values), touched: false });
  }
  get problem() {
    const { customError, required, values } = this.state;
    return custom(customError) ?? (required && !values.length ? { code: "required" } : null);
  }
  get start() {
    return this.enabled.includes(this.selected) ? this.selected : super.start;
  }
  choose(values) {
    const all = inOrder(this.state.options, values);
    const chosen = this.state.multiple ? all : all.slice(0, 1);
    return { value: chosen[0] ?? "", values: chosen };
  }
  update(patch) {
    Object.assign(this.state, patch);
    const { touched, customError, disabled } = this.state;
    this.state.error = !disabled && (touched || customError) ? this.problem : null;
    this.notify();
  }
}

// components/values/select/element.ts
class SelectElement extends OptionsFieldElement {
  static component = "select";
  static styles = selectHeadless;
  behavior = new SelectBehavior((reaction) => this.react(reaction));
  get control() {
    return this.find("control");
  }
  get text() {
    const { options, values } = this.behavior.state;
    return values.map((v) => options.find((o) => o.value === v)?.label).filter(Boolean).join(", ");
  }
  ariaTargets() {
    return [{ control: this.renderRoot.querySelector(".control"), named: !!this.label }, { control: this.renderRoot.querySelector("#menu"), named: !!this.label }];
  }
  render() {
    const { error, open, active, options } = this.behavior.state;
    const { text } = this;
    return b`
      <div part="field" class="${error ? "error" : ""} ${text ? "populated" : ""}" @click=${() => this.act(() => this.behavior.toggle())}>
        <div part="control" class="control" role="combobox" tabindex=${this.disabled ? -1 : 0}
          aria-haspopup="listbox" aria-controls="menu" aria-expanded=${open} aria-activedescendant=${open ? `option-${active}` : A}
          aria-labelledby=${this.label ? "label" : A} aria-describedby="support" aria-required=${this.required} aria-invalid=${!!error} aria-disabled=${this.disabled}
          @keydown=${this.onKey} @blur=${() => this.behavior.commit()}><span>${text}</span></div>
        <span part="label" id="label">${this.labelContent}</span>
        <svg part="icon" viewBox="0 0 24 24" aria-hidden="true">${this.designIcon(open ? "collapse" : "expand")}</svg>
      </div>
      ${this.menu(options.map((_, i) => i))}
      ${this.supportText(error, this.required)}`;
  }
  onKey(e) {
    if (e.isComposing)
      return;
    this.push();
    const b = this.behavior;
    const { open, multiple } = b.state;
    const keys = {
      Home: () => {
        b.open();
        b.move(-Infinity);
      },
      End: () => {
        b.open();
        b.move(Infinity);
      },
      ...open ? {
        ArrowDown: () => b.move(1),
        ArrowUp: () => e.altKey ? multiple ? b.close() : b.select() : b.move(-1),
        PageDown: () => b.move(10),
        PageUp: () => b.move(-10),
        Enter: () => b.select(),
        " ": () => b.select(),
        Tab: () => multiple ? b.close() : b.select(),
        Escape: () => b.close()
      } : { ArrowDown: () => b.open(), ArrowUp: () => b.open(), Enter: () => b.open(), " ": () => b.open() }
    };
    const typed = e.key.length === 1 && !e.ctrlKey && !e.metaKey && !e.altKey && (e.key !== " " || b.searching());
    const action = typed ? () => b.search(e.key) : Object.hasOwn(keys, e.key) ? keys[e.key] : undefined;
    if (!action)
      return;
    action();
    if (e.key === "Tab")
      return;
    e.preventDefault();
    e.stopPropagation();
  }
}

// components/values/select/tag.ts
class H5Select2 extends SelectElement {
}
customElements.define("h5-select", H5Select2);

// dist/browser/facet-compact-0.2.0.entries/select.ts
install(compact);

export { H5Select2 };
