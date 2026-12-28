import {
  i3,
  b,
  A,
  FacetElement,
  px,
  color,
  font
} from "./jpbq8dsq.js";
import {
  icons
} from "./av7xs81f.js";
import {
  compactMenuStyles
} from "./xpqzss00.js";
import {
  ListBehavior
} from "./t95grjeq.js";
// components/others/menu/spec/design.compact.json
var design_compact_default = {
  sizes: { default: { height: 28, padding: 6, radius: 8, menuPadding: 4, menuMaxHeight: 280, minWidth: 96, itemHeight: 28, itemPadding: 6, itemFontSize: 14, itemRadius: 4, labelSize: 12, iconSize: 16, gap: 8, supportingSize: 12 } },
  variants: {
    menu: { container: "container", outline: "outline", text: "on-surface", group: "on-surface-muted", active: "fill", supporting: "on-surface-muted", error: "error" }
  },
  anatomy: [
    { name: "Container", part: "menu", side: "left", ring: true, at: 0.75 },
    { name: "Menu item", part: "option", side: "right" },
    { name: "Group label (optional)", part: "group", side: "top" },
    { name: "Leading icon (optional)", part: "icon", side: "left" },
    { name: "Supporting text (optional)", part: "supporting", side: "bottom" },
    { name: "Check mark of a checkable item", part: "check", side: "left" },
    { name: "Arrow of an item with a submenu", part: "arrow", side: "right" }
  ],
  measurements: [
    { name: "Top padding", size: "menuPadding", from: "menu.top", to: "group|option.top", side: "left", zone: true, across: "menu" },
    { name: "Left padding", size: "menuPadding", from: "menu.left", to: "option.left", side: "top", zone: true, across: "menu" },
    { name: "Item height", size: "itemHeight", from: "option.top", to: "option.bottom", side: "left" },
    { name: "Item, left padding", size: "itemPadding", from: "option.left", to: "option.content.left", side: "bottom", zone: true, across: "menu" },
    { name: "Item, right padding", size: "itemPadding", from: "option.content.right", to: "option.right", side: "bottom", zone: true, across: "menu" },
    { name: "Corner radius", size: "radius", part: "menu", style: "border-top-left-radius" },
    { name: "Item corner radius", size: "itemRadius", part: "option", style: "border-top-left-radius" },
    { name: "Icon", size: "iconSize", from: "icon.left", to: "icon.right", side: "top" },
    { name: "Icon to text", size: "gap", from: "icon.right", to: "text.left", side: "top", zone: true },
    { name: "Supporting text font size", size: "supportingSize", part: "supporting", style: "font-size" },
    { name: "Item font size", size: "itemFontSize", part: "option", style: "font-size" },
    { name: "Group label font size", size: "labelSize", part: "group", style: "font-size" }
  ],
  states: {
    enabled: "Default appearance. Same look as the list of a select. A disabled item at 45 % opacity. A checked item shows a check mark, an item with a submenu an arrow at the end",
    hovered: "6 % of the text color",
    focused: "Container in fill, for keyboard focus only. An item whose submenu is open keeps this look"
  }
};

// components/others/menu/behavior.ts
function towards(point, from, a, b) {
  const side = (p, q, r) => (q.x - p.x) * (r.y - p.y) - (q.y - p.y) * (r.x - p.x);
  const d1 = side(from, a, point), d2 = side(a, b, point), d3 = side(b, from, point);
  return !((d1 < 0 || d2 < 0 || d3 < 0) && (d1 > 0 || d2 > 0 || d3 > 0));
}

class Level extends ListBehavior {
  changed;
  state;
  constructor(options, active, changed) {
    super();
    this.changed = changed;
    this.state = { options, open: true, active, disabled: false };
  }
  update(patch) {
    Object.assign(this.state, patch);
    this.changed();
  }
  get first() {
    return this.enabled[0] ?? -1;
  }
  settleLevel() {
    if (this.state.active >= 0 && !this.enabled.includes(this.state.active))
      this.state.active = this.first;
  }
}

