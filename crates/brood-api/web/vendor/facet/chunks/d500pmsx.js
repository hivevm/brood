import {
  install,
  b,
  A,
  breadcrumbsHeadless,
  compact,
  FacetElement
} from "./qe1tmd43.js";
import {
  Texts
} from "./rcq8bmpf.js";
import {
  iconOr
} from "./zcpxxb6k.js";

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
  static component = "breadcrumbs";
  static styles = breadcrumbsHeadless;
  static properties = { label: {} };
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
  designAdopted() {
    this.measuring = true;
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
    if (index === 0)
      return A;
    const icon = this.designIcon("separator");
    return b`<span part="separator" aria-hidden="true">${icon === A ? "/" : b`<svg viewBox="0 0 24 24">${icon}</svg>`}</span>`;
  }
  render() {
    const { parts } = this.behavior.state, folded = this.measuring ? [] : this.behavior.state.folded, m = this.texts.messages;
    const first = folded[0] ?? -1;
    return b`<nav aria-label=${this.label || m.breadcrumbs}><ol part="list" class=${this.measuring ? "measuring" : A}>
      ${parts.map((part, i) => {
      if (i === first || this.measuring && i === 1) {
        const more = b`<li part="item more">${this.separate(1)}<h5-menu @action=${this.onMenu}>
            <h5-icon-button slot="trigger" size=${this.option("moreSize", "") || A} aria-label=${m.morePath}><svg viewBox="0 0 24 24" aria-hidden="true">${iconOr(this.designIcon("more"), "…")}</svg></h5-icon-button>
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

// components/navigation/breadcrumbs/tag.ts
class H5Breadcrumbs2 extends BreadcrumbsElement {
}
customElements.define("h5-breadcrumbs", H5Breadcrumbs2);

// dist/browser/facet-compact-0.2.0.entries/breadcrumbs.ts
install(compact);

export { H5Breadcrumbs2 };
