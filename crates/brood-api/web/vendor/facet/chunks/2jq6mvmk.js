import {
  i3,
  b,
  A,
  px,
  dropdown,
  color
} from "./jpbq8dsq.js";
import {
  FieldBehavior
} from "./6wtz7tpy.js";

// components/shared/picker.ts
var EMPTY = {
  value: "",
  text: "",
  min: "",
  max: "",
  locale: "en",
  required: false,
  open: false,
  disabled: false,
  touched: false,
  customError: "",
  error: null
};
var formats = new Map;
function dateFormat(locale, options) {
  const key = locale + JSON.stringify(options);
  let format = formats.get(key);
  if (!format)
    formats.set(key, format = new Intl.DateTimeFormat(locale, { calendar: "gregory", numberingSystem: "latn", timeZone: "UTC", ...options }));
  return format;
}

class PickerBehavior extends FieldBehavior {
  configure(patch) {
    super.configure(patch);
    if (this.locked)
      this.close();
  }
  open() {
    if (!this.locked && !this.state.open)
      this.update({ open: true });
  }
  close() {
    if (this.state.open)
      this.update({ open: false });
  }
  toggle() {
    if (this.state.open)
      this.close();
    else
      this.open();
  }
  reset(value) {
    this.close();
    super.reset(value);
  }
  confirmChoice(value) {
    if (this.locked || !this.allowed(value))
      return;
    this.close();
    this.change(value, this.format(value));
    this.commit();
  }
  allowed(_value) {
    return true;
  }
}

class DateTimeBehavior extends PickerBehavior {
  configure(patch) {
    super.configure(patch);
  }
  beyond(value) {
    const { min, max } = this.state;
    if (min && value < min)
      return { code: "before", limit: this.format(min) };
    if (max && value > max)
      return { code: "after", limit: this.format(max) };
    return null;
  }
  allowed(value) {
    return this.valid(value) && !this.beyond(value);
  }
  normalize(value) {
    return this.valid(value) ? value : "";
  }
  check(value) {
    return this.beyond(value);
  }
}

// components/shared/compact/panel.ts
var compactPanelStyles = (radius, c) => i3`
  [part="panel"] {
    ${dropdown} padding: 0; border-radius: ${px(radius)}; max-height: calc(100dvh - 16px);
    /* Where there is no room below or above: in the middle of the window. */
    position-try-fallbacks: flip-block, flip-inline, flip-block flip-inline, --middle;
    background: ${color(c.container)}; box-shadow: inset 0 0 0 1px ${color(c.outline)}, 0 4px 16px rgb(0 0 0 / .16);
  }
  @position-try --middle { position-area: none; inset: 8px; align-self: center; justify-self: center; margin: 0; }
  @media (forced-colors: active) { [part="panel"] { border: 1px solid CanvasText; } }
`;
var compactPickerActions = (m, cancel, confirm, canConfirm, extra = A) => b`
  <div part="actions">${extra}
    <h5-button variant="outlined" @click=${cancel}>${m.cancel}</h5-button>
    <h5-button variant="filled" ?disabled=${!canConfirm} @click=${confirm}>${m.ok}</h5-button></div>`;

export { EMPTY, dateFormat, PickerBehavior, DateTimeBehavior, compactPanelStyles, compactPickerActions };