class MenuBehavior extends ListBehavior {
  notify;
  state = { options: [], open: false, active: -1, disabled: false, submenus: [] };
  levels = [];
  constructor(notify = () => {}) {
    super();
    this.notify = notify;
  }
  configure(patch) {
    Object.assign(this.state, patch);
    this.settle();
    let items = this.state.options, active = this.state.active;
    const kept = [];
    for (const level of this.levels) {
      const sub = this.state.open ? items[active]?.items : null;
      if (!sub || !sub.some((o) => !o.disabled))
        break;
      level.state.options = sub;
      level.settleLevel();
      kept.push(level);
      items = sub;
      active = level.state.active;
    }
    this.levels = kept;
    this.update({});
  }
  get shown() {
    return this.levels.at(-1)?.state.active === -1;
  }
  get depth() {
    return this.levels.length - (this.shown ? 1 : 0);
  }
  get current() {
    return this.depth ? this.levels[this.depth - 1] : this;
  }
  get focused() {
    const { options, active } = this.current.state;
    return options[active];
  }
  close() {
    const had = this.levels.length > 0;
    this.levels = [];
    if (this.state.open)
      super.close();
    else if (had)
      this.update({});
  }
  leaveShown() {
    if (this.shown)
      this.levels.pop();
  }
  move(steps) {
    if (!this.state.open)
      return;
    this.leaveShown();
    if (this.current === this)
      super.move(steps);
    else
      this.current.move(steps);
  }
  search(char, now = Date.now()) {
    this.leaveShown();
    if (this.levels.length)
      this.current.search(char, now);
    else
      super.search(char, now);
  }
  searching(now = Date.now()) {
    return this.current === this ? super.searching(now) : this.current.searching(now);
  }
  expand(depth = this.depth) {
    if (!this.state.open || depth > this.levels.length)
      return;
    this.levels.length = depth;
    const item = this.focused;
    if (!item?.items || item.disabled) {
      this.update({});
      return;
    }
    const level = new Level(item.items, -1, () => this.update({}));
    if (level.first < 0) {
      this.update({});
      return;
    }
    level.state.active = level.first;
    this.levels.push(level);
    this.update({});
  }
  collapse() {
    if (!this.levels.pop())
      return false;
    this.update({});
    return true;
  }
  focus(depth, index) {
    if (!this.state.open || depth > this.levels.length)
      return;
    const level = depth ? this.levels[depth - 1] : this;
    const item = level.state.options[index];
    if (!item || item.disabled)
      return;
    this.levels.length = depth;
    level.state.active = index;
    this.update({});
  }
  point(depth, index) {
    if (!this.state.open || depth > this.levels.length)
      return;
    const level = depth ? this.levels[depth - 1] : this;
    if (level.state.active === index && this.levels.length > depth) {
      if (this.depth === depth)
        return;
      this.levels.length = depth + 1;
      this.levels[depth].state.active = -1;
      this.update({});
      return;
    }
    this.focus(depth, index);
  }
  peek(depth) {
    if (!this.state.open || depth !== this.depth || this.levels.length > depth)
      return;
    const item = this.focused;
    if (!item?.items || item.disabled)
      return;
    const level = new Level(item.items, -1, () => this.update({}));
    if (level.first < 0)
      return;
    this.levels.push(level);
    this.update({});
  }
  choose(index, depth = this.levels.length) {
    if (!this.state.open)
      return;
    if (index !== undefined) {
      const level = depth ? this.levels[depth - 1] : this;
      if (!level?.state.options[index] || level.state.options[index].disabled)
        return;
      this.focus(depth, index);
    } else if (depth !== this.levels.length)
      return;
    const item = this.focused;
    if (!item || item.disabled)
      return;
    if (item.items) {
      this.expand();
      return;
    }
    if (!item.keepOpen)
      this.close();
    this.notify("action", item.value);
  }
  update(patch) {
    Object.assign(this.state, patch);
    this.state.submenus = this.levels.map((l) => ({ options: l.state.options, active: l.state.active }));
    this.notify();
  }
}

// components/others/menu/element.ts
var ATTRIBUTES = ["value", "label", "disabled", "selected", "supporting", "slot", "data-supporting", "data-tone", "data-check", "data-keep-open"];
function readMenu(host) {
  const sources = new Map;
  const walk = (container, group) => [...container.children].flatMap((child) => {
    if (child instanceof HTMLOptionElement) {
      const item = {
        value: child.value,
        label: child.label,
        group: group.label,
        disabled: child.disabled || group.disabled,
        supporting: child.dataset.supporting ?? "",
        check: group.check,
        checked: !!group.check && child.hasAttribute("selected"),
        keepOpen: group.keepOpen,
        items: null,
        ...child.dataset.tone === "error" ? { tone: "error" } : {}
      };
      sources.set(item, child);
      return [item];
    }
    if (child.localName === host.localName) {
      const disabled = child.hasAttribute("disabled") || group.disabled;
      const item = {
        value: "",
        label: child.getAttribute("label") ?? "",
        group: group.label,
        disabled,
        supporting: child.getAttribute("supporting") ?? "",
        check: "",
        checked: false,
        keepOpen: false,
        items: walk(child, { label: "", check: "", keepOpen: false, disabled })
      };
      sources.set(item, child);
      return [item];
    }
    if (!(child instanceof HTMLOptGroupElement))
      return [];
    const disabled = child.disabled || group.disabled;
    const check = child.dataset.check, keepOpen = child.hasAttribute("data-keep-open");
    return walk(child, { label: child.label, check: check === "single" || check === "multiple" ? check : "", keepOpen, disabled });
  });
  return { items: walk(host, { label: "", check: "", keepOpen: false, disabled: false }), sources };
}
var HOVER_DELAY = 150;
var GRACE = 300;

