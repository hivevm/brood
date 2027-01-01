import {
  install,
  b,
  A,
  badgeHeadless,
  compact,
  FacetElement
} from "./qe1tmd43.js";

// components/others/badge/behavior.ts
class BadgeBehavior {
  state = { value: null, max: 999 };
  configure(patch) {
    Object.assign(this.state, patch);
  }
  get size() {
    const { value } = this.state;
    return value === null ? "none" : value === "" ? "small" : "large";
  }
  get text() {
    const { value, max } = this.state;
    return value && Number(value) > max ? `${max}+` : value ?? "";
  }
}

// components/others/badge/element.ts
class BadgeElement extends FacetElement {
  static component = "badge";
  static styles = badgeHeadless;
  static properties = {
    value: {},
    max: { type: Number },
    label: {},
    attached: { type: Boolean, state: true }
  };
  behavior = new BadgeBehavior;
  constructor() {
    super();
    this.value = null;
    this.max = 999;
    this.label = "";
    this.attached = false;
  }
  willUpdate() {
    this.behavior.configure({ value: this.value == null ? null : String(this.value), max: this.max });
  }
  render() {
    const { size, text } = this.behavior;
    return b`<slot @slotchange=${this.onSlot}></slot>${size === "none" ? A : b`<span part="badge ${size}" class=${this.attached ? "attached" : ""}
      role=${this.label ? "img" : A} aria-label=${this.label || A} aria-hidden=${!this.label && !text ? "true" : A}>${text}</span>`}`;
  }
  onSlot(e) {
    this.attached = e.target.assignedElements().length > 0;
  }
}

// components/others/badge/tag.ts
class H5Badge2 extends BadgeElement {
}
customElements.define("h5-badge", H5Badge2);

// dist/browser/facet-compact-0.2.0.entries/badge.ts
install(compact);

export { H5Badge2 };
