import {
  install,
  fieldNumberHeadless,
  compact
} from "./qe1tmd43.js";
import {
  TypedFieldElement
} from "./jzqrj6hv.js";
import {
  FieldBehavior
} from "./6wtz7tpy.js";

// components/values/field-number/behavior.ts
var decimals = (n) => {
  const [, fraction = "", exponent = "0"] = /^-?\d*(?:\.(\d+))?(?:e([-+]\d+))?$/.exec(String(n)) ?? [];
  return Math.max(0, fraction.length - Number(exponent));
};
var escape = (text) => text.replace(/[.*+?^${}()|[\]\\]/g, "\\$&");

class NumberFormat {
  locale;
  group;
  decimal;
  constructor(locale) {
    this.locale = locale;
    const parts = new Intl.NumberFormat(locale, { numberingSystem: "latn" }).formatToParts(12345.6);
    this.group = parts.find((p) => p.type === "group")?.value ?? ",";
    this.decimal = parts.find((p) => p.type === "decimal")?.value ?? ".";
  }
  format(value, fraction = 0) {
    return new Intl.NumberFormat(this.locale, { numberingSystem: "latn", minimumFractionDigits: fraction, maximumFractionDigits: 20 }).format(value);
  }
  parse(text) {
    const t = text.trim().replace(/[\u2212\u2012\u2013]/g, "-").replace(/[\s\u00a0\u202f]/g, " ");
    const space = /\s/.test(this.group);
    const group = space ? " " : /^['’]$/.test(this.group) ? `['’]` : escape(this.group);
    const decimal = escape(this.decimal);
    const match = new RegExp(`^([-+]?)(?:(\\d{1,3}(?:${group}\\d{3})+|\\d+)(?:${decimal}(\\d*))?|${decimal}(\\d+))$`).exec(t);
    if (!match)
      return;
    const [, sign, whole = "", fraction = "", only = ""] = match;
    const n = Number(`${sign}${whole.replace(/\D/g, "") || "0"}.${fraction || only || "0"}`);
    return Number.isFinite(n) ? n : undefined;
  }
}

class FieldNumberBehavior extends FieldBehavior {
  numbers = new NumberFormat("en");
  constructor(notify) {
    super({ value: "", text: "", min: "", max: "", step: 1, locale: "en", required: false, disabled: false, touched: false, customError: "", error: null }, notify);
  }
  configure(patch) {
    super.configure(patch);
  }
  stepBy(steps) {
    if (this.locked)
      return;
    const { min, max } = this.limits;
    const current = this.parse(this.state.text) ?? "";
    let next;
    if (steps === Infinity || steps === -Infinity) {
      const limit = steps > 0 ? max : min;
      if (limit === undefined)
        return;
      next = limit;
    } else if (!current)
      next = min ?? (max !== undefined && max < 0 ? max : 0);
    else if (this.state.step <= 0)
      next = this.round(Number(current) + steps, decimals(Number(current)));
    else {
      const step = this.state.step > 0 ? this.state.step : 1, base = min ?? 0;
      const at = (Number(current) - base) / step, exact = Math.abs(at - Math.round(at)) < 0.000000001;
      const index = exact ? Math.round(at) + steps : steps > 0 ? Math.ceil(at) + steps - 1 : Math.floor(at) + steps + 1;
      next = this.round(base + index * step);
    }
    if (min !== undefined && next < min)
      next = min;
    if (max !== undefined && next > max)
      next = max;
    const value = String(next);
    this.change(value, this.format(value));
    this.commit();
  }
  get number() {
    return this.state.value ? Number(this.state.value) : undefined;
  }
  get limits() {
    const read = (text) => text.trim() !== "" && Number.isFinite(Number(text)) ? Number(text) : undefined;
    return { min: read(this.state.min), max: read(this.state.max) };
  }
  get hint() {
    return this.numbers.format(this.state.step > 0 && decimals(this.state.step) ? 1234.5 : 1234, this.fraction);
  }
  check(value) {
    const n = Number(value), { min, max } = this.limits, { step } = this.state;
    if (min !== undefined && n < min)
      return { code: "tooSmall", limit: this.numbers.format(min) };
    if (max !== undefined && n > max)
      return { code: "tooLarge", limit: this.numbers.format(max) };
    if (step > 0) {
      const at = (n - (min ?? 0)) / step;
      if (Math.abs(at - Math.round(at)) > 0.000000001)
        return { code: "step", step: this.numbers.format(step) };
    }
    return null;
  }
  get fraction() {
    return this.state.step > 0 && this.state.step < 1 ? decimals(this.state.step) : 0;
  }
  round(n, more = 0) {
    const digits = Math.min(20, Math.max(more, decimals(this.state.step > 0 ? this.state.step : 1), decimals(this.limits.min ?? 0)));
    return Number(n.toFixed(digits));
  }
  parse(text) {
    const n = this.numbers.parse(text);
    return n === undefined ? undefined : String(n);
  }
  format(value) {
    return value ? this.numbers.format(Number(value), this.fraction) : "";
  }
  normalize(value) {
    const n = value.trim() === "" ? NaN : Number(value);
    return Number.isFinite(n) ? String(n) : "";
  }
  localized() {
    this.numbers = new NumberFormat(this.state.locale);
  }
  reformats(patch) {
    return patch.step !== undefined;
  }
}

// components/values/field-number/element.ts
class FieldNumberElement extends TypedFieldElement {
  static component = "field-number";
  static styles = fieldNumberHeadless;
  static defaults = { variant: "outlined" };
  static properties = {
    min: {},
    max: {},
    step: { type: Number },
    locale: {}
  };
  behavior = new FieldNumberBehavior((reaction) => this.react(reaction));
  constructor() {
    super();
    this.min = "";
    this.max = "";
    this.step = 1;
    this.locale = "";
  }
  config() {
    const { min, max } = this;
    const step = Number.isFinite(this.step) ? this.step : 0, locale = this.locale || this.texts.lang;
    return { ...super.config(), min, max, step, locale };
  }
  get hint() {
    return this.behavior.hint;
  }
  inputAttributes() {
    const { text } = this.behavior.state, { min, max } = this.behavior.limits;
    return {
      role: "spinbutton",
      inputmode: min !== undefined && min >= 0 ? "decimal" : "text",
      autocomplete: "off",
      spellcheck: false,
      valuenow: this.behavior.number,
      valuemin: min,
      valuemax: max,
      valuetext: text
    };
  }
  onKey(e) {
    if (e.isComposing)
      return;
    this.push();
    const steps = { ArrowUp: 1, ArrowDown: -1, PageUp: 10, PageDown: -10 };
    const { min, max } = this.behavior.limits;
    if (e.key === "Home" && min !== undefined)
      steps.Home = -Infinity;
    if (e.key === "End" && max !== undefined)
      steps.End = Infinity;
    if (Object.hasOwn(steps, e.key)) {
      e.preventDefault();
      this.behavior.stepBy(steps[e.key]);
    } else if (e.key === "Enter") {
      this.enter();
    }
  }
}

// components/values/field-number/tag.ts
class H5FieldNumber2 extends FieldNumberElement {
}
customElements.define("h5-field-number", H5FieldNumber2);

// dist/browser/facet-compact-0.2.0.entries/field-number.ts
install(compact);

export { H5FieldNumber2 };
