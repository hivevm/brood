import {
  i4,
  same,
  FacetElement
} from "./jpbq8dsq.js";
import {
  Texts
} from "./5vd1y75g.js";

// components/shared/view-element.ts
class ViewElement extends FacetElement {
  static shadowRootOptions = { ...i4.shadowRootOptions, delegatesFocus: true };
  static properties = {
    label: {},
    value: {},
    values: { attribute: false },
    disabled: { type: Boolean, reflect: true }
  };
  texts = new Texts(this);
  given = "";
  constructor() {
    super();
    this.label = "";
    this.value = "";
    this.values = [];
    this.disabled = false;
  }
  showSelection(values, value) {
    if (!same(this.values, values))
      this.values = [...values];
    this.value = this.given = value;
  }
  takeValue() {
    if (this.value !== this.given)
      this.values = this.value ? [this.value] : [];
  }
}

export { ViewElement };
