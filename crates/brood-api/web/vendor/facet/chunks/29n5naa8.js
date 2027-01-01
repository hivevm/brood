import {
  install,
  b,
  A,
  tagHeadless,
  compact,
  FacetElement
} from "./qe1tmd43.js";

// components/others/tag/behavior.ts
var TAG_TONES = ["neutral", "accent", "success", "warning", "error"];

class TagBehavior {
  state = { tone: null, active: false };
  configure({ tone, active }) {
    this.state.tone = TAG_TONES.includes(tone ?? "") ? tone : null;
    this.state.active = active;
  }
  get variant() {
    return this.state.tone ?? "plain";
  }
  get dot() {
    return this.state.tone !== null;
  }
  get pulsing() {
    return this.dot && this.state.active;
  }
}

// components/others/tag/element.ts
class TagElement extends FacetElement {
  static component = "tag";
  static styles = tagHeadless;
  static properties = {
    tone: { reflect: true },
    active: { type: Boolean, reflect: true },
    label: {}
  };
  behavior = new TagBehavior;
  constructor() {
    super();
    this.tone = null;
    this.active = false;
    this.label = "";
  }
  willUpdate() {
    this.behavior.configure({ tone: this.tone, active: this.active });
  }
  render() {
    const { variant, dot, pulsing } = this.behavior;
    return b`<span part="tag ${variant}">${dot ? b`<span part="dot${pulsing ? " active" : ""}" aria-hidden="true"></span>` : A}<span
      part="label" aria-hidden=${this.label ? "true" : A}><slot></slot></span>${this.label ? b`<span class="read">${this.label}</span>` : A}</span>`;
  }
}

// components/others/tag/tag.ts
class H5Tag2 extends TagElement {
}
customElements.define("h5-tag", H5Tag2);

// dist/browser/facet-compact-0.2.0.entries/tag.ts
install(compact);

export { H5Tag2 };
