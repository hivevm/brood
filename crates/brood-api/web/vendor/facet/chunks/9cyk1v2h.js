import {
  install,
  b,
  A,
  fieldHeadless,
  pickerButtonHeadless,
  panelHeadless,
  tooltipHeadless,
  timePickerHeadless,
  compact
} from "./qe1tmd43.js";
import {
  EMPTY,
  dateFormat,
  DateTimeBehavior,
  headlessPickerButtons,
  pickerActions
} from "./e15pcmfk.js";
import {
  i
} from "./10zsgabz.js";
import {
  DateTimeElement
} from "./hvg0c6gh.js";
import {
  iconOr
} from "./zcpxxb6k.js";

// components/shared/pickers/time-picker/behavior.ts
var isTime = (text) => /^([01]\d|2[0-3]):[0-5]\d$/.test(text);
var pad = (n) => String(n).padStart(2, "0");
var toTime = (minutes) => `${pad(Math.floor(minutes / 60))}:${pad(minutes % 60)}`;
function formatTime(locale, value) {
  return isTime(value) ? dateFormat(locale, { hour: "numeric", minute: "2-digit" }).format(Date.parse(`1970-01-01T${value}Z`)).replace(/\s/g, " ") : value;
}
var COUNT = { hour: 24, minute: 60 };
var OUTER = 101 / 256;
var INNER = 69 / 256;

