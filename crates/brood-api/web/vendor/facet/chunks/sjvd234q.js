import {
  i3,
  b,
  A,
  FacetElement,
  px,
  color,
  font,
  focusRing
} from "./jpbq8dsq.js";
import {
  Texts
} from "./0te2d7wn.js";
import {
  icons
} from "./av7xs81f.js";
// components/navigation/breadcrumbs/spec/design.compact.json
var design_compact_default = {
  sizes: { default: { height: 28, padding: 4, gap: 0, separator: 16, fontSize: 13, lineHeight: 18, radius: 4 } },
  variants: {
    breadcrumbs: { part: "on-surface-muted", current: "on-surface", separator: "on-surface-muted", focus: "accent" }
  },
  minTouchTarget: 24,
  anatomy: [
    { name: "Part", part: "part", side: "top" },
    { name: "Separator", part: "separator", side: "bottom" },
    { name: "Folded parts", part: "more", side: "top" },
    { name: "Current part", part: "current", side: "bottom" }
  ],
  measurements: [
    { name: "Height", size: "height", from: "list.top", to: "list.bottom", side: "left" },
    { name: "Separator", size: "separator", from: "separator.left", to: "separator.right", side: "bottom" },
    { name: "Font size", size: "fontSize", part: "part", style: "font-size" }
  ],
  states: {
    enabled: "The parts in the muted text color, the current one in the text color, a chevron between two parts, as the path above an editor",
    hovered: "In the text color, on 6 % of it",
    focused: "Focus ring of 2 px in accent, for keyboard focus only",
    pressed: "12 % of the text color"
  }
};

// components/navigation/breadcrumbs/behavior.ts
class BreadcrumbsBehavior {
  state = { parts: [], folded: [] };
  configure({ parts }) {
    this.state.parts = parts;
    this.state.folded = [];
  }
  get current() {
    return this.state.parts.length - 1;
  }
  fold({ parts, more, available }) {
    const n = parts.length, sum = (from, to) => parts.slice(from, to).reduce((a, b) => a + b, 0);
    let folded = [];
    if (n >= 3 && sum(0, n) > available) {
      let k = 2;
      while (k < n - 1 && parts[0] + more + sum(k, n) > available)
        k++;
      folded = Array.from({ length: k - 1 }, (_, i) => i + 1);
    }
    this.state.folded = folded;
    return folded;
  }
  actionable(index) {
    return index >= 0 && index < this.current;
  }
}

// components/navigation/breadcrumbs/element.ts
function readParts(host) {
  return [...host.children].flatMap((child) => {
    if (child instanceof HTMLOptionElement)
      return [{ label: child.label, value: child.value, href: null, target: "" }];
    if (child instanceof HTMLAnchorElement) {
      const href = child.getAttribute("href") ?? "";
      return [{ label: child.textContent?.trim() ?? "", value: href, href, target: child.target }];
    }
    return [];
  });
}

class BreadcrumbsElement extends FacetElement {
  static properties = { label: {} };
  moreSize = null;
  behavior = new BreadcrumbsBehavior;
  texts = new Texts(this);
  observer = new MutationObserver(() => this.read());
  resize = new ResizeObserver(() => this.measure());
  width = -1;
  measuring = true;
  constructor() {
    super();
    this.label = "";
  }
  connectedCallback() {
    super.connectedCallback();
    this.observer.observe(this, { childList: true, subtree: true, characterData: true, attributeFilter: ["value", "label", "href", "target"] });
    this.resize.observe(this);
    this.read();
  }
  disconnectedCallback() {
    super.disconnectedCallback();
    this.observer.disconnect();
    this.resize.disconnect();
  }
  read() {
    this.behavior.configure({ parts: readParts(this) });
    this.measuring = true;
    this.requestUpdate();
  }
  measure() {
    if (this.clientWidth === this.width)
      return;
    this.width = this.clientWidth;
    this.measuring = true;
    this.requestUpdate();
  }
  ariaTargets() {
    return [{ control: this.renderRoot.querySelector("nav"), named: !!this.label }];
  }
  act(index) {
    if (!this.behavior.actionable(index))
      return false;
    const part = this.behavior.state.parts[index];
    return this.dispatchEvent(new CustomEvent("action", {
      detail: { value: part.value, index },
      bubbles: true,
      composed: true,
      cancelable: true
    }));
  }
  onClick(e, index) {
    if (!this.act(index))
      e.preventDefault();
  }
  onMenu(e) {
    e.stopPropagation();
    const index = Number(e.detail.value), part = this.behavior.state.parts[index];
    if (!part || !this.act(index) || part.href === null)
      return;
    if (part.target && part.target !== "_self")
      window.open(part.href, part.target, "noopener");
    else
      location.assign(part.href);
  }
  link(part, index) {
    const { current } = this.behavior;
    if (index === current)
      return b`<span part="part current" aria-current="page">${part.label}</span>`;
    return part.href !== null ? b`<a part="part" href=${part.href} target=${part.target || A} @click=${(e) => this.onClick(e, index)}>${part.label}</a>` : b`<button part="part" type="button" @click=${(e) => this.onClick(e, index)}>${part.label}</button>`;
  }
  separate(index) {
    return index > 0 ? b`<span part="separator" aria-hidden="true">${this.separator}</span>` : A;
  }
  render() {
    const { parts } = this.behavior.state, folded = this.measuring ? [] : this.behavior.state.folded, m = this.texts.messages;
    const first = folded[0] ?? -1;
    return b`<nav aria-label=${this.label || m.breadcrumbs}><ol part="list" class=${this.measuring ? "measuring" : A}>
      ${parts.map((part, i) => {
      if (i === first || this.measuring && i === 1) {
        const more = b`<li part="item more">${this.separate(1)}<h5-menu @action=${this.onMenu}>
            <h5-icon-button slot="trigger" size=${this.moreSize ?? A} aria-label=${m.morePath}><svg viewBox="0 0 24 24" aria-hidden="true">${this.more}</svg></h5-icon-button>
            ${folded.map((f) => b`<option value=${f}>${parts[f].label}</option>`)}</h5-menu></li>`;
        if (i === first)
          return more;
        return b`${more}<li part=${i === parts.length - 1 ? "item last" : "item"}>${this.separate(i)}${this.link(part, i)}</li>`;
      }
      if (folded.includes(i))
        return A;
      return b`<li part=${i === parts.length - 1 ? "item last" : "item"}>${this.separate(i)}${this.link(part, i)}</li>`;
    })}</ol></nav>`;
  }
  updated() {
    super.updated();
    if (this.measuring)
      this.fit();
  }
  pass = 0;
  async fit() {
    const pass = ++this.pass, list = this.renderRoot.querySelector('[part="list"]');
    const more = list.querySelector('[part~="more"]');
    const drawn = more ? [...more.querySelectorAll("*")].flatMap((e) => ("updateComplete" in e) ? [e.updateComplete] : []) : [];
    await Promise.all(drawn);
    if (pass !== this.pass || !this.isConnected)
      return;
    const items = [...list.querySelectorAll('li:not([part~="more"])')], style = getComputedStyle(list);
    this.width = this.clientWidth;
    this.measuring = false;
    this.behavior.fold({ parts: items.map((li) => li.getBoundingClientRect().width), more: more?.getBoundingClientRect().width ?? 0, available: list.clientWidth - parseFloat(style.paddingLeft) - parseFloat(style.paddingRight) });
    this.requestUpdate();
  }
}

