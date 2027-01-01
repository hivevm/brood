import {
  install,
  b,
  A,
  i3,
  entryListHeadless,
  entryHeadless,
  entryGroupHeadless,
  compact,
  FacetElement
} from "./qe1tmd43.js";
import {
  iconOr
} from "./zcpxxb6k.js";

// components/navigation/entry-list/behavior.ts
var STEPS = { ArrowDown: 1, ArrowUp: -1, Home: -Infinity, End: Infinity };

class EntryListBehavior {
  place = null;
  stop = null;
  current = null;
  move(key, index, count) {
    const step = STEPS[key];
    if (step === undefined || !count)
      return -1;
    return Math.min(count - 1, Math.max(0, index + step));
  }
  rove(places, current, inside) {
    if (!places.length)
      return -1;
    if (current !== this.current) {
      this.current = current;
      if (current !== null && !inside)
        this.stop = null;
    }
    const kept = this.stop === null ? -1 : places.findIndex((p) => p.key === this.stop);
    if (kept >= 0)
      return kept;
    this.stop = null;
    return Math.max(0, places.findIndex((p) => p.current));
  }
  restore(values) {
    if (!this.place || !values.length)
      return -1;
    const same = this.place.value ? values.indexOf(this.place.value) : -1;
    return same >= 0 ? same : Math.min(this.place.index, values.length - 1);
  }
}
function readCurrent(attribute) {
  if (attribute === null || attribute === "false")
    return false;
  return attribute === "" || attribute === "true" ? true : attribute;
}
function depth(level) {
  const n = Math.round(Number(level));
  return level === null || level === undefined || !Number.isFinite(n) ? null : Math.min(6, Math.max(1, n));
}

// components/navigation/entry-list/element.ts
var LIST = "h5-entry-list";
var ENTRY = "h5-entry";
var GROUP = "h5-entry-group";
var PLACES = new WeakMap;
var placeCount = 0;
var currentConverter = { fromAttribute: readCurrent, toAttribute: (v) => v === true ? "" : v || null };

