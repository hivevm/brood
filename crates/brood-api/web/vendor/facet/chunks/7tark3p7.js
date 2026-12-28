import {
  b,
  i4,
  FacetElement
} from "./jpbq8dsq.js";
import {
  Texts
} from "./5vd1y75g.js";
import {
  TooltipView
} from "./6gq3s85a.js";

// components/shared/control-element.ts
class ControlElement extends FacetElement {
  static formAssociated = true;
  static shadowRootOptions = { ...i4.shadowRootOptions, delegatesFocus: true };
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
