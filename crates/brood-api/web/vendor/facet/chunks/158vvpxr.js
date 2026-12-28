import {
  i3,
  b,
  A,
  i4,
  FacetElement,
  px,
  color,
  font
} from "./jpbq8dsq.js";
import {
  icons
} from "./av7xs81f.js";
// components/navigation/entry-list/spec/design.compact.json
var design_compact_default = {
  sizes: { default: { paddingInline: 8, paddingBlock: 6, lineGap: 2, tagGap: 6, radius: 6, indicator: 2, actionsGap: 2, indent: 12, chevron: 16, titleSize: 13, titleLine: 18, supportingSize: 12, supportingLine: 16, figuresSize: 11, figuresLine: 16, gap: 2, headingSize: 12, headingLine: 16, headingPadding: 8 } },
  variants: {
    entry: { title: "on-surface", supporting: "on-surface-muted", figures: "on-surface-muted", current: "fill", onCurrent: "on-surface", indicator: "accent", focus: "accent", heading: "on-surface-muted" }
  },
  minTouchTarget: 24,
  anatomy: [
    { name: "Entry", part: "entry", side: "left", ring: true },
    { name: "Title", part: "title", side: "top" },
    { name: "Tag (optional)", part: "tag", side: "top" },
    { name: "Second line (optional)", part: "supporting", side: "right" },
    { name: "Figures (optional)", part: "figures", side: "bottom" },
    { name: "Actions (optional)", part: "actions", side: "right" },
    { name: "Group heading", part: "heading", side: "left" }
  ],
  measurements: [
    { name: "Left padding", size: "paddingInline", from: "entry.left", to: "title.left", side: "top", zone: true },
    { name: "Top padding", size: "paddingBlock", from: "entry.top", to: "title.top", side: "left", zone: true },
    { name: "Gap to the tag", size: "tagGap", from: "title.right", to: "tag.left", side: "top", zone: true },
    { name: "Title font size", size: "titleSize", part: "title", style: "font-size" },
    { name: "Second line font size", size: "supportingSize", part: "supporting", style: "font-size" },
    { name: "Figures font size", size: "figuresSize", part: "figures", style: "font-size" },
    { name: "Corner radius", size: "radius", part: "entry", style: "border-top-left-radius" }
  ],
  states: { enabled: "Title, second line and figures in the text sizes of compact, as the entries of a sidebar. The tag beside the title, the actions at the end", hovered: "8 % of the title color", focused: "Inner focus ring of 2 px in accent, for keyboard focus only", toggled: "The current entry on the fill, with a bar of 2 px in accent at its start" }
};

// components/navigation/entry-list/behavior.ts
var STEPS = { ArrowDown: 1, ArrowUp: -1, Home: -Infinity, End: Infinity };