class TimePickerBehavior {
  notify;
  now;
  state = {
    value: "",
    min: "",
    max: "",
    locale: "en",
    disabled: false,
    hour: 0,
    minute: 0,
    unit: "hour",
    text: { hour: "", minute: "" }
  };
  constructor(notify = () => {}, now = () => new Date) {
    this.notify = notify;
    this.now = now;
  }
  configure(patch) {
    const s = this.state, before = { value: s.value, min: s.min, max: s.max, locale: s.locale };
    if (patch.value !== undefined)
      s.value = isTime(patch.value) ? patch.value : "";
    if (patch.min !== undefined)
      s.min = isTime(patch.min) ? patch.min : "";
    if (patch.max !== undefined)
      s.max = isTime(patch.max) ? patch.max : "";
    if (patch.locale !== undefined)
      s.locale = Intl.DateTimeFormat.supportedLocalesOf(patch.locale).length ? patch.locale : "en";
    if (patch.disabled !== undefined)
      s.disabled = patch.disabled;
    if (Object.keys(before).some((key) => before[key] !== s[key]))
      this.start();
    else
      this.notify();
  }
  start() {
    const now = this.now();
    this.state.unit = "hour";
    this.to(this.state.value || toTime(now.getHours() * 60 + now.getMinutes()));
  }
  get twelve() {
    return !!dateFormat(this.state.locale, { hour: "numeric" }).resolvedOptions().hour12;
  }
  get period() {
    return this.state.hour < 12 ? "am" : "pm";
  }
  get periods() {
    const format = dateFormat(this.state.locale, { hour: "numeric", hour12: true });
    return ["am", "pm"].map((value, i) => ({
      value,
      label: format.formatToParts((9 + i * 12) * 3600000).find((p) => p.type === "dayPeriod")?.value ?? value.toUpperCase()
    }));
  }
  get draft() {
    const { hour, minute } = this.state;
    return this.valid("hour") && this.valid("minute") ? `${pad(hour)}:${pad(minute)}` : "";
  }
  get canConfirm() {
    return !this.state.disabled && !!this.draft && !this.beyond(this.draft);
  }
  accept() {
    if (!this.canConfirm)
      return;
    this.state.value = this.draft;
    this.notify("input");
    this.notify("change");
  }
  cancel() {
    this.notify("cancel");
  }
  beyond(value) {
    const { min, max, locale } = this.state;
    if (min && value < min)
      return { code: "before", limit: formatTime(locale, min) };
    if (max && value > max)
      return { code: "after", limit: formatTime(locale, max) };
    return null;
  }
  valid(unit) {
    return this.parse(unit, this.state.text[unit]) !== undefined;
  }
  show(unit) {
    this.update({ unit });
  }
  available(unit, n) {
    const hour = pad(this.state.hour);
    return unit === "hour" ? this.within(`${pad(n)}:00`, `${pad(n)}:59`) : this.within(`${hour}:${pad(n)}`, `${hour}:${pad(n)}`);
  }
  set(n, unit = this.state.unit) {
    if (!this.available(unit, n))
      return;
    const { hour, minute } = this.state;
    this.to(unit === "hour" ? `${pad(n)}:${pad(minute)}` : `${pad(hour)}:${pad(n)}`);
  }
  step(steps, unit = this.state.unit) {
    const count = COUNT[unit], sign = Math.sign(steps);
    let n = (this.state[unit] + steps + count) % count;
    for (let i = 0;i < count && !this.available(unit, n); i++)
      n = (n + sign + count) % count;
    this.set(n, unit);
  }
  hasPeriod(period) {
    return period === "am" ? this.within("00:00", "11:59") : this.within("12:00", "23:59");
  }
  setPeriod(period) {
    if (period === this.period || !this.hasPeriod(period))
      return;
    const hour = (this.state.hour + 12) % 24;
    if (this.draft)
      this.to(`${pad(hour)}:${pad(this.state.minute)}`);
    else
      this.update({ hour });
  }
  point(x, y, exact) {
    const turn = (Math.atan2(x, -y) / (2 * Math.PI) + 1) % 1;
    if (this.state.unit === "minute")
      return this.set(exact ? Math.round(turn * 60) % 60 : Math.round(turn * 12) % 12 * 5);
    const late = this.twelve ? this.period === "pm" : Math.hypot(x, y) < (OUTER + INNER) / 2;
    this.set(Math.round(turn * 12) % 12 + (late ? 12 : 0));
  }
  get hand() {
    const { unit } = this.state, n = this.state[unit];
    const turn = unit === "hour" ? n % 12 / 12 : n / 60, radius = this.radius(unit, n);
    return { angle: turn * 360, length: radius * 100, ...place(turn, radius) };
  }
  get marks() {
    const { unit } = this.state, offset = this.twelve && this.period === "pm" ? 12 : 0;
    const values = unit === "minute" ? Array.from({ length: 12 }, (_, i) => i * 5) : Array.from({ length: this.twelve ? 12 : 24 }, (_, i) => i + offset);
    return values.map((value) => ({
      value,
      label: unit === "hour" && this.twelve ? String(value % 12 || 12) : value % 12 && unit === "hour" ? String(value) : pad(value),
      disabled: !this.available(unit, value),
      ...place(unit === "hour" ? value % 12 / 12 : value / 60, this.radius(unit, value))
    }));
  }
  type(unit, text) {
    const digits = text.replace(/\D/g, "").slice(0, 2), n = this.parse(unit, digits);
    this.update({ text: { ...this.state.text, [unit]: digits }, ...n === undefined ? {} : { [unit]: n } });
  }
  complete(unit) {
    if (this.valid(unit))
      this.update({ text: { ...this.state.text, [unit]: this.format(unit) } });
  }
  radius(unit, n) {
    return unit === "hour" && !this.twelve && n >= 12 ? INNER : OUTER;
  }
  parse(unit, text) {
    if (!text)
      return;
    const n = Number(text);
    if (unit === "minute")
      return n < 60 ? n : undefined;
    if (!this.twelve)
      return n < 24 ? n : undefined;
    return n >= 1 && n <= 12 ? n % 12 + (this.period === "pm" ? 12 : 0) : undefined;
  }
  format(unit) {
    const { hour, minute } = this.state;
    return pad(unit === "minute" ? minute : this.twelve ? hour % 12 || 12 : hour);
  }
  within(from, to) {
    const { min, max } = this.state;
    return !(min && to < min) && !(max && from > max);
  }
  to(value) {
    const { min, max } = this.state;
    const [hour, minute] = (min && value < min ? min : max && value > max ? max : value).split(":").map(Number);
    Object.assign(this.state, { hour, minute });
    this.update({ text: { hour: this.format("hour"), minute: this.format("minute") } });
  }
  update(patch) {
    Object.assign(this.state, patch);
    this.notify();
  }
}
var place = (turn, radius) => ({ x: 50 + Math.sin(turn * 2 * Math.PI) * radius * 100, y: 50 - Math.cos(turn * 2 * Math.PI) * radius * 100 });

