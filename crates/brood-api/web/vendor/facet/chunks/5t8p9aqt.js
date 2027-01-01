import {
  install,
  b,
  A,
  listHeadless,
  compact,
  same
} from "./qe1tmd43.js";
import {
  ViewElement
} from "./nabms7h1.js";
import {
  reveal
} from "./9nfy9hs1.js";
import {
  custom
} from "./vf8y3zjp.js";
import {
  readOptions
} from "./tptd837q.js";
import {
  ListBehavior
} from "./t95grjeq.js";

// components/views/list/behavior.ts
class ListBoxBehavior extends ListBehavior {
  notify;
  state = {
    options: [],
    values: [],
    multiple: false,
    open: true,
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
  configure(patch) {
    Object.assign(this.state, patch);
    this.state.values = this.fit(this.state.values);
    this.update({});
    this.settle();
    this.open();
  }
  get value() {
    return this.state.values[0] ?? "";
  }
  checked(index) {
    const option = this.state.options[index];
    return !!option && this.state.values.includes(option.value);
  }
  get selected() {
    return this.state.options.flatMap((_, i) => this.checked(i) ? [i] : []);
  }
  select(index = this.state.active) {
    const option = this.state.options[index];
    if (this.state.disabled || !option || option.disabled)
      return;
    const { values, multiple } = this.state;
    let next = [option.value];
    if (multiple) {
      const on = new Set(values);
      if (on.has(option.value))
        on.delete(option.value);
      else
        on.add(option.value);
      const known = this.state.options.map((o) => o.value);
      next = [...known.filter((v) => on.has(v)), ...[...on].filter((v) => !known.includes(v))];
    }
    const changed = next.length !== values.length || next.some((v, i) => v !== values[i]);
    this.update({ values: next, active: index, touched: true });
    if (!changed)
      return;
    this.notify("input");
    this.notify("change");
  }
  commit() {
    if (!this.state.disabled)
      this.update({ touched: true });
  }
  reset(values) {
    this.update({ values: this.fit(values), touched: false });
  }
  get problem() {
    const { customError, required } = this.state;
    return custom(customError) ?? (required && !this.selected.length ? { code: "required" } : null);
  }
  get start() {
    return this.selected.find((i) => this.enabled.includes(i)) ?? super.start;
  }
  fit(values) {
    const unique = [...new Set(values)];
    return this.state.multiple ? unique : unique.slice(0, 1);
  }
  update(patch) {
    Object.assign(this.state, patch);
    const { touched, customError, disabled } = this.state;
    this.state.error = !disabled && (touched || customError) ? this.problem : null;
    this.notify();
  }
}

// components/views/list/element.ts
class ListElement extends ViewElement {
  static component = "list";
  static styles = listHeadless;
  static formAssociated = true;
  static properties = {
    supporting: {},
    error: {},
    multiple: { type: Boolean, reflect: true },
    required: { type: Boolean }
  };
  behavior = new ListBoxBehavior((reaction) => this.react(reaction));
  observer;
  started = false;
  constructor() {
    super();
    this.supporting = "";
    this.error = "";
    this.multiple = false;
    this.required = false;
  }
  connectedCallback() {
    super.connectedCallback();
    const read = () => {
      this.push();
      this.behavior.configure({ options: this.read() });
    };
    this.observer = new MutationObserver(read);
    this.observer.observe(this, { childList: true, subtree: true, characterData: true, attributeFilter: ["value", "label", "disabled", "data-supporting"] });
    if (!this.started && !this.value && !this.values.length)
      this.values = this.defaults();
    this.started = true;
    read();
  }
  disconnectedCallback() {
    super.disconnectedCallback();
    this.observer?.disconnect();
  }
  read() {
    const elements = [...this.querySelectorAll("option")];
    return readOptions(this).map((o, i) => ({ ...o, supporting: elements[i]?.dataset.supporting ?? "" }));
  }
  defaults() {
    return [...this.querySelectorAll("option")].filter((o) => o.defaultSelected).map((o) => o.value);
  }
  react(reaction) {
    this.showSelection(this.behavior.state.values, this.behavior.value);
    this.requestUpdate();
    this.emit(reaction);
  }
  push() {
    this.takeValue();
    const s = this.behavior.state;
    const config = { multiple: this.multiple, required: this.required, disabled: this.disabled, customError: this.error };
    const changed = Object.keys(config).some((key) => s[key] !== config[key]);
    if (changed || !same(s.values, this.values))
      this.behavior.configure({ ...config, values: this.values });
  }
  willUpdate() {
    this.push();
  }
  formState() {
    this.submit(this.values);
    this.validate(this.disabled ? "" : this.texts.problem(this.behavior.problem), this.find("list"));
  }
  updated() {
    super.updated();
    reveal(this.find("list"), this.renderRoot.querySelector(`#option-${this.behavior.state.active}`));
  }
  formResetCallback() {
    const value = this.getAttribute("value");
    this.behavior.reset(value !== null ? [value] : this.defaults());
  }
  find(name) {
    return this.renderRoot.querySelector(`[part="${name}"]`);
  }
  ariaTargets() {
    return [{ control: this.renderRoot.querySelector('[part="list"]'), named: !!this.label }];
  }
  render() {
    const { error, active, options } = this.behavior.state;
    const text = this.texts.problem(error) || this.supporting;
    const groups = options.map((o) => o.group).filter((g, i, all) => i === 0 || g !== all[i - 1]);
    let index = 0;
    return b`
      <div part="label" id="label" class=${error ? "error" : ""} @mousedown=${this.onLabel}>${this.label}${this.label && this.required ? " *" : ""}</div>
      <div part="list" class=${error ? "error" : ""} role="listbox" tabindex=${this.disabled ? -1 : 0}
        aria-labelledby=${this.label ? "label" : A}
        aria-describedby="support" aria-multiselectable=${this.multiple} aria-required=${this.required} aria-invalid=${!!error}
        aria-disabled=${this.disabled} aria-activedescendant=${active >= 0 ? `option-${active}` : A}
        @keydown=${this.onKey} @blur=${() => this.behavior.commit()}>
        ${groups.map((group) => {
      const items = [];
      while (index < options.length && options[index].group === group)
        items.push(this.item(options[index], index++));
      return group ? b`<div role="group" aria-label=${group}><div part="group" aria-hidden="true">${group}</div>${items}</div>` : items;
    })}
      </div>
      <div part="support" id="support" class="${error ? "error" : ""} ${text ? "" : "empty"}" aria-live="polite">${text}</div>`;
  }
  item(option, index) {
    const selected = this.behavior.checked(index);
    return b`<div part="option" id="option-${index}" role="option" class="${index === this.behavior.state.active ? "active" : ""} ${option.supporting ? "two-line" : ""}"
      aria-selected=${selected} aria-disabled=${option.disabled} @mousedown=${(e) => e.preventDefault()}
      @click=${() => this.act(() => {
      this.find("list").focus();
      this.behavior.select(index);
    })}>
      <span part="text"><span part="headline">${option.label}</span>${option.supporting ? b`<span part="supporting">${option.supporting}</span>` : A}</span>
      <span part="mark" aria-hidden="true"><svg part="check" viewBox="0 0 24 24">${this.designIcon("check")}</svg></span>
    </div>`;
  }
  act(action) {
    this.push();
    action();
  }
  onLabel(e) {
    e.preventDefault();
    this.focus();
  }
  onKey(e) {
    if (e.isComposing)
      return;
    this.push();
    const b = this.behavior;
    const keys = {
      ArrowDown: () => b.move(1),
      ArrowUp: () => b.move(-1),
      PageDown: () => b.move(10),
      PageUp: () => b.move(-10),
      Home: () => b.move(-Infinity),
      End: () => b.move(Infinity),
      Enter: () => b.select(),
      " ": () => b.select()
    };
    const typed = e.key.length === 1 && !e.ctrlKey && !e.metaKey && !e.altKey && (e.key !== " " || b.searching());
    const action = typed ? () => b.search(e.key) : Object.hasOwn(keys, e.key) ? keys[e.key] : undefined;
    if (!action)
      return;
    action();
    e.preventDefault();
    e.stopPropagation();
  }
}

// components/views/list/tag.ts
class H5List2 extends ListElement {
}
customElements.define("h5-list", H5List2);

// dist/browser/facet-compact-0.2.0.entries/list.ts
install(compact);

export { H5List2 };