class MenuElement extends FacetElement {
  static properties = {
    disabled: { type: Boolean, reflect: true }
  };
  behavior = new MenuBehavior((reaction, value) => {
    this.requestUpdate();
    this.sync();
    if (reaction)
      this.dispatchEvent(new CustomEvent(reaction, { detail: { value }, bubbles: true, composed: true }));
  });
  observer;
  sources = new Map;
  copies = new WeakMap;
  hoverTimer;
  pointed;
  grace;
  constructor() {
    super();
    this.disabled = false;
    this.addEventListener("focusout", (e) => {
      const to = e.relatedTarget;
      if (!this.contains(to) && document.hasFocus())
        this.behavior.close();
    });
  }
  connectedCallback() {
    super.connectedCallback();
    if (this.isSubmenu)
      return;
    const read = () => {
      const { items, sources } = readMenu(this);
      this.sources = sources;
      this.copies = new WeakMap;
      this.behavior.configure({ options: items });
    };
    this.observer = new MutationObserver(read);
    this.observer.observe(this, { childList: true, subtree: true, characterData: true, attributes: true, attributeFilter: ATTRIBUTES });
    read();
  }
  disconnectedCallback() {
    super.disconnectedCallback();
    this.stopHover();
    this.observer?.disconnect();
    this.behavior.close();
  }
  willUpdate() {
    if (this.behavior.state.disabled !== this.disabled)
      this.behavior.configure({ disabled: this.disabled });
  }
  updated() {
    super.updated();
    this.sync();
  }
  get open() {
    return this.behavior.state.open;
  }
  show() {
    this.act(() => this.behavior.open());
  }
  close() {
    this.behavior.close();
  }
  get isSubmenu() {
    return !!this.parentElement?.closest(this.localName);
  }
  get trigger() {
    return this.querySelector(':scope > [slot="trigger"]');
  }
  get path() {
    const { open, active, submenus } = this.behavior.state;
    return open ? [active, ...submenus.map((s) => s.active)] : [];
  }
  get keyboardPath() {
    const path = this.path;
    return path.at(-1) === -1 ? path.slice(0, -1) : path;
  }
  sync() {
    const list = this.renderRoot?.querySelector('[part="menu"]');
    if (!list)
      return;
    const { open } = this.behavior.state, { trigger } = this, path = this.path;
    if (!open)
      this.stopHover();
    trigger?.setAttribute("aria-haspopup", "menu");
    trigger?.setAttribute("aria-expanded", String(open));
    const expanded = new Set(path.slice(0, -1).map((_, i) => path.slice(0, i + 1).join("-")));
    const focused = this.keyboardPath;
    const submenus = [...list.querySelectorAll('[part~="submenu"]')];
    for (const menu of submenus)
      if (!expanded.has(menu.dataset.path) && menu.matches(":popover-open"))
        menu.hidePopover();
    if (open !== list.matches(":popover-open")) {
      if (!open && list.matches(":focus-within"))
        trigger?.focus();
      if (open)
        list.ariaLabel = trigger?.ariaLabel || trigger?.textContent?.trim() || null;
      if (this.isConnected)
        list.togglePopover(open);
    }
    if (open && this.isConnected) {
      for (const menu of submenus)
        if (expanded.has(menu.dataset.path) && !menu.matches(":popover-open"))
          menu.showPopover();
    }
    const item = open && list.querySelector(`#item-${focused.join("-")}`);
    if (item && !item.matches(":focus"))
      item.focus();
  }
  ariaTargets() {
    return [{ control: this.renderRoot.querySelector('[part="menu"]'), named: false }];
  }
  render() {
    if (this.isSubmenu)
      return A;
    return b`
      <span part="trigger" @mousedown=${(e) => {
      if (this.open)
        e.preventDefault();
    }}
        @click=${() => this.act(() => this.behavior.toggle())} @keydown=${this.onTriggerKey}>
        <slot name="trigger" @slotchange=${() => this.sync()}></slot></span>
      <div part="menu" role="menu" popover="manual" @mousedown=${(e) => e.preventDefault()} @keydown=${this.onKey}>
        ${this.level(this.behavior.state.options, [])}
      </div>`;
  }
  level(items, path) {
    const out = [];
    for (let i = 0;i < items.length; ) {
      const group = items[i].group, first = this.sourceGroup(items[i]);
      const entries = [];
      while (i < items.length && this.sourceGroup(items[i]) === first) {
        entries.push(this.item(items[i], [...path, i]));
        i++;
      }
      out.push(first ? b`<div role="group" aria-label=${group || A}>${group ? b`<div part="group" aria-hidden="true">${group}</div>` : A}${entries}</div>` : entries);
    }
    return out;
  }
  sourceGroup(item) {
    const parent = this.sources.get(item)?.parentElement;
    return parent instanceof HTMLOptGroupElement ? parent : null;
  }
  item(item, path) {
    const id = path.join("-"), depth = path.length - 1, index = path.at(-1);
    const role = item.check === "single" ? "menuitemradio" : item.check === "multiple" ? "menuitemcheckbox" : "menuitem";
    const icon = this.icon(item), submenu = !!item.items;
    const expanded = submenu ? String(this.path.length > path.length && this.path.slice(0, path.length).join("-") === id) : A;
    const entry = b`<div part="option" id="item-${id}" role=${role} tabindex="-1" aria-disabled=${item.disabled}
      aria-checked=${item.check ? String(item.checked) : A} aria-haspopup=${submenu ? "menu" : A} aria-expanded=${expanded}
      aria-labelledby="label-${id}" aria-describedby=${item.supporting ? `supporting-${id}` : A} data-tone=${item.tone ?? A}
      class="${item.check ? "checkable" : ""} ${icon ? "has-icon" : ""} ${submenu ? "has-submenu" : ""} ${item.supporting ? "two-line" : ""}"
      style=${submenu ? `anchor-name: --item-${id}` : A}
      @click=${() => this.behavior.choose(index, depth)}
      @pointermove=${(e) => this.onPointer(e, depth, index, id)} @pointerleave=${(e) => this.onLeave(e, depth, id)}>
      ${item.check ? b`<span part="check" aria-hidden="true">${item.checked ? b`<svg viewBox="0 0 24 24">${this.icons.check}</svg>` : A}</span>` : A}
      ${icon ? b`<span part="icon" aria-hidden="true">${icon}</span>` : A}
      <span part="text"><span part="label" id="label-${id}">${item.label}</span>${item.supporting ? b`<span part="supporting" id="supporting-${id}">${item.supporting}</span>` : A}</span>
      ${submenu ? b`<span part="arrow" aria-hidden="true"><svg viewBox="0 0 24 24">${this.icons.submenu}</svg></span>` : A}
    </div>`;
    if (!item.items)
      return entry;
    return b`<div role="none">${entry}<div part="menu submenu" role="menu" popover="manual" data-path=${id}
      aria-label=${item.label} style="position-anchor: --item-${id}">${this.level(item.items, path)}</div></div>`;
  }
  icon(item) {
    const source = this.sources.get(item);
    if (!source)
      return null;
    let copies = this.copies.get(source);
    if (!copies) {
      const own = source instanceof HTMLOptionElement ? [...source.children] : [...source.children].filter((c) => c.slot === "icon");
      copies = own.map((c) => c.cloneNode(true));
      this.copies.set(source, copies);
    }
    return copies.length ? copies : null;
  }
  stopHover() {
    clearTimeout(this.hoverTimer);
    clearTimeout(this.grace?.timer);
    this.grace = undefined;
  }
  onPointer(e, depth, index, id) {
    if (e.pointerType === "touch")
      return;
    const { grace } = this;
    if (grace && grace.depth === depth) {
      const left = grace.until - Date.now();
      if (left > 0 && towards({ x: e.clientX, y: e.clientY }, grace.from, grace.a, grace.b)) {
        clearTimeout(grace.timer);
        grace.timer = setTimeout(() => this.enter(depth, index, id), left);
        return;
      }
    }
    if (this.pointed !== id)
      this.enter(depth, index, id);
  }
  enter(depth, index, id) {
    this.stopHover();
    this.pointed = id;
    this.behavior.point(depth, index);
    this.hoverTimer = setTimeout(() => this.behavior.peek(depth), HOVER_DELAY);
  }
  onLeave(e, depth, id) {
    if (e.pointerType === "touch")
      return;
    clearTimeout(this.hoverTimer);
    this.pointed = undefined;
    const menu = this.renderRoot.querySelector(`[data-path="${id}"]`);
    if (!menu?.matches(":popover-open"))
      return;
    const r = menu.getBoundingClientRect(), x = r.left >= e.clientX ? r.left : r.right;
    this.grace = { depth, from: { x: e.clientX, y: e.clientY }, a: new DOMPoint(x, r.top), b: new DOMPoint(x, r.bottom), until: Date.now() + GRACE };
  }
  act(action) {
    this.willUpdate();
    action();
  }
  onTriggerKey(e) {
    if (e.key !== "ArrowDown" && e.key !== "ArrowUp")
      return;
    e.preventDefault();
    this.show();
    if (e.key === "ArrowUp")
      this.behavior.move(Infinity);
  }
  onKey(e) {
    const b = this.behavior;
    const rtl = getComputedStyle(this).direction === "rtl";
    const [inward, outward] = rtl ? ["ArrowLeft", "ArrowRight"] : ["ArrowRight", "ArrowLeft"];
    const keys = {
      ArrowDown: () => b.move(1),
      ArrowUp: () => b.move(-1),
      Home: () => b.move(-Infinity),
      End: () => b.move(Infinity),
      Enter: () => b.choose(),
      " ": () => b.choose(),
      Tab: () => b.close(),
      Escape: () => {
        if (!b.collapse())
          b.close();
      },
      [inward]: () => {
        if (b.focused?.items)
          b.expand();
      },
      [outward]: () => {
        b.collapse();
      }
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

// components/others/menu/frame.ts
var menuFrame = (d) => i3`
  [part="option"] { gap: ${px(d.gap)}; }
  [part="option"].two-line { height: auto; min-height: ${px(d.itemHeight)}; padding-block: 4px; box-sizing: border-box; }
  [part="check"], [part="icon"], [part="arrow"] { display: flex; flex: none; width: ${px(d.iconSize)}; height: ${px(d.iconSize)}; }
  [part="check"] svg, [part="arrow"] svg, [part="icon"] > * { width: 100%; height: 100%; fill: currentColor; }
  [part="text"] { display: flex; flex-direction: column; flex: 1; min-width: 0; }
  [part="label"], [part="supporting"] { overflow: hidden; text-overflow: ellipsis; }
  [part="supporting"] { font-size: ${px(d.supportingSize)}; font-weight: 400; }
  [part="arrow"] { margin-inline-start: auto; }
  [part="arrow"]:dir(rtl) { scale: -1 1; }
  /* Beside its item, with its first item at the height of it, or on the other side, or upward, where the window ends. */
  [part~="submenu"] {
    position-area: self-inline-end span-self-block-end; margin: calc(-1 * ${px(d.menuPadding)}) 0;
    position-try-fallbacks: flip-inline, flip-block, flip-block flip-inline;
  }
`;

// components/others/menu/renderers/compact.ts
var d = design_compact_default.sizes.default;
var { menu } = design_compact_default.variants;

class H5Menu2 extends MenuElement {
  icons = { check: icons.check, submenu: icons.next };
  static styles = [compactMenuStyles(d, menu), menuFrame(d), i3`
    :host { display: inline-block; vertical-align: middle; font-family: ${font}; }
    [part="trigger"] { display: inline-flex; anchor-name: --field; }
    /* The height limit leaves enough room either below or above the trigger. */
    [part~="menu"] { min-width: ${px(d.minWidth)}; max-height: min(${px(d.menuMaxHeight)}, 50dvh - 24px); }
    [part="option"] { outline: none; }
    [part="option"]:focus-visible, [part="option"][aria-expanded="true"] { background: ${color(menu.active)}; }
    [part="supporting"] { color: ${color(menu.supporting)}; }
    /* An action that destroys (ADR 035): its label and icon. */
    [part="option"][data-tone="error"] { color: ${color(menu.error)}; }
    @media (forced-colors: active) { [part="option"]:focus-visible { outline: 2px solid Highlight; outline-offset: -2px; } }
  `];
}
customElements.define("h5-menu", H5Menu2);

export { H5Menu2 };
