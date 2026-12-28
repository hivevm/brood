import {
  b
} from "./jpbq8dsq.js";
import {
  PickerFieldElement
} from "./jq8swsvs.js";

// components/shared/date-time-element.ts
class DateTimeElement extends PickerFieldElement {
  static properties = {
    min: {},
    max: {},
    locale: {}
  };
  constructor(variant) {
    super(variant);
    this.min = "";
    this.max = "";
    this.locale = "";
  }
  config() {
    const { min, max } = this;
    const locale = this.locale || this.texts.lang;
    return { ...super.config(), min, max, locale };
  }
  inputAttributes() {
    return { ...super.inputAttributes(), placeholder: this.hint };
  }
  trigger() {
    return b`<svg part="icon" viewBox="0 0 24 24" aria-hidden="true">${this.icons.open}</svg>`;
  }
  get hint() {
    return this.behavior.hint(this.texts.messages.dateFields);
  }
}

export { DateTimeElement };
