import {
  install,
  b,
  A,
  fieldTextHeadless,
  compact
} from "./qe1tmd43.js";
import {
  TextBehavior,
  TextElement
} from "./1xaa0te9.js";

// components/values/field-text/behavior.ts
class FieldTextBehavior extends TextBehavior {
}

// components/values/field-text/element.ts
class FieldTextElement extends TextElement {
  static component = "field-text";
  static styles = fieldTextHeadless;
  static defaults = { variant: "outlined" };
  static properties = {
    prefixText: { attribute: "prefix-text" },
    suffixText: { attribute: "suffix-text" },
    pattern: {}
  };
  behavior = new FieldTextBehavior((reaction) => this.react(reaction));
  constructor() {
    super();
    this.prefixText = "";
    this.suffixText = "";
    this.pattern = "";
  }
  config() {
    return { ...super.config(), pattern: this.pattern };
  }
  get hint() {
    return this.title;
  }
  inputAttributes() {
    const { describedby, ...offers } = this.offers();
    return { ...offers, role: this.completions ? "combobox" : undefined, describedby: `prefix suffix support counter${describedby}` };
  }
  beforeInput() {
    return this.prefixText ? b`<span part="prefix" id="prefix" class="affix">${this.prefixText}</span>` : A;
  }
  afterInput() {
    return this.suffixText ? b`<span part="suffix" id="suffix" class="affix">${this.suffixText}</span>` : A;
  }
}

// components/values/field-text/tag.ts
class H5FieldText2 extends FieldTextElement {
}
customElements.define("h5-field-text", H5FieldText2);

// dist/browser/facet-compact-0.2.0.entries/field-text.ts
install(compact);

export { H5FieldText2 };