// components/navigation/breadcrumbs/frame.ts
var breadcrumbsFrame = (d) => i3`
  :host { display: block; min-width: 0; }
  :host([hidden]) { display: none; }
  nav { min-width: 0; }
  [part="list"] {
    /* Room for the focus ring of the first and the last part, which the clipped row would cut. */
    display: flex; align-items: center; min-height: ${px(d.height)}; margin: 0 -4px; padding: 0 4px; list-style: none; overflow: hidden;
    font-size: ${px(d.fontSize)}; line-height: ${px(d.lineHeight)};
  }
  [part~="item"] { display: flex; align-items: center; flex: none; min-width: 0; white-space: nowrap; }
  [part~="last"] { flex: 0 1 auto; }
  .measuring [part~="item"] { flex: none; }
  [part~="separator"] { display: inline-flex; align-items: center; justify-content: center; margin: 0 ${px(d.gap)}; }
  [part~="separator"] svg { width: ${px(d.separator)}; height: ${px(d.separator)}; fill: currentColor; }
  [part~="part"] {
    display: inline-block; box-sizing: border-box; max-width: 100%; margin: 0; padding: 0 ${px(d.padding)}; border: 0; border-radius: ${px(d.radius)};
    background: transparent; color: inherit; font: inherit; text-align: start; text-decoration: none; overflow: hidden; text-overflow: ellipsis;
    white-space: nowrap; cursor: pointer;
  }
  [part~="current"] { cursor: default; }
  a[part~="part"], button[part~="part"] { -webkit-tap-highlight-color: transparent; }
  :is(a, button)[part~="part"]:focus { outline: none; }
  @media (forced-colors: active) {
    a[part~="part"] { color: LinkText !important; }
    button[part~="part"] { color: ButtonText !important; }
    [part~="current"] { color: CanvasText !important; }
    [part~="separator"] { color: CanvasText !important; }
    :is(a, button)[part~="part"]:focus-visible { outline: 2px solid Highlight !important; }
  }
`;

// components/navigation/breadcrumbs/renderers/compact.ts
var { breadcrumbs: b2 } = design_compact_default.variants;

class H5Breadcrumbs2 extends BreadcrumbsElement {
  separator = b`<svg viewBox="0 0 24 24">${icons.next}</svg>`;
  more = icons.more;
  static styles = [breadcrumbsFrame(design_compact_default.sizes.default), i3`
    :host { font-family: ${font}; }
    [part~="part"] { color: ${color(b2.part)}; }
    [part~="current"] { color: ${color(b2.current)}; }
    [part~="separator"] { color: ${color(b2.separator)}; }
    :is(a, button)[part~="part"]:hover { color: ${color(b2.current)}; background: color-mix(in srgb, currentColor 6%, transparent); }
    :is(a, button)[part~="part"]:active { background: color-mix(in srgb, currentColor 12%, transparent); }
    :is(a, button)[part~="part"]:focus-visible { ${focusRing} }
  `];
}
customElements.define("h5-breadcrumbs", H5Breadcrumbs2);
export { H5Breadcrumbs2 };
