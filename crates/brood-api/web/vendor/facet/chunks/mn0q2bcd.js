import {
  install,
  b,
  A,
  treeHeadless,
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
  inOrder,
  toggled
} from "./x3xp0sh1.js";
import {
  custom
} from "./vf8y3zjp.js";
import {
  ListBehavior
} from "./t95grjeq.js";

// components/views/tree/behavior.ts
function everyNode(items) {
  return items.flatMap((item) => [item, ...everyNode(item.children ?? [])]);
}

class TreeBehavior extends ListBehavior {
  notify;
  state = {
    items: [],
    options: [],
    expanded: [],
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
    this.rebuild();
    this.settle();
    this.open();
  }
  get value() {
    return this.state.values[0] ?? "";
  }
  checked(index) {
    const node = this.state.options[index];
    return !!node && this.state.values.includes(node.value);
  }
  get selected() {
    return this.state.options.flatMap((_, i) => this.checked(i) ? [i] : []);
  }
  select(index = this.state.active) {
    const node = this.state.options[index];
    if (this.state.disabled || !node || node.disabled)
      return;
    const { values, multiple } = this.state;
    const next = multiple ? toggled(everyNode(this.state.items).map(this.option), values, node.value) : [node.value];
    const changed = next.length !== values.length || next.some((v, i) => v !== values[i]);
    this.update({ values: next, active: index, touched: true });
    if (!changed)
      return;
    this.notify("input");
    this.notify("change");
  }
  expand(index = this.state.active) {
    this.setExpanded([index], true);
  }
  collapse(index = this.state.active) {
    this.setExpanded([index], false);
  }
  toggle(index = this.state.active) {
    const node = this.state.options[index];
    if (node)
      this.setExpanded([index], !node.expanded);
  }
  expandSiblings() {
    const node = this.state.options[this.state.active];
    if (!node)
      return;
    this.setExpanded(this.state.options.flatMap((n, i) => n.parent === node.parent ? [i] : []), true);
  }
  inward() {
    const { active, options } = this.state, node = options[active];
    if (!node?.branch || this.state.disabled)
      return;
    if (!node.expanded)
      this.expand();
    else if (options[active + 1]?.parent === active && !options[active + 1].disabled)
      this.update({ active: active + 1 });
  }
  outward() {
    const { active, options } = this.state, node = options[active];
    if (!node || this.state.disabled)
      return;
    if (node.expanded)
      this.collapse();
    else if (node.parent >= 0)
      this.update({ active: node.parent });
  }
  commit() {
    if (!this.state.disabled)
      this.update({ touched: true });
  }
  reset(values) {
    this.update({ values: this.fit(values), touched: false });
  }
  get problem() {
    const { customError, required, values } = this.state;
    return custom(customError) ?? (required && !values.length ? { code: "required" } : null);
  }
  get start() {
    return this.selected.find((i) => this.enabled.includes(i)) ?? super.start;
  }
  setExpanded(indices, open) {
    if (this.state.disabled)
      return;
    let { expanded } = this.state;
    for (const index of indices) {
      const node = this.state.options[index];
      if (!node?.branch || node.disabled || node.expanded === open)
        continue;
      expanded = open ? [...expanded, node.value] : expanded.filter((v) => v !== node.value);
    }
    if (expanded === this.state.expanded)
      return;
    this.state.expanded = expanded;
    this.rebuild();
    this.notify("toggle");
  }
  option = (item) => ({ value: item.value, label: item.label, group: "", disabled: !!item.disabled });
  rebuild() {
    const before = this.state.options[this.state.active];
    const open = new Set(this.state.expanded), nodes = [];
    const add = (items, parent, ancestors, disabled) => items.forEach((item, i) => {
      const off = disabled || !!item.disabled, branch = !!item.children;
      const node = {
        ...this.option(item),
        disabled: off,
        item,
        level: ancestors.length + 1,
        parent,
        ancestors,
        branch,
        expanded: branch && open.has(item.value),
        size: items.length,
        position: i + 1
      };
      nodes.push(node);
      if (node.expanded)
        add(item.children, nodes.length - 1, [item.value, ...ancestors], off);
    });
    add(this.state.items, -1, [], false);
    let active = -1;
    if (before)
      for (const value of [before.value, ...before.ancestors]) {
        active = nodes.findIndex((n) => n.value === value);
        if (active >= 0)
          break;
      }
    this.update({ options: nodes, active: this.state.open ? active : -1 });
  }
  fit(values) {
    const unique = inOrder(everyNode(this.state.items).map(this.option), values);
    return this.state.multiple ? unique : [...new Set(values)].slice(0, 1);
  }
  update(patch) {
    Object.assign(this.state, patch);
    const { touched, customError, disabled } = this.state;
    this.state.error = !disabled && (touched || customError) ? this.problem : null;
    this.notify();
  }
}

