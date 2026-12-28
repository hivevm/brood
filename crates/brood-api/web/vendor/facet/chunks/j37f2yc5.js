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
} from "./9cbx66f5.js";
import {
  icons
} from "./av7xs81f.js";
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
// components/views/tree/spec/design.compact.json
var design_compact_default = {
  sizes: { default: { height: 28, padding: 6, treePadding: 4, indent: 16, gap: 4, radius: 8, itemRadius: 4, toggle: 16, fontSize: 14, lineHeight: 20, labelSize: 12, labelLineHeight: 16, labelGap: 4, supportSize: 12, supportLineHeight: 16, supportGap: 4, icon: 16 } },
  variants: {
    tree: { container: "surface", outline: "outline-strong", text: "on-surface", toggle: "on-surface-muted", active: "fill", check: "accent" }
  },
  colors: { label: "on-surface", focus: "accent", supporting: "on-surface-muted", error: "error" },
  minTouchTarget: 28,
  anatomy: [
    { name: "Label (optional)", part: "label", side: "top" },
    { name: "Container", part: "tree", side: "left", ring: true },
    { name: "Expand icon", part: "toggle", side: "left" },
    { name: "Headline", part: "headline", side: "right" },
    { name: "Children of an expanded node", part: "group", side: "left" },
    { name: "Check mark", part: "mark", side: "right" },
    { name: "Supporting text (optional)", part: "support", side: "bottom" }
  ],
  measurements: [
    { name: "Item height", size: "height", from: "item.top", to: "item.bottom", side: "left" },
    { name: "Tree, top padding", size: "treePadding", from: "tree.top", to: "item.top", side: "left", zone: true, across: "tree" },
    { name: "Item, left padding", size: "padding", from: "item.left", to: "toggle.left", side: "top", zone: true, across: "item" },
    { name: "Indentation per level", size: "indent", from: "toggle.left", to: "group toggle.left", side: "bottom", zone: true },
    { name: "Expand icon", size: "toggle", from: "toggle.left", to: "toggle.right", side: "top" },
    { name: "Check mark", size: "icon", from: "mark.left", to: "mark.right", side: "top" },
    { name: "Corner radius", size: "radius", part: "tree", style: "border-top-left-radius" },
    { name: "Item corner radius", size: "itemRadius", part: "item", style: "border-top-left-radius" },
    { name: "Headline font size", size: "fontSize", part: "headline", style: "font-size" }
  ],
  states: {
    enabled: "Default appearance, like a list. Every level is indented by 16 px. A check mark shows the selected nodes",
    hovered: "Item: 6 % of the text color",
    focused: "Outline of 2 px in accent around the tree. Active item: container in fill",
    error: "Outline and message in the error color",
    disabled: "The whole component at 45 % opacity"
  }
};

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
          ${node.branch ? b`<svg viewBox="0 0 24 24">${node.expanded ? this.icons.collapse : this.icons.expand}</svg>` : A}</span>
        <span part="headline" id="headline-${index}">${this.content(node.item)}</span>
        <span part="mark" aria-hidden="true"><svg part="check" viewBox="0 0 24 24">${this.icons.check}</svg></span>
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

// components/views/tree/renderers/compact.ts
var d = design_compact_default.sizes.default;
var { tree } = design_compact_default.variants;
var c = design_compact_default.colors;

class H5Tree2 extends TreeElement {
  icons = { expand: icons.next, collapse: icons.chevronDown, check: icons.check };
  static styles = [i3`
    :host { display: inline-flex; flex-direction: column; width: 260px; vertical-align: top; font-family: ${font}; }
    [part="label"] {
      margin-bottom: ${px(d.labelGap)}; font-size: ${px(d.labelSize)}; line-height: ${px(d.labelLineHeight)}; font-weight: 500; color: ${color(c.label)}; cursor: default;
    }
    [part="label"]:empty { display: none; }
    [part="tree"] {
      position: relative; flex: 1 1 auto; min-height: 0; overflow-y: auto; padding: ${px(d.treePadding)}; border-radius: ${px(d.radius)};
      background: ${color(tree.container)}; color: ${color(tree.text)}; box-shadow: inset 0 0 0 1px ${color(tree.outline)}; outline: none;
      font-size: ${px(d.fontSize)};
    }
    [part="tree"]:focus-visible { box-shadow: inset 0 0 0 2px ${color(c.focus)}; }
    [part="tree"].error { box-shadow: inset 0 0 0 1px ${color(c.error)}; }
    [part="tree"].error:focus-visible { box-shadow: inset 0 0 0 2px ${color(c.error)}; }
    [part="item"] {
      display: flex; align-items: center; gap: ${px(d.gap)}; box-sizing: border-box; min-height: ${px(d.height)};
      padding: ${px((d.height - d.lineHeight) / 2)} ${px(d.padding)}; padding-inline-start: calc(${px(d.padding)} + var(--level) * ${px(d.indent)});
      border-radius: ${px(d.itemRadius)}; cursor: pointer;
    }
    [part="item"]:hover { background: ${tint("transparent", 6)}; }
    [part="tree"]:focus-visible [part="item"].active { background: ${color(tree.active)}; }
    [aria-disabled="true"] > [part="item"] { cursor: default; opacity: .45; background: none; }
    [part="toggle"] { flex: none; display: flex; width: ${px(d.toggle)}; height: ${px(d.toggle)}; }
    [part="toggle"] svg { width: 100%; height: 100%; fill: ${color(tree.toggle)}; }
    [part="headline"] { flex: 1; min-width: 0; line-height: ${px(d.lineHeight)}; }
    /* Check mark of the selected nodes. The others keep its place free. */
    [part="mark"] { flex: none; width: ${px(d.icon)}; height: ${px(d.icon)}; }
    [part="check"] { display: block; width: 100%; height: 100%; fill: ${color(tree.check)}; visibility: hidden; }
    [aria-selected="true"] > [part="item"] [part="check"] { visibility: visible; }

    [part="support"] { padding-top: ${px(d.supportGap)}; font-size: ${px(d.supportSize)}; line-height: ${px(d.supportLineHeight)}; color: ${color(c.supporting)}; }
    [part="support"].error { color: ${color(c.error)}; }
    [part="support"].empty { display: none; }
    :host([disabled]) { opacity: .45; }
    :host([disabled]) [part="item"] { pointer-events: none; }
    @media (forced-colors: active) {
      [part="tree"] { border: 1px solid CanvasText; }
      [part="tree"]:focus-visible [part="item"].active { outline: 2px solid Highlight; outline-offset: -2px; }
      [part="toggle"] svg, [part="check"] { fill: CanvasText; }
    }
  `];
}
customElements.define("h5-tree", H5Tree2);
export { H5Tree2 };
