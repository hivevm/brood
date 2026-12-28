import {
  b,
  A
} from "./jpbq8dsq.js";
import {
  TypedFieldElement
} from "./jq8swsvs.js";
import {
  FieldBehavior
} from "./6wtz7tpy.js";

// components/shared/text.ts
function compile(pattern) {
  try {
    return new RegExp(`^(?:${pattern})$`, "v");
  } catch {
    return null;
  }
}

class TextBehavior extends FieldBehavior {
  constructor(notify) {
    super({ value: "", text: "", locale: "en", required: false, maxLength: 0, disabled: false, touched: false, customError: "", error: null }, notify);
  }
  configure(patch) {
    super.configure(patch);
  }
  input(value) {
    if (this.locked)
      return;
    this.update({ value, text: value });
    this.notify("input");
  }
  reset(value = "") {
    super.reset(value);
  }
  get counter() {
    const { value, maxLength } = this.state;
    return maxLength > 0 ? `${value.length}/${maxLength}` : "";
  }
  check(value) {
    const { required, maxLength } = this.state;
    if (required && !value.trim())
      return { code: "required" };
    if (maxLength > 0 && value.length > maxLength)
      return { code: "tooLong", max: maxLength };
    if (value && this.state.pattern && compile(this.state.pattern)?.test(value) === false)
      return { code: "pattern" };
    return null;
  }
  parse(text) {
    return text;
  }
  format(value) {
    return value;
  }
  normalize(value) {
    return value;
  }
}

// components/shared/text-element.ts
class TextElement extends TypedFieldElement {
  static properties = {
    maxLength: { type: Number, attribute: "maxlength" }
  };
  constructor(variant) {
    super(variant);
    this.maxLength = 0;
  }
  config() {
    return { ...super.config(), maxLength: this.maxLength };
  }
  below() {
    const { error } = this.behavior.state, { counter } = this.behavior;
    return b`<div class="below">
        ${this.support(!!counter)}
        ${counter ? b`<div part="counter" id="counter" class=${error ? "error" : ""}>${counter}</div>` : A}
      </div>`;
  }
}

export { TextBehavior, TextElement };
