import {
  i3,
  b,
  A,
  same,
  px,
  color,
  tint,
  font
} from "./jpbq8dsq.js";
import {
  ViewElement
} from "./qpcwmzf6.js";
import {
  icons
} from "./pxrb93fj.js";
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
// components/views/list/spec/design.compact.json
var design_compact_default = {
  sizes: { default: { height: 28, twoLineHeight: 44, padding: 6, listPadding: 4, gap: 8, radius: 8, itemRadius: 4, fontSize: 14, lineHeight: 20, supportingSize: 12, supportingLineHeight: 16, groupHeight: 28, groupSize: 12, labelSize: 12, labelLineHeight: 16, labelGap: 4, supportSize: 12, supportLineHeight: 16, supportGap: 4, icon: 16 } },
  variants: {
    list: { container: "surface", outline: "outline-strong", text: "on-surface", supporting: "on-surface-muted", active: "fill", check: "accent" }
  },
  colors: { label: "on-surface", group: "on-surface-muted", focus: "accent", supporting: "on-surface-muted", error: "error" },
  minTouchTarget: 28,
  anatomy: [
    { name: "Label (optional)", part: "label", side: "top" },
    { name: "Container", part: "list", side: "left", ring: true },
    { name: "Group label", part: "group", side: "right" },
    { name: "Headline", part: "headline", side: "right" },
    { name: "Supporting text of an item (optional)", part: "supporting", side: "right" },
    { name: "Check mark", part: "mark", side: "right" },
    { name: "Supporting text (optional)", part: "support", side: "bottom" }
  ],
  measurements: [
    { name: "Item height, one line", size: "height", from: "option.top", to: "option.bottom", side: "left" },
    { name: "List, top padding", size: "listPadding", from: "list.top", to: "group.top", side: "left", zone: true, across: "list" },
    { name: "Item, left padding", size: "padding", from: "option.left", to: "headline.left", side: "top", zone: true, across: "option" },
    { name: "Item, right padding", size: "padding", from: "mark.right", to: "option.right", side: "top", zone: true, across: "option" },
    { name: "Check mark", size: "icon", from: "mark.left", to: "mark.right", side: "top" },
    { name: "Gap to label", size: "labelGap", from: "label.bottom", to: "list.top", side: "right", zone: true },
    { name: "Corner radius", size: "radius", part: "list", style: "border-top-left-radius" },
    { name: "Item corner radius", size: "itemRadius", part: "option", style: "border-top-left-radius" },
    { name: "Headline font size", size: "fontSize", part: "headline", style: "font-size" },
    { name: "Supporting text font size", size: "supportingSize", part: "supporting", style: "font-size" }
  ],
  states: {
    enabled: "Default appearance. A check mark shows the selected items",
    hovered: "Item: 6 % of the text color",
    focused: "Outline of 2 px in accent around the list. Active item: container in fill",
    error: "Outline and message in the error color",
    disabled: "The whole component at 45 % opacity"
  }
};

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
      <span part="mark" aria-hidden="true"><svg part="check" viewBox="0 0 24 24">${this.icons.check}</svg></span>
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

// components/views/list/renderers/compact.ts
var d = design_compact_default.sizes.default;
var { list } = design_compact_default.variants;
var c = design_compact_default.colors;

class H5List2 extends ListElement {
  icons = { check: icons.check };
  static styles = [i3`
    :host { display: inline-flex; flex-direction: column; width: 240px; vertical-align: top; font-family: ${font}; }
    [part="label"] {
      margin-bottom: ${px(d.labelGap)}; font-size: ${px(d.labelSize)}; line-height: ${px(d.labelLineHeight)}; font-weight: 500; color: ${color(c.label)}; cursor: default;
    }
    [part="label"]:empty { display: none; }
    [part="list"] {
      flex: 1 1 auto; min-height: 0; overflow-y: auto; padding: ${px(d.listPadding)}; border-radius: ${px(d.radius)};
      background: ${color(list.container)}; color: ${color(list.text)}; box-shadow: inset 0 0 0 1px ${color(list.outline)}; outline: none;
      font-size: ${px(d.fontSize)};
    }
    [part="list"]:focus-visible { box-shadow: inset 0 0 0 2px ${color(c.focus)}; }
    [part="list"].error { box-shadow: inset 0 0 0 1px ${color(c.error)}; }
    [part="list"].error:focus-visible { box-shadow: inset 0 0 0 2px ${color(c.error)}; }
    [part="group"] {
      display: flex; align-items: center; height: ${px(d.groupHeight)}; padding: 0 ${px(d.padding)};
      font-size: ${px(d.groupSize)}; font-weight: 500; color: ${color(c.group)};
    }
    [part="option"] {
      display: flex; align-items: center; gap: ${px(d.gap)}; box-sizing: border-box; min-height: ${px(d.height)};
      padding: ${px((d.height - d.lineHeight) / 2)} ${px(d.padding)}; border-radius: ${px(d.itemRadius)}; cursor: pointer;
    }
    [part="option"].two-line { min-height: ${px(d.twoLineHeight)}; }
    [part="option"]:hover { background: ${tint("transparent", 6)}; }
    [part="list"]:focus-visible [part="option"].active { background: ${color(list.active)}; }
    [part="option"][aria-disabled="true"] { cursor: default; opacity: .45; background: none; }
    [part="text"] { display: flex; flex-direction: column; flex: 1; min-width: 0; }
    [part="headline"] { line-height: ${px(d.lineHeight)}; }
    [part="supporting"] { font-size: ${px(d.supportingSize)}; line-height: ${px(d.supportingLineHeight)}; color: ${color(list.supporting)}; }
    /* Check mark of the selected items. The others keep its place free. */
    [part="mark"] { flex: none; width: ${px(d.icon)}; height: ${px(d.icon)}; }
    [part="check"] { display: block; width: 100%; height: 100%; fill: ${color(list.check)}; visibility: hidden; }
    [aria-selected="true"] [part="check"] { visibility: visible; }

    [part="support"] { padding-top: ${px(d.supportGap)}; font-size: ${px(d.supportSize)}; line-height: ${px(d.supportLineHeight)}; color: ${color(c.supporting)}; }
    [part="support"].error { color: ${color(c.error)}; }
    [part="support"].empty { display: none; }
    :host([disabled]) { opacity: .45; }
    :host([disabled]) [part="option"] { pointer-events: none; }
    @media (forced-colors: active) {
      [part="list"] { border: 1px solid CanvasText; }
      [part="list"]:focus-visible [part="option"].active { outline: 2px solid Highlight; outline-offset: -2px; }
      [part="check"] { fill: CanvasText; }
    }
  `];
}
customElements.define("h5-list", H5List2);
export { H5List2 };