class EntryListElement extends FacetElement {
  static component = "entry-list";
  static styles = entryListHeadless;
  static properties = { label: {}, roving: { type: Boolean, reflect: true } };
  behavior = new EntryListBehavior;
  observer = new MutationObserver((records) => {
    if (records.some((m) => m.type === "childList"))
      this.keep();
    this.requestRove();
  });
  stopAt = null;
  roveDue = false;
  outside = (e) => {
    if (!e.composedPath().includes(this))
      this.behavior.place = null;
  };
  constructor() {
    super();
    this.label = "";
    this.roving = false;
    this.internals.role = "list";
    this.addEventListener("keydown", (e) => this.onKey(e));
    this.addEventListener("focusin", (e) => this.onFocus(e));
  }
  connectedCallback() {
    super.connectedCallback();
    this.observer.observe(this, { childList: true, subtree: true, attributes: true, attributeFilter: ["current", "value", "label", "open", "foldable", "hidden"] });
    this.requestRove();
    document.addEventListener("focusin", this.outside);
    document.addEventListener("pointerdown", this.outside);
  }
  disconnectedCallback() {
    super.disconnectedCallback();
    this.observer.disconnect();
    document.removeEventListener("focusin", this.outside);
    document.removeEventListener("pointerdown", this.outside);
  }
  willUpdate(changed) {
    if (changed.has("label"))
      this.internals.ariaLabel = this.label || null;
    if (changed.has("roving"))
      this.requestRove();
  }
  get entries() {
    return [...this.querySelectorAll(ENTRY)].filter((e) => this.owns(e));
  }
  owns(e) {
    return e.closest(LIST) === this;
  }
  get stops() {
    return [...this.querySelectorAll(`${ENTRY}, ${GROUP}`)].filter((e) => {
      if (!this.owns(e) || e.hidden)
        return false;
      if (e instanceof EntryGroupElement)
        return e.foldable;
      const group = e.closest(GROUP);
      return e instanceof EntryElement && !group?.folded;
    });
  }
  onFocus(e) {
    const entry = e.composedPath().find((n) => n instanceof EntryElement);
    if (entry && !this.owns(entry))
      return;
    if (entry)
      this.behavior.place = { value: entry.value, index: this.entries.indexOf(entry) };
    const place = entry ?? e.composedPath().find((n) => n instanceof EntryGroupElement);
    const stops = this.stops, index = place ? stops.indexOf(place) : -1;
    if (!this.roving || index < 0)
      return;
    this.behavior.stop = this.stopKey(place);
    this.rove();
  }
  requestRove() {
    if (this.roveDue)
      return;
    this.roveDue = true;
    queueMicrotask(() => {
      this.roveDue = false;
      this.rove();
    });
  }
  stopKey(place) {
    if (place instanceof EntryElement && place.value)
      return `entry ${place.value}`;
    if (place instanceof EntryGroupElement && place.label)
      return `group ${place.label}`;
    let id = PLACES.get(place);
    if (id === undefined)
      PLACES.set(place, id = ++placeCount);
    return `element ${id}`;
  }
  rove() {
    const all = [...this.querySelectorAll(`${ENTRY}, ${GROUP}`)].filter((p) => (p instanceof EntryElement || p instanceof EntryGroupElement) && this.owns(p));
    if (!this.roving) {
      this.stopAt = null;
      for (const place of all)
        place.away = false;
      return;
    }
    const stops = this.stops, group = this.stopAt?.closest(GROUP);
    if (this.stopAt instanceof EntryElement && group?.folded && stops.includes(group))
      this.behavior.stop = this.stopKey(group);
    const places = stops.map((p) => ({ key: this.stopKey(p), current: p instanceof EntryElement ? !!p.current : p.folded && p.holds }));
    const current = this.entries.find((e) => e.current);
    const key = current ? this.stopKey(current) : null;
    this.stopAt = stops[this.behavior.rove(places, key, this.matches(":focus-within"))] ?? null;
    for (const place of all)
      place.away = place !== this.stopAt;
  }
  onKey(e) {
    if (!Object.hasOwn(STEPS, e.key) || e.altKey || e.ctrlKey || e.metaKey)
      return;
    const from = e.composedPath()[0];
    if (!(from instanceof HTMLElement))
      return;
    const part = from.getAttribute("part")?.split(" ")[0], host = from.getRootNode().host;
    if (!(part === "main" && host instanceof EntryElement || part === "heading" && host instanceof EntryGroupElement) || !this.owns(host))
      return;
    const stops = this.stops, next = this.behavior.move(e.key, stops.indexOf(host), stops.length);
    if (next < 0)
      return;
    e.preventDefault();
    stops[next].focus();
  }
  async keep() {
    const free = () => !document.activeElement || document.activeElement === document.body;
    if (!this.behavior.place || !free())
      return;
    const entries = this.entries, index = this.behavior.restore(entries.map((e) => e.value)), entry = entries[index];
    if (!entry)
      return;
    await entry.updateComplete;
    if (free() && entry.isConnected)
      entry.focus();
  }
  render() {
    return b`<slot></slot>`;
  }
}

class EntryElement extends FacetElement {
  static component = "entry";
  static styles = entryHeadless;
  static shadowRootOptions = { ...i3.shadowRootOptions, delegatesFocus: true };
  static properties = {
    value: { reflect: true },
    href: { reflect: true },
    target: { reflect: true },
    current: { reflect: true, converter: currentConverter },
    level: { type: Number, reflect: true },
    away: { state: true }
  };
  filled = new Set;
  constructor() {
    super();
    this.value = "";
    this.href = null;
    this.target = null;
    this.current = false;
    this.level = null;
    this.away = false;
    this.internals.role = "listitem";
  }
  connectedCallback() {
    super.connectedCallback();
    this.closest(LIST)?.requestRove?.();
  }
  updated(changed) {
    super.updated(changed);
    if (!changed.has("away"))
      return;
    if (this.away)
      this.setAttribute("tabindex", "-1");
    else if (changed.get("away"))
      this.removeAttribute("tabindex");
  }
  willUpdate(changed) {
    if (changed.has("level")) {
      const level = depth(this.level);
      this.internals.ariaLevel = level === null ? null : String(level);
    }
  }
  onSlot(e) {
    const slot = e.target, had = this.filled.has(slot.name);
    const has = slot.assignedNodes({ flatten: true }).some((n) => n.nodeType === Node.ELEMENT_NODE || n.textContent.trim());
    if (has === had)
      return;
    if (has)
      this.filled.add(slot.name);
    else
      this.filled.delete(slot.name);
    this.requestUpdate();
  }
  onClick(e) {
    const go = this.dispatchEvent(new CustomEvent("action", { detail: { value: this.value }, bubbles: true, composed: true, cancelable: true }));
    if (!go)
      e.preventDefault();
  }
  render() {
    const line = (name, part) => b`<span part=${part} id=${part} ?hidden=${!this.filled.has(name)}><slot name=${name} @slotchange=${this.onSlot}></slot></span>`;
    const content = b`<span part="title"><slot @slotchange=${this.onSlot}></slot></span>${line("tag", "tag")}`;
    const description = ["supporting", "figures"].filter((s) => this.filled.has(s)).join(" ") || A;
    const current = this.current === true ? this.href !== null ? "page" : "true" : this.current || A;
    return b`<div part=${this.current ? "entry current" : "entry"} style=${depth(this.level) ? `--h5-entry-level: ${depth(this.level) - 1}` : A}><div part="body">
      <span part="icon" aria-hidden="true" ?hidden=${!this.filled.has("icon")}><slot name="icon" @slotchange=${this.onSlot}></slot></span><div class="lines">
      ${this.href !== null ? b`<a part="main" href=${this.href} target=${this.target || A} aria-current=${current} aria-describedby=${description} @click=${this.onClick}>${content}</a>` : b`<button part="main" type="button" aria-current=${current} aria-describedby=${description} @click=${this.onClick}>${content}</button>`}
      ${line("supporting", "supporting")}${line("figures", "figures")}</div></div>
      <span part="actions" ?hidden=${!this.filled.has("actions")}><slot name="actions" @slotchange=${this.onSlot}></slot></span></div>`;
  }
}

