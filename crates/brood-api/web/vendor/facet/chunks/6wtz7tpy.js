import {
  custom
} from "./vf8y3zjp.js";

// components/shared/field.ts
var known = (locale) => {
  try {
    return !!Intl.getCanonicalLocales(locale)[0];
  } catch {
    return false;
  }
};

class CheckedBehavior {
  state;
  notify;
  constructor(state, notify = () => {}) {
    this.state = state;
    this.notify = notify;
  }
  invalid() {
    return null;
  }
  checked() {
    return null;
  }
  get urgent() {
    return !!this.state.customError;
  }
  get locked() {
    return this.state.disabled || !!this.state.readOnly;
  }
  get problem() {
    const { required, customError } = this.state;
    return custom(customError) ?? this.invalid() ?? (this.empty ? required ? { code: "required" } : null : this.checked());
  }
  update(patch) {
    Object.assign(this.state, patch);
    this.state.error = !this.locked && (this.state.touched || this.urgent) ? this.problem : null;
    this.notify();
  }
}

class FieldBehavior extends CheckedBehavior {
  committed = "";
  check(_value) {
    return null;
  }
  localized() {}
  reformats(_patch) {
    return false;
  }
  configure({ value, locale, ...patch }) {
    Object.assign(this.state, patch);
    const moved = locale !== undefined && locale !== this.state.locale;
    if (moved) {
      this.state.locale = known(locale) ? locale : "en";
      this.localized();
    }
    if (value !== undefined && value !== this.state.value)
      this.set(value);
    else if ((moved || this.reformats(patch)) && this.state.value)
      this.state.text = this.format(this.state.value);
    this.update({});
  }
  input(text) {
    if (this.locked)
      return;
    this.change(this.parse(text, false) ?? "", text);
  }
  commit() {
    if (this.state.disabled)
      return;
    const { text } = this.state, value = this.parse(text, true) ?? "";
    this.change(value, value ? this.format(value) : text.trim());
    const changed = value !== this.committed;
    this.committed = value;
    this.update({ touched: true });
    if (changed)
      this.notify("change");
  }
  reset(value) {
    this.set(value);
    this.update({ touched: false });
  }
  get canClear() {
    return !this.locked && this.state.text !== "";
  }
  clear() {
    if (this.canClear)
      this.change("", "");
  }
  get empty() {
    return !this.state.value;
  }
  invalid() {
    return !this.state.value && this.state.text.trim() ? { code: "format" } : null;
  }
  checked() {
    return this.check(this.state.value);
  }
  change(value, text) {
    const changed = value !== this.state.value;
    this.update({ value, text });
    if (changed)
      this.notify("input");
  }
  set(value) {
    const next = this.normalize(value);
    this.committed = next;
    Object.assign(this.state, { value: next, text: next && this.format(next) });
  }
}

export { CheckedBehavior, FieldBehavior };