// components/views/tree/element.ts
class TreeElement extends ViewElement {
  static component = "tree";
  static styles = treeHeadless;
  static formAssociated = true;
  static properties = {
    supporting: {},
    error: {},
    items: { attribute: false },
    expanded: { attribute: false },
    multiple: { type: Boolean, reflect: true },
    required: { type: Boolean }
  };
  behavior = new TreeBehavior((reaction) => this.react(reaction));
  initial = [];
  started = false;
  constructor() {
    super();
    this.supporting = "";
    this.error = "";
    this.items = [];
    this.expanded = [];
    this.multiple = false;
    this.required = false;
  }
  react(reaction) {
    const { values, expanded } = this.behavior.state;
    if (!same(this.expanded, expanded))
      this.expanded = [...expanded];
    this.showSelection(values, this.behavior.value);
    this.requestUpdate();
    this.emit(reaction);
  }
  push() {
    this.takeValue();
    const s = this.behavior.state;
    const config = { items: this.items, multiple: this.multiple, required: this.required, disabled: this.disabled, customError: this.error };
    const changed = Object.keys(config).some((key) => s[key] !== config[key]);
    if (changed || !same(s.values, this.values) || !same(s.expanded, this.expanded)) {
      this.behavior.configure({ ...config, values: this.values, expanded: this.expanded });
    }
  }
  willUpdate() {
    this.push();
    if (!this.started)
      this.initial = [...this.values];
    this.started = true;
  }
  formState() {
    this.submit(this.values);
    this.validate(this.disabled ? "" : this.texts.problem(this.behavior.problem), this.find("tree"));
  }
  updated() {
    super.updated();
    reveal(this.find("tree"), this.renderRoot.querySelector(`#row-${this.behavior.state.active}`));
  }
  formResetCallback() {
    this.behavior.reset(this.initial);
  }
  find(name) {
    return this.renderRoot.querySelector(`[part="${name}"]`);
  }
  ariaTargets() {
    return [{ control: this.renderRoot.querySelector('[part="tree"]'), named: !!this.label }];
  }
  render() {
    const { error, active, options } = this.behavior.state;
    const text = this.texts.problem(error) || this.supporting;
    const children = new Map;
    options.forEach((node, i) => children.set(node.parent, [...children.get(node.parent) ?? [], i]));
    const level = (parent) => (children.get(parent) ?? []).map((i) => this.node(options[i], i, level(i)));
    return b`
      <div part="label" id="label" class=${error ? "error" : ""} @mousedown=${this.onLabel}>${this.label}${this.label && this.required ? " *" : ""}</div>
      <div part="tree" class=${error ? "error" : ""} role="tree" tabindex=${this.disabled ? -1 : 0}
        aria-labelledby=${this.label ? "label" : A}
        aria-describedby="support" aria-multiselectable=${this.multiple} aria-required=${this.required} aria-invalid=${!!error}
        aria-disabled=${this.disabled} aria-activedescendant=${active >= 0 ? `node-${active}` : A}
        @keydown=${this.onKey} @blur=${() => this.behavior.commit()}>${level(-1)}</div>
      <div part="support" id="support" class="${error ? "error" : ""} ${text ? "" : "empty"}" aria-live="polite">${text}</div>`;
  }
  node(node, index, inside) {
    const selected = this.behavior.checked(index);
    return b`<div role="treeitem" id="node-${index}" aria-labelledby="headline-${index}" aria-level=${node.level} aria-setsize=${node.size}
      aria-posinset=${node.position} aria-expanded=${node.branch ? node.expanded : A} aria-selected=${selected} aria-disabled=${node.disabled}>
      <div part="item" id="row-${index}" class=${index === this.behavior.state.active ? "active" : ""} style="--level: ${node.level - 1}"
        @mousedown=${(e) => e.preventDefault()} @click=${() => this.act(() => {
      this.find("tree").focus();
      this.behavior.select(index);
    })}>
        <span part="toggle" class=${node.branch ? "" : "leaf"} aria-hidden="true"
          @click=${(e) => {
      e.stopPropagation();
      this.act(() => {
        this.find("tree").focus();
        this.behavior.toggle(index);
      });
    }}>
          ${node.branch ? b`<svg viewBox="0 0 24 24">${this.designIcon(node.expanded ? "collapse" : "expand")}</svg>` : A}</span>
        <span part="headline" id="headline-${index}">${this.content(node.item)}</span>
        <span part="mark" aria-hidden="true"><svg part="check" viewBox="0 0 24 24">${this.designIcon("check")}</svg></span>
      </div>
      ${inside.length ? b`<div part="group" role="group">${inside}</div>` : A}
    </div>`;
  }
  content(item) {
    return item.label;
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
      ArrowRight: () => b.inward(),
      ArrowLeft: () => b.outward(),
      Home: () => b.move(-Infinity),
      End: () => b.move(Infinity),
      Enter: () => b.select(),
      " ": () => b.select(),
      "*": () => b.expandSiblings()
    };
    const typed = e.key.length === 1 && e.key !== "*" && !e.ctrlKey && !e.metaKey && !e.altKey && (e.key !== " " || b.searching());
    const action = typed ? () => b.search(e.key) : Object.hasOwn(keys, e.key) ? keys[e.key] : undefined;
    if (!action)
      return;
    action();
    e.preventDefault();
    e.stopPropagation();
  }
}

// components/views/tree/tag.ts
class H5Tree2 extends TreeElement {
}
customElements.define("h5-tree", H5Tree2);

// dist/browser/facet-compact-0.2.0.entries/tree.ts
install(compact);

export { H5Tree2 };