class EntryGroupElement extends FacetElement {
  static component = "entry-group";
  static styles = entryGroupHeadless;
  static properties = {
    label: { reflect: true },
    foldable: { type: Boolean, reflect: true },
    open: { type: Boolean, reflect: true },
    holding: { state: true },
    away: { state: true }
  };
  observer = new MutationObserver(() => this.watch());
  constructor() {
    super();
    this.label = "";
    this.foldable = false;
    this.open = false;
    this.holding = false;
    this.away = false;
    this.internals.role = "listitem";
  }
  connectedCallback() {
    super.connectedCallback();
    this.closest(LIST)?.requestRove?.();
    this.observer.observe(this, { childList: true, subtree: true, attributes: true, attributeFilter: ["current"] });
    this.watch();
  }
  disconnectedCallback() {
    super.disconnectedCallback();
    this.observer.disconnect();
  }
  get folded() {
    return this.foldable && !this.open;
  }
  get holds() {
    return [...this.querySelectorAll(ENTRY)].some((e) => e.current);
  }
  focus(options) {
    const heading = this.renderRoot.querySelector('button[part~="heading"]');
    if (heading)
      heading.focus(options);
    else
      super.focus(options);
  }
  watch() {
    this.holding = this.holds;
  }
  onToggle() {
    this.open = !this.open;
    this.emit("toggle");
  }
  updated(changed) {
    super.updated(changed);
    if ((changed.has("open") || changed.has("foldable")) && this.folded && this.contains(document.activeElement))
      this.focus();
  }
  render() {
    const count = b`<span part="count"><slot name="count"></slot></span>`;
    if (!this.foldable) {
      return b`<div part="heading" id="heading"><span part="label" id="label">${this.label}</span>${count}</div>
        <div part="entries" role="list" aria-labelledby="label"><slot></slot></div>`;
    }
    const marked = this.folded && this.holding;
    return b`<button part=${marked ? "heading current" : "heading"} id="heading" type="button" tabindex=${this.away ? "-1" : A} aria-expanded=${String(this.open)}
        aria-controls="entries" aria-current=${marked ? "true" : A} @click=${this.onToggle}>
        <svg part="chevron" viewBox="0 0 24 24" aria-hidden="true">${iconOr(this.designIcon("chevron"), "▾")}</svg><span part="label" id="label">${this.label}</span>${count}</button>
      <div part="entries" id="entries" role="list" aria-labelledby="label" ?hidden=${this.folded}><slot></slot></div>`;
  }
}

// components/navigation/entry-list/tag.ts
class H5EntryList2 extends EntryListElement {
}

class H5Entry2 extends EntryElement {
}

class H5EntryGroup2 extends EntryGroupElement {
}
customElements.define("h5-entry-list", H5EntryList2);
customElements.define("h5-entry", H5Entry2);
customElements.define("h5-entry-group", H5EntryGroup2);

// dist/browser/facet-compact-0.2.0.entries/entry-list.ts
install(compact);

export { H5EntryList2, H5Entry2, H5EntryGroup2 };