// components/values/field-time/behavior.ts
class FieldTimeBehavior extends DateTimeBehavior {
  constructor(notify) {
    super({ ...EMPTY }, notify);
  }
  confirm(value) {
    this.confirmChoice(value);
  }
  hint() {
    return this.format("09:30");
  }
  valid(value) {
    return isTime(value);
  }
  format(value) {
    return formatTime(this.state.locale, value);
  }
  parse(text, short) {
    const match = /^\s*(\d{1,2})(?:\s*[:.h]?\s*(\d\d))?\s*(?:([ap])\.?\s*m?\.?|h|uhr)?\s*$/i.exec(text);
    if (!match || !match[2] && !short)
      return;
    const half = match[3]?.toLowerCase();
    let hour = Number(match[1]);
    if (half) {
      if (hour < 1 || hour > 12)
        return;
      hour = hour % 12 + (half === "p" ? 12 : 0);
    }
    const time = `${pad(hour)}:${match[2] ?? "00"}`;
    return isTime(time) ? time : undefined;
  }
  open() {
    const { min, max } = this.state;
    if (!min || !max || min <= max)
      super.open();
  }
}

// components/shared/pickers/time-picker/view.ts
var DRAG = 4;

class TimePickerView {
  host;
  texts;
  callbacks;
  now;
  mode = "dial";
  behavior;
  openings = 0;
  fresh = true;
  quiet = false;
  follow = "";
  press;
  constructor(host, texts, callbacks, now) {
    this.host = host;
    this.texts = texts;
    this.callbacks = callbacks;
    this.now = now;
    this.behavior = this.create();
    host.addController(this);
  }
  create() {
    return new TimePickerBehavior((reaction) => {
      if (!this.quiet)
        this.host.requestUpdate();
      if (reaction === "change")
        this.callbacks.change(this.behavior.state.value);
      else if (reaction === "cancel")
        this.callbacks.cancel();
    }, this.now);
  }
  get used() {
    return this.openings > 0;
  }
  open(mode) {
    this.behavior = this.create();
    this.mode = mode;
    this.openings++;
    this.fresh = true;
  }
  focus() {
    this.find(this.first)?.focus();
  }
  hostUpdated() {
    if (this.follow)
      this.find(this.follow)?.focus();
    this.follow = "";
  }
  find(selector) {
    return this.host.renderRoot.querySelector(selector);
  }
  get first() {
    return this.mode === "input" ? "#hour" : '[part="dial"]';
  }
  render(config, modal, look) {
    const b2 = this.behavior, s = b2.state;
    if (this.fresh || Object.keys(config).some((key) => s[key] !== config[key])) {
      this.quiet = true;
      try {
        b2.configure(config);
        if (this.fresh)
          b2.start();
      } finally {
        this.quiet = false;
      }
      this.fresh = false;
    }
    const input = this.mode === "input", note = input && b2.draft ? this.texts.problem(b2.beyond(b2.draft)) : "", m = this.texts.messages;
    const toggle = () => {
      this.mode = input ? "dial" : "input";
      this.follow = this.first;
      this.host.requestUpdate();
    };
    return i(this.openings, b`<div part="picker" class="${input ? "input" : "dial"} ${modal ? "modal" : ""} ${config.disabled ? "disabled" : ""}">
      <div part="headline" id="name">${input ? m.enterTime : m.selectTime}</div>
      <div part="clock" class=${b2.twelve ? "twelve" : ""}>
        <div class="units">${this.unit("hour", config.disabled)}<span part="separator" aria-hidden="true">:</span>${this.unit("minute", config.disabled)}</div>
        ${b2.twelve ? b`<div part="periods" role="group" aria-label=${m.halfOfDay}>${b2.periods.map(({ value, label }) => b`
          <button part="period ${value === b2.period ? "current" : ""}" type="button" aria-pressed=${value === b2.period} ?disabled=${config.disabled || !b2.hasPeriod(value)}
            @click=${() => b2.setPeriod(value)}>${label}</button>`)}</div>` : A}
      </div>
      ${input ? b`<div part="note" role="alert">${note}</div>` : this.dial(config.disabled)}
      ${pickerActions(m, look.buttons, () => b2.cancel(), () => b2.accept(), b2.canConfirm, b`<h5-icon-button part="mode" aria-label=${input ? m.useClock : m.typeTime} ?disabled=${config.disabled} @click=${toggle}>
      <svg viewBox="0 0 24 24" aria-hidden="true">${input ? iconOr(look.icons.clock, "◷") : iconOr(look.icons.keyboard, "⌨")}</svg></h5-icon-button>`)}</div>`);
  }
  unit(unit, disabled) {
    const b2 = this.behavior, name = this.unitName(unit), text = b2.state.text[unit];
    if (this.mode !== "input") {
      const current = b2.state.unit === unit;
      return b`<button part="unit ${current ? "current" : ""}" type="button" aria-label=${`${name}, ${text}`} aria-pressed=${current} ?disabled=${disabled}
        @click=${() => b2.show(unit)}>${text}</button>`;
    }
    const valid = b2.valid(unit) && (!b2.draft || !b2.beyond(b2.draft));
    return b`<div class="typed"><input part="unit" id=${unit} class=${valid ? "" : "invalid"} inputmode="numeric" autocomplete="off" .value=${text} aria-invalid=${!valid}
        ?disabled=${disabled} @input=${(e) => this.onType(unit, e)} @change=${(e) => e.stopPropagation()}
        @focus=${(e) => e.target.select()} @blur=${() => b2.complete(unit)} @keydown=${(e) => this.onUnitKey(unit, e)}>
      <label part="caption" for=${unit}>${name}</label></div>`;
  }
  dial(disabled) {
    const b2 = this.behavior, { unit, hour, minute } = b2.state, { angle, length, x, y } = b2.hand;
    const numbers = (kind) => b`<div part=${kind}>${b2.marks.map((m) => b`<span part="number" class=${m.disabled ? "disabled" : ""} style="left:${m.x}%;top:${m.y}%">${m.label}</span>`)}</div>`;
    return b`<div part="dial" role="slider" tabindex=${disabled ? -1 : 0} aria-label=${this.unitName(unit)} aria-valuemin="0" aria-valuemax=${unit === "hour" ? 23 : 59}
      aria-valuenow=${unit === "hour" ? hour : minute} aria-valuetext=${unit === "hour" ? this.hourName : minute} aria-disabled=${disabled ? "true" : A}
      style="--angle:${angle}deg;--length:${length}%;--x:${x}%;--y:${y}%"
      @keydown=${(e) => this.onDialKey(e, disabled)} @pointerdown=${(e) => this.onDown(e, disabled)}
      @pointermove=${(e) => this.onMove(e)} @pointerup=${() => this.onUp()} @pointercancel=${() => {
      this.press = undefined;
    }}>
      ${numbers("numbers")}<span part="track"></span><span part="center"></span><span part="handle"></span>${numbers("covered")}</div>`;
  }
  unitName(unit) {
    return unit === "hour" ? this.texts.messages.hour : this.texts.messages.minute;
  }
  get hourName() {
    const b = this.behavior, { hour } = b.state;
    return b.twelve ? `${hour % 12 || 12} ${b.periods.find((p) => p.value === b.period).label}` : String(hour);
  }
  onType(unit, e) {
    e.stopPropagation();
    const input = e.target;
    this.behavior.type(unit, input.value);
    input.value = this.behavior.state.text[unit];
    if (unit === "hour" && input.value.length === 2 && this.behavior.valid("hour"))
      this.find("#minute").focus();
  }
  onUnitKey(unit, e) {
    const step = { ArrowUp: 1, ArrowDown: -1 }[e.key];
    if (e.isComposing || !step && e.key !== "Enter")
      return;
    e.preventDefault();
    if (step)
      this.behavior.step(step, unit);
    else
      this.behavior.accept();
  }
  onDialKey(e, disabled) {
    const b = this.behavior, { unit } = b.state, far = unit === "hour" ? 3 : 5;
    const step = { ArrowUp: 1, ArrowRight: 1, ArrowDown: -1, ArrowLeft: -1, PageUp: far, PageDown: -far }[e.key];
    if (disabled || !step && e.key !== "Enter")
      return;
    e.preventDefault();
    if (step)
      b.step(step);
    else if (unit === "hour")
      b.show("minute");
    else
      b.accept();
  }
  point(e, exact) {
    const r = e.currentTarget.getBoundingClientRect();
    this.behavior.point((e.clientX - r.left) / r.width - 0.5, (e.clientY - r.top) / r.height - 0.5, exact);
  }
  onDown(e, disabled) {
    if (e.button || disabled)
      return;
    e.currentTarget.setPointerCapture(e.pointerId);
    this.press = { x: e.clientX, y: e.clientY, moved: false };
    this.point(e, false);
  }
  onMove(e) {
    if (!this.press)
      return;
    this.press.moved ||= Math.hypot(e.clientX - this.press.x, e.clientY - this.press.y) > DRAG;
    if (this.press.moved)
      this.point(e, true);
  }
  onUp() {
    if (this.press && this.behavior.state.unit === "hour")
      this.behavior.show("minute");
    this.press = undefined;
  }
}