class EntryListBehavior {
  place = null;
  move(key, index, count) {
    const step = STEPS[key];
    if (step === undefined || !count)
      return -1;
    return Math.min(count - 1, Math.max(0, index + step));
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
var ENTRY = "h5-entry";
var GROUP = "h5-entry-group";
var currentConverter = { fromAttribute: readCurrent, toAttribute: (v) => v === true ? "" : v || null };

class EntryListElement extends FacetElement {
  static properties = { label: {} };
  behavior = new EntryListBehavior;
  observer = new MutationObserver(() => this.keep());
  outside = (e) => {
    if (!e.composedPath().includes(this))
      this.behavior.place = null;
  };
  constructor() {
    super();
    this.label = "";
    this.internals.role = "list";
    this.addEventListener("keydown", (e) => this.onKey(e));
    this.addEventListener("focusin", (e) => this.onFocus(e));
  }
  connectedCallback() {
    super.connectedCallback();
    this.observer.observe(this, { childList: true, subtree: true });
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
  }
  get entries() {
    return [...this.querySelectorAll(ENTRY)];
  }
  get stops() {
    return [...this.querySelectorAll(`${ENTRY}, ${GROUP}`)].filter((e) => {
      if (e instanceof EntryGroupElement)
        return e.foldable;
      const group = e.closest(GROUP);
      return e instanceof EntryElement && !group?.folded;
    });
  }
  onFocus(e) {
    const entry = e.composedPath().find((n) => n instanceof EntryElement);
    if (entry)
      this.behavior.place = { value: entry.value, index: this.entries.indexOf(entry) };
  }
  onKey(e) {
    if (!Object.hasOwn(STEPS, e.key) || e.altKey || e.ctrlKey || e.metaKey)
      return;
    const from = e.composedPath()[0];
    if (!(from instanceof HTMLElement))
      return;
    const part = from.getAttribute("part")?.split(" ")[0], host = from.getRootNode().host;
    if (!(part === "main" && host instanceof EntryElement || part === "heading" && host instanceof EntryGroupElement))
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
  static shadowRootOptions = { ...i4.shadowRootOptions, delegatesFocus: true };
  static properties = {
    value: { reflect: true },
    href: { reflect: true },
    target: { reflect: true },
    current: { reflect: true, converter: currentConverter },
    level: { type: Number, reflect: true }
  };
  filled = new Set;
  constructor() {
    super();
    this.value = "";
    this.href = null;
    this.target = null;
    this.current = false;
    this.level = null;
    this.internals.role = "listitem";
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
      ${this.href !== null ? b`<a part="main" href=${this.href} target=${this.target || A} aria-current=${current} aria-describedby=${description} @click=${this.onClick}>${content}</a>` : b`<button part="main" type="button" aria-current=${current} aria-describedby=${description} @click=${this.onClick}>${content}</button>`}
      ${line("supporting", "supporting")}${line("figures", "figures")}</div>
      <span part="actions" ?hidden=${!this.filled.has("actions")}><slot name="actions" @slotchange=${this.onSlot}></slot></span></div>`;
  }
}

class EntryGroupElement extends FacetElement {
  static properties = {
    label: {},
    foldable: { type: Boolean, reflect: true },
    open: { type: Boolean, reflect: true },
    holding: { state: true }
  };
  observer = new MutationObserver(() => this.watch());
  constructor() {
    super();
    this.label = "";
    this.foldable = false;
    this.open = false;
    this.holding = false;
    this.internals.role = "listitem";
  }
  connectedCallback() {
    super.connectedCallback();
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
  focus(options) {
    const heading = this.renderRoot.querySelector('button[part~="heading"]');
    if (heading)
      heading.focus(options);
    else
      super.focus(options);
  }
  watch() {
    this.holding = [...this.querySelectorAll(ENTRY)].some((e) => e.current);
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
    return b`<button part=${marked ? "heading current" : "heading"} id="heading" type="button" aria-expanded=${String(this.open)}
        aria-controls="entries" aria-current=${marked ? "true" : A} @click=${this.onToggle}>
        <svg part="chevron" viewBox="0 0 24 24" aria-hidden="true">${this.chevron}</svg><span part="label" id="label">${this.label}</span>${count}</button>
      <div part="entries" id="entries" role="list" aria-labelledby="label" ?hidden=${this.folded}><slot></slot></div>`;
  }
}

// components/navigation/entry-list/frame.ts
var entryListFrame = (gap) => i3`
  :host { display: flex; flex-direction: column; gap: ${px(gap)}; min-width: 0; }
  :host([hidden]) { display: none; }
`;
var entryGroupFrame = (d, c, color) => i3`
  :host { display: block; min-width: 0; }
  :host([hidden]) { display: none; }
  [part~="heading"] {
    position: relative; box-sizing: border-box; display: flex; align-items: center; gap: ${px(d.headingPadding / 2)}; width: 100%; min-width: 0;
    margin: 0; padding: ${px(d.headingPadding)}; border: 0; border-radius: ${px(d.radius)}; background: none; text-align: start;
    font: inherit; font-size: ${px(d.headingSize)}; line-height: ${px(d.headingLine)}; color: ${color(c.heading)};
  }
  [part="label"] { min-width: 0; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  [part="count"] { flex: none; margin-inline-start: auto; font-variant-numeric: tabular-nums; }
  button[part~="heading"] { cursor: pointer; }
  button[part~="heading"]:hover { background: color-mix(in srgb, ${color(c.title)} 8%, transparent); }
  button[part~="heading"]:focus { outline: none; }
  button[part~="heading"]:focus-visible { outline: 2px solid ${color(c.focus)}; outline-offset: -2px; }
  [part="chevron"] { flex: none; width: ${px(d.chevron)}; height: ${px(d.chevron)}; fill: currentColor; transition: transform 120ms; }
  :host(:not([open])) [part="chevron"] { transform: rotate(-90deg); }
  :host(:not([open]):dir(rtl)) [part="chevron"] { transform: rotate(90deg); }
  [part~="current"], [part~="current"]:hover { background: ${color(c.current)}; color: ${color(c.onCurrent)}; }
  [part~="current"]::before {
    content: ""; position: absolute; inset-block: ${px(d.paddingBlock)}; inset-inline-start: 0; width: ${px(d.indicator)}; background: ${color(c.indicator)};
  }
  [part="entries"] { display: flex; flex-direction: column; gap: ${px(d.gap)}; }
  [hidden] { display: none !important; }
  @media (prefers-reduced-motion: reduce) { [part="chevron"] { transition: none; } }
  @media (forced-colors: active) {
    button[part~="heading"] { color: ButtonText; }
    [part~="current"] { outline: 2px solid Highlight; outline-offset: -2px; }
    [part~="current"]::before { background: Highlight; }
    button[part~="heading"]:focus-visible { outline-color: Highlight; }
  }
`;
var entryFrame = (d, c, color) => i3`
  :host { display: block; min-width: 0; }
  :host([hidden]) { display: none; }
  [part~="entry"] { position: relative; display: flex; align-items: center; min-width: 0; border-radius: ${px(d.radius)}; }
  [part~="entry"]:hover { background: color-mix(in srgb, ${color(c.title)} 8%, transparent); }
  [part~="current"], [part~="current"]:hover { background: ${color(c.current)}; }
  [part~="current"]::before {
    content: ""; position: absolute; inset-block: ${px(d.paddingBlock)}; inset-inline-start: 0; width: ${px(d.indicator)}; background: ${color(c.indicator)};
  }
  [part="body"] {
    flex: 1; display: flex; flex-direction: column; gap: ${px(d.lineGap)}; min-width: 0; padding: ${px(d.paddingBlock)} ${px(d.paddingInline)};
    /* An entry with a level is set in by a step per level below the first (#53). */
    padding-inline-start: calc(${px(d.paddingInline)} + var(--h5-entry-level, 0) * ${px(d.indent)});
  }
  [part="main"] {
    display: flex; align-items: center; gap: ${px(d.tagGap)}; min-width: 0; margin: 0; padding: 0; border: 0; background: none; color: inherit;
    font: inherit; text-align: start; text-decoration: none; cursor: pointer;
  }
  [part="main"]::after { content: ""; position: absolute; inset: 0; border-radius: inherit; }
  [part="main"]:focus { outline: none; }
  [part~="entry"]:has([part="main"]:focus-visible) { outline: 2px solid ${color(c.focus)}; outline-offset: -2px; }
  [part="title"] {
    min-width: 0; overflow: hidden; text-overflow: ellipsis; white-space: nowrap;
    font-size: ${px(d.titleSize)}; line-height: ${px(d.titleLine)}; color: ${color(c.title)};
  }
  [part="tag"] { flex: none; display: inline-flex; }
  [part="supporting"], [part="figures"] { display: block; min-width: 0; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  [part="supporting"] { font-size: ${px(d.supportingSize)}; line-height: ${px(d.supportingLine)}; color: ${color(c.supporting)}; }
  [part="figures"] { font-size: ${px(d.figuresSize)}; line-height: ${px(d.figuresLine)}; color: ${color(c.figures)}; font-variant-numeric: tabular-nums; }
  [part~="current"] :is([part="title"], [part="supporting"], [part="figures"]) { color: ${color(c.onCurrent)}; }
  [part="actions"] { position: relative; flex: none; display: flex; align-items: center; gap: ${px(d.actionsGap)}; padding-inline-end: ${px(d.paddingInline / 2)}; }
  [hidden] { display: none !important; }
  @media (forced-colors: active) {
    /* The colors are forced, also those of the tags of the page; the current entry keeps its mark by an outline. */
    [part~="current"] { outline: 2px solid Highlight; outline-offset: -2px; }
    [part~="current"]::before { background: Highlight; }
    [part~="entry"]:has([part="main"]:focus-visible) { outline-color: Highlight; }
  }
`;

// components/navigation/entry-list/renderers/compact.ts
var d = design_compact_default.sizes.default;
var { entry } = design_compact_default.variants;

class H5EntryList2 extends EntryListElement {
  static styles = [entryListFrame(d.gap)];
}

class H5Entry2 extends EntryElement {
  static styles = [entryFrame(d, entry, color), i3`
    :host { font-family: ${font}; }
    [part="title"] { font-weight: 500; }
  `];
}

class H5EntryGroup2 extends EntryGroupElement {
  chevron = icons.chevronDown;
  static styles = [entryGroupFrame(d, entry, color), i3`
    :host { font-family: ${font}; }
    [part="heading"] { font-weight: 600; }
  `];
}
customElements.define("h5-entry-list", H5EntryList2);
customElements.define("h5-entry", H5Entry2);
customElements.define("h5-entry-group", H5EntryGroup2);
export { H5EntryList2, H5Entry2, H5EntryGroup2 };
