import {
  b,
  A,
  menuHeadless,
  FacetElement
} from "./qe1tmd43.js";
import {
  c
} from "./he6ez6c7.js";
import {
  ListBehavior
} from "./t95grjeq.js";

// components/others/menu/behavior.ts
var indexOf = (items, key) => key === undefined ? -1 : items.findIndex((o) => o.key === key);
function shortcutOf(items, char) {
  const wanted = char.toLowerCase();
  return items.findIndex((o) => o.shortcut !== "" && o.shortcut.toLowerCase() === wanted);
}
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
    const keys = [this.state.options[this.state.active]?.key, ...this.levels.map((l) => l.state.options[l.state.active]?.key)];
    Object.assign(this.state, patch);
    if (patch.options && keys[0] !== undefined)
      this.state.active = indexOf(patch.options, keys[0]);
    this.settle();
    let items = this.state.options, active = this.state.active;
    const kept = [];
    for (const level of this.levels) {
      const sub = this.state.open ? items[active]?.items : null;
      if (!sub || !sub.some((o) => !o.disabled))
        break;
      level.state.options = sub;
      const key = keys[kept.length + 1];
      if (key !== undefined)
        level.state.active = Math.max(indexOf(sub, key), 0);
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
  open() {
    if (this.state.disabled || this.state.open || !this.shows)
      return;
    this.update({ open: true, active: this.start });
  }
  get shows() {
    return this.enabled.length > 0 || this.state.options.some((o) => o.kind === "line");
  }
  settle() {
    if (this.state.disabled || !this.shows)
      this.close();
    else if (this.state.open && !this.enabled.includes(this.state.active))
      this.update({ active: this.start });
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
  shortcut(char) {
    if (!this.state.open)
      return false;
    this.leaveShown();
    const depth = this.depth, items = this.current.state.options, at = shortcutOf(items, char);
    if (at < 0)
      return false;
    this.choose(at, depth);
    return true;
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
var ATTRIBUTES = ["value", "label", "disabled", "selected", "supporting", "end", "shortcut", "slot", "data-supporting", "data-end", "data-shortcut", "data-tone", "data-check", "data-keep-open"];
var oneChar = (value) => value && [...value].length === 1 && value.trim() ? value : "";
var KEY_NAMES = { "+": "Plus" };
var keys = new WeakMap;
var counted = 0;
var keyOf = (source) => {
  let key = keys.get(source);
  if (!key)
    keys.set(source, key = String(++counted));
  return key;
};
function readMenu(host) {
  const sources = new Map;
  const walk = (container, group) => [...container.children].flatMap((child) => {
    if (child instanceof HTMLParagraphElement || child instanceof HTMLHRElement) {
      const line = child instanceof HTMLParagraphElement;
      const item = {
        value: "",
        label: line ? child.textContent?.trim() ?? "" : "",
        group: group.label,
        disabled: true,
        supporting: "",
        end: "",
        shortcut: "",
        key: keyOf(child),
        kind: line ? "line" : "separator",
        check: "",
        checked: false,
        keepOpen: false,
        items: null
      };
      sources.set(item, child);
      return [item];
    }
    if (child instanceof HTMLOptionElement) {
      const item = {
        value: child.value,
        label: child.label,
        group: group.label,
        disabled: child.disabled || group.disabled,
        supporting: child.dataset.supporting ?? "",
        end: child.dataset.end ?? "",
        shortcut: oneChar(child.dataset.shortcut),
        key: keyOf(child),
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
        end: child.getAttribute("end") ?? "",
        shortcut: oneChar(child.getAttribute("shortcut")),
        key: keyOf(child),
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
  static component = "menu";
  static styles = menuHeadless;
  behavior = new MenuBehavior((reaction, value) => {
    this.requestUpdate();
    if (!this.reading)
      this.sync();
    if (reaction)
      this.dispatchEvent(new CustomEvent(reaction, { detail: { value }, bubbles: true, composed: true }));
  });
  observer;
  reading = false;
  sources = new Map;
  copies = new WeakMap;
  rendering = false;
  hoverTimer;
  pointed;
  lines = new Map;
  announced = "";
  focusWithin = false;
  grace;
  constructor() {
    super();
    this.disabled = false;
    this.addEventListener("focusout", (e) => {
      const to = e.relatedTarget;
      if (!this.rendering && !this.contains(to) && document.hasFocus())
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
      this.reading = true;
      try {
        this.behavior.configure({ options: items });
      } finally {
        this.reading = false;
      }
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
    const { open, options, submenus } = this.behavior.state, path = this.path;
    const lists = open ? [options, ...submenus.map((s) => s.options)] : [];
    const ids = lists.map((_, i) => lists.slice(0, i).map((items, j) => items[path[j]]?.key).join("/"));
    const lines = new Map(lists.map((items, i) => [ids[i], items.filter((o) => o.kind === "line").map((o) => o.label).join(". ")]));
    if (!open)
      this.announced = "";
    for (const [at, text] of lines) {
      const was = this.lines.get(at);
      if (was !== undefined && was !== text)
        this.announced = text;
    }
    this.lines = lines;
  }
  performUpdate() {
    const root = this.renderRoot;
    this.focusWithin = !!root?.querySelector('[part="menu"]')?.contains(root.activeElement);
    this.rendering = true;
    try {
      super.performUpdate();
    } finally {
      this.rendering = false;
    }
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
    const within = this.focusWithin || list.contains(this.renderRoot.activeElement);
    this.focusWithin = false;
    for (const menu of submenus)
      if (!expanded.has(menu.dataset.path) && menu.matches(":popover-open"))
        menu.hidePopover();
    if (open !== list.matches(":popover-open")) {
      if (!open && within)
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
    else if (open && !item && !list.matches(":focus-within"))
      list.focus();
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
      <div part="menu" role="menu" popover="manual" tabindex="-1" aria-describedby=${this.lineIds(this.behavior.state.options, []) || A}
        @mousedown=${(e) => e.preventDefault()} @keydown=${this.onKey}>
        ${this.level(this.behavior.state.options, [])}
      </div>
      <div class="status" role="status">${this.announced}</div>`;
  }
  level(items, path) {
    const out = [];
    for (let i = 0;i < items.length; ) {
      const group = items[i].group, first = this.sourceGroup(items[i]);
      const at = [];
      while (i < items.length && this.sourceGroup(items[i]) === first)
        at.push(i++);
      const entries = c(at, (j) => items[j].key, (j) => this.item(items[j], [...path, j]));
      out.push(first ? b`<div role="group" aria-label=${group || A}>${group ? b`<div part="group" aria-hidden="true">${group}</div>` : A}${entries}</div>` : entries);
    }
    return out;
  }
  lineIds(items, path) {
    return items.flatMap((o, i) => o.kind === "line" ? [`line-${[...path, i].join("-")}`] : []).join(" ");
  }
  sourceGroup(item) {
    const parent = this.sources.get(item)?.parentElement;
    return parent instanceof HTMLOptGroupElement ? parent : null;
  }
  item(item, path) {
    const id = path.join("-"), depth = path.length - 1, index = path.at(-1);
    if (item.kind === "line")
      return b`<div part="line" id="line-${id}" role="none"><span>${item.label}</span></div>`;
    if (item.kind === "separator")
      return b`<div part="separator" role="separator"></div>`;
    const described = [item.supporting ? `supporting-${id}` : "", item.end ? `end-${id}` : ""].filter(Boolean).join(" ");
    const role = item.check === "single" ? "menuitemradio" : item.check === "multiple" ? "menuitemcheckbox" : "menuitem";
    const icon = this.icon(item), submenu = !!item.items;
    const expanded = submenu ? String(this.path.length > path.length && this.path.slice(0, path.length).join("-") === id) : A;
    const entry = b`<div part="option" id="item-${id}" role=${role} tabindex="-1" aria-disabled=${item.disabled}
      aria-checked=${item.check ? String(item.checked) : A} aria-haspopup=${submenu ? "menu" : A} aria-expanded=${expanded}
      aria-labelledby="label-${id}" aria-describedby=${described || A} aria-keyshortcuts=${KEY_NAMES[item.shortcut] ?? (item.shortcut || A)} data-tone=${item.tone ?? A}
      class="${item.check ? "checkable" : ""} ${icon ? "has-icon" : ""} ${submenu ? "has-submenu" : ""} ${item.supporting ? "two-line" : ""}"
      style=${submenu ? `anchor-name: --item-${id}` : A}
      @click=${() => this.behavior.choose(index, depth)}
      @pointermove=${(e) => this.onPointer(e, depth, index, id)} @pointerleave=${(e) => this.onLeave(e, depth, id)}>
      ${item.check ? b`<span part="check" aria-hidden="true">${item.checked ? b`<svg viewBox="0 0 24 24">${this.designIcon("check")}</svg>` : A}</span>` : A}
      ${icon ? b`<span part="icon" aria-hidden="true">${icon}</span>` : A}
      <span part="text"><span part="label" id="label-${id}">${item.label}</span>${item.supporting ? b`<span part="supporting" id="supporting-${id}">${item.supporting}</span>` : A}</span>
      ${item.end ? b`<span part="end" id="end-${id}">${item.end}</span>` : A}
      ${item.shortcut ? b`<span part="shortcut" aria-hidden="true">${item.shortcut}</span>` : A}
      ${submenu ? b`<span part="arrow" aria-hidden="true"><svg viewBox="0 0 24 24">${this.designIcon("submenu")}</svg></span>` : A}
    </div>`;
    if (!item.items)
      return entry;
    return b`<div role="none">${entry}<div part="menu submenu" role="menu" popover="manual" data-path=${id}
      aria-label=${item.label} aria-describedby=${this.lineIds(item.items, path) || A} style="position-anchor: --item-${id}">${this.level(item.items, path)}</div></div>`;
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
    const action = typed ? () => {
      if (!b.shortcut(e.key))
        b.search(e.key);
    } : Object.hasOwn(keys, e.key) ? keys[e.key] : undefined;
    if (!action)
      return;
    action();
    if (e.key === "Tab")
      return;
    e.preventDefault();
    e.stopPropagation();
  }
}

// components/others/menu/tag.ts
class H5Menu2 extends MenuElement {
}
customElements.define("h5-menu", H5Menu2);

export { H5Menu2 };