// components/values/field-time/frame.ts
var fieldTimeHeadless = [tooltipHeadless, fieldHeadless, pickerButtonHeadless, panelHeadless, timePickerHeadless];

// components/values/field-time/element.ts
class FieldTimeElement extends DateTimeElement {
  static component = "field-time";
  static styles = fieldTimeHeadless;
  static defaults = { variant: "outlined" };
  static properties = { mode: {} };
  behavior = new FieldTimeBehavior((reaction) => this.react(reaction));
  get timePicker() {
    return {
      modal: this.option("modal", false),
      buttons: this.option("buttons", headlessPickerButtons),
      icons: { clock: this.designIcon("clock"), keyboard: this.designIcon("keyboard") }
    };
  }
  clock = new TimePickerView(this, this.texts, {
    change: (value) => this.behavior.confirm(value),
    cancel: () => this.behavior.close()
  });
  get action() {
    return this.texts.messages.chooseTime;
  }
  wasOpen = false;
  focusPicker = false;
  constructor() {
    super();
    this.mode = "dial";
  }
  blocks() {
    return this.timePicker.modal;
  }
  willUpdate() {
    super.willUpdate();
    const { open } = this.behavior.state;
    if (open && !this.wasOpen) {
      if (this.clock.used)
        this.mode = this.clock.mode;
      this.clock.open(this.mode);
      this.focusPicker = true;
    }
    this.wasOpen = open;
  }
  updated() {
    super.updated();
    if (this.behavior.state.open && this.focusPicker)
      this.clock.focus();
    this.focusPicker = false;
  }
  popup() {
    const { value, locale } = this.behavior.state, { min, max, disabled } = this;
    return this.dialog(this.clock.render({ value, min, max, locale, disabled }, this.modal, this.timePicker), "", this.texts.messages.selectTime);
  }
}

// components/values/field-time/tag.ts
class H5FieldTime2 extends FieldTimeElement {
}
customElements.define("h5-field-time", H5FieldTime2);

// dist/browser/facet-compact-0.2.0.entries/field-time.ts
install(compact);

export { H5FieldTime2 };
