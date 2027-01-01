import {
  b,
  i3,
  FacetElement
} from "./qe1tmd43.js";
import {
  Texts
} from "./rcq8bmpf.js";
import {
  TooltipView
} from "./jk122m79.js";

// components/shared/control-element.ts
class ControlElement extends FacetElement {
  static formAssociated = true;
  static shadowRootOptions = { ...i3.shadowRootOptions, delegatesFocus: true };
  static properties = {
    disabled: { type: Boolean, reflect: true }
  };
  constructor() {
    super();
    this.disabled = false;
  }
}

class FieldElement extends ControlElement {
  static properties = {
    label: {},
    supporting: {},
    error: {},
    required: { type: Boolean }
  };
  texts = new Texts(this);
  tooltip = new TooltipView(this);
  constructor() {
    super();
    this.label = "";
    this.supporting = "";
    this.error = "";
    this.required = false;
  }
  get labelContent() {
    return this.label && this.required ? `${this.label} *` : this.label;
  }
  supportText(error, kept, hint) {
    const text = this.texts.problem(error, hint) || this.supporting;
    return b`<div part="support" id="support" class="${error ? "error" : ""} ${text || kept ? "" : "empty"}" aria-live="polite">${text}</div>`;
  }
}

export { ControlElement, FieldElement };
