import {
  EMPTY,
  dateFormat,
  DateTimeBehavior,
  compactPanelStyles,
  compactPickerActions
} from "./2jq6mvmk.js";
import {
  i3,
  b,
  A,
  px,
  color,
  tint,
  font,
  focusRing
} from "./jpbq8dsq.js";
import {
  i,
  compactPickerFieldStyles
} from "./5ry4eph1.js";
import {
  icons
} from "./av7xs81f.js";
import {
  DateTimeElement
} from "./skty28de.js";
import {
  compactFieldStyles,
  compactSideStyles
} from "./h6jsxw5k.js";
// components/values/field-time/spec/design.compact.json
var design_compact_default = {
  sizes: { default: { height: 32, padding: 10, radius: 8, outline: 1, outlineFocus: 2, fontSize: 14, lineHeight: 20, labelSize: 12, labelLineHeight: 16, labelGap: 4, supportSize: 12, supportLineHeight: 16, supportGap: 4, icon: 16, iconTarget: 24, iconGap: 8 } },
  variants: {
    outlined: { container: "surface", outline: "outline-strong" }
  },
  colors: { input: "on-surface", label: "on-surface", supporting: "on-surface-muted", hover: "on-surface-muted", focus: "accent", error: "error", icon: "on-surface-muted" },
  picker: "time-picker",
  anatomy: [
    { name: "Container", part: "field", side: "left", ring: true, variants: ["outlined"] },
    { name: "Label text", part: "label", side: "top", variants: ["outlined"] },
    { name: "Input text", part: "input", side: "bottom", at: 0.8, variants: ["outlined"] },
    { name: "Supporting text", part: "support", side: "right", variants: ["outlined"] },
    { name: "Button", part: "icon", side: "top", variants: ["outlined"] }
  ],
  measurements: [
    { name: "Left padding", size: "padding", from: "field.left", to: "input.content.left", side: "top", zone: true, variants: ["outlined"] },
    { name: "Gap to icon", size: "iconGap", from: "input.content.right", to: "icon.left", side: "top", zone: true, variants: ["outlined"] },
    { name: "Right padding", size: "padding", from: "icon.right", to: "field.right", side: "top", zone: true, variants: ["outlined"] },
    { name: "Icon", size: "icon", from: "icon.left", to: "icon.right", side: "top", variants: ["outlined"] },
    { name: "Height", size: "height", from: "field.top", to: "field.bottom", side: "left", variants: ["outlined"] },
    { name: "Label line height", size: "labelLineHeight", from: "label.top", to: "label.bottom", side: "left", variants: ["outlined"] },
    { name: "Gap to label", size: "labelGap", from: "label.bottom", to: "field.top", side: "right", zone: true, variants: ["outlined"] },
    { name: "Supporting text line height", size: "supportLineHeight", from: "support.content.top", to: "support.content.bottom", side: "left", variants: ["outlined"] },
    { name: "Gap to supporting text", size: "supportGap", from: "field.bottom", to: "support.content.top", side: "right", zone: true, across: "support", variants: ["outlined"] },
    { name: "Corner radius", size: "radius", part: "field", style: "border-top-left-radius", variants: ["outlined"] },
    { name: "Input font size", size: "fontSize", part: "input", style: "font-size", variants: ["outlined"] },
    { name: "Input line height", size: "lineHeight", part: "input", style: "line-height", variants: ["outlined"] },
    { name: "Label font size", size: "labelSize", part: "label", style: "font-size", variants: ["outlined"] },
    { name: "Supporting text font size", size: "supportSize", part: "support", style: "font-size", variants: ["outlined"] }
  ],
  states: {
    enabled: "Default appearance. The label always stands above the field",
    hovered: "Stronger outline",
    focused: "Outline of 2 px in accent. Focus ring of 2 px on the button, for keyboard focus only",
    error: "Outline and message in the error color",
    disabled: "The whole component at 45 % opacity"
  }
};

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
    return i(this.openings, b`<div part="picker" class="${input ? "input" : "dial"} ${modal ? "modal" : ""}">
      <div part="headline" id="name">${input ? m.enterTime : m.selectTime}</div>
      <div part="clock" class=${b2.twelve ? "twelve" : ""}>
        <div class="units">${this.unit("hour", config.disabled)}<span part="separator" aria-hidden="true">:</span>${this.unit("minute", config.disabled)}</div>
        ${b2.twelve ? b`<div part="periods" role="group" aria-label=${m.halfOfDay}>${b2.periods.map(({ value, label }) => b`
          <button part="period ${value === b2.period ? "current" : ""}" type="button" aria-pressed=${value === b2.period} ?disabled=${config.disabled || !b2.hasPeriod(value)}
            @click=${() => b2.setPeriod(value)}>${label}</button>`)}</div>` : A}
      </div>
      ${input ? b`<div part="note" role="alert">${note}</div>` : this.dial(config.disabled)}
      ${look.actions(m, this.mode, config.disabled, () => b2.cancel(), () => b2.accept(), b2.canConfirm, toggle)}</div>`);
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

// components/values/field-time/element.ts
class FieldTimeElement extends DateTimeElement {
  static properties = { mode: {} };
  behavior = new FieldTimeBehavior((reaction) => this.react(reaction));
  clock = new TimePickerView(this, this.texts, {
    change: (value) => this.behavior.confirm(value),
    cancel: () => this.behavior.close()
  });
  get action() {
    return this.texts.messages.chooseTime;
  }
  wasOpen = false;
  focusPicker = false;
  constructor(variant) {
    super(variant);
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
// components/shared/pickers/time-picker/spec/design.compact.json
var design_compact_default2 = {
  sizes: { default: { padding: 12, headlineSize: 12, headlineLineHeight: 16, headlineGap: 8, unitWidth: 56, unitHeight: 40, unitRadius: 6, unitSize: 24, separator: 16, periodWidth: 40, periodHeight: 52, periodGap: 8, periodSize: 12, dialGap: 12, dial: 200, numberSize: 13, handle: 28, center: 6, track: 2, actionsGap: 12, captionGap: 4, captionSize: 12, panelRadius: 8 } },
  variants: {
    dial: { container: "container", panelOutline: "outline", headline: "on-surface-muted", unit: "fill", unitText: "on-surface", current: "accent-strong", currentText: "on-accent", outline: "outline", period: "on-surface", periodCurrent: "accent-strong", periodCurrentText: "on-accent", dial: "fill", number: "on-surface", hand: "accent-strong", handText: "on-accent" },
    input: { container: "surface", text: "on-surface", outline: "outline-strong", focus: "accent", caption: "on-surface-muted" }
  },
  colors: { error: "error" },
  anatomy: [
    { name: "Panel beside the field", part: "panel", side: "left", ring: true, at: 0.9, variants: ["dial", "input"] },
    { name: "Container", part: "picker", side: "left", ring: true, variants: ["dial", "input"] },
    { name: "Hour and minute", part: "unit", side: "left", variants: ["dial", "input"] },
    { name: "Half of the day", part: "periods", side: "right", variants: ["dial", "input"] },
    { name: "Clock dial", part: "dial", side: "left", ring: true, variants: ["dial"] },
    { name: "Handle", part: "handle", side: "right", variants: ["dial"] },
    { name: "Name of the input", part: "caption", side: "left", variants: ["input"] },
    { name: "Switch between dial and input", part: "mode", side: "bottom", variants: ["dial", "input"] },
    { name: "Cancel and OK", part: "actions", side: "right", ring: true, variants: ["dial", "input"] }
  ],
  measurements: [
    { name: "Padding, top", size: "padding", from: "picker.top", to: "headline.top", side: "left", zone: true, across: "picker", variants: ["dial", "input"] },
    { name: "Padding, left", size: "padding", from: "picker.left", to: "clock.left", side: "bottom", zone: true, across: "picker", variants: ["dial", "input"] },
    { name: "Hour, width", size: "unitWidth", from: "unit.left", to: "unit.right", side: "top", variants: ["dial", "input"] },
    { name: "Hour, height", size: "unitHeight", from: "unit.top", to: "unit.bottom", side: "left", variants: ["dial", "input"] },
    { name: "Half of the day, width", size: "periodWidth", from: "periods.left", to: "periods.right", side: "top", variants: ["dial", "input"] },
    { name: "Gap above the dial", size: "dialGap", from: "clock.bottom", to: "dial.top", side: "left", zone: true, variants: ["dial"] },
    { name: "Dial", size: "dial", from: "dial.top", to: "dial.bottom", side: "left", variants: ["dial"] },
    { name: "Handle", size: "handle", from: "handle.top", to: "handle.bottom", side: "right", variants: ["dial"] },
    { name: "Gap above the actions", size: "actionsGap", from: "dial.bottom", to: "actions.top", side: "left", zone: true, variants: ["dial"] },
    { name: "Hour, corner radius", size: "unitRadius", part: "unit", style: "border-top-left-radius", variants: ["dial", "input"] },
    { name: "Hour font size", size: "unitSize", part: "unit", style: "font-size", variants: ["dial", "input"] },
    { name: "Number font size", size: "numberSize", part: "number", style: "font-size", variants: ["dial"] },
    { name: "Panel, corner radius", size: "panelRadius", part: "panel", style: "border-top-left-radius", variants: ["dial", "input"] }
  ],
  states: {
    enabled: "Default appearance",
    hovered: "Shade of 6 % on the buttons",
    focused: "Focus ring of 2 px on the buttons and the dial, for keyboard focus only. An input: outline of 2 px in accent",
    pressed: "Shade of 12 %",
    disabled: "Numbers and buttons beyond the limits at 45 % opacity"
  }
};

// components/shared/compact/time-picker.ts
var d = design_compact_default2.sizes.default;
var { dial, input } = design_compact_default2.variants;
var compactTimePickerStyles = [compactPanelStyles(d.panelRadius, { container: dial.container, outline: dial.panelOutline }), i3`
  [part="picker"] { box-sizing: border-box; padding: ${px(d.padding)}; background: ${color(dial.container)}; color: ${color(dial.unitText)}; font-family: ${font}; text-align: start; }
  [part="picker"] button { box-sizing: border-box; margin: 0; padding: 0; border: 0; background: transparent; color: inherit; font: inherit; cursor: pointer; }
  [part="picker"] :is(button, [part="dial"]):focus-visible { ${focusRing} }
  [part="picker"] button:disabled { cursor: default; opacity: .45; }
  [part="headline"] { margin-bottom: ${px(d.headlineGap)}; font-size: ${px(d.headlineSize)}; line-height: ${px(d.headlineLineHeight)}; font-weight: 600; color: ${color(dial.headline)}; }

  /* Always from left to right, like the time itself. */
  [part="clock"] { display: flex; align-items: center; gap: ${px(d.periodGap)}; direction: ltr; justify-content: center; }
  .units { display: flex; align-items: center; }
  [part="picker"] [part~="unit"] {
    box-sizing: border-box; display: block; width: ${px(d.unitWidth)}; height: ${px(d.unitHeight)}; border-radius: ${px(d.unitRadius)}; background: ${color(dial.unit)}; color: ${color(dial.unitText)};
    font-size: ${px(d.unitSize)}; line-height: ${px(d.unitHeight)}; text-align: center; font-variant-numeric: tabular-nums;
  }
  [part="picker"] button[part~="unit"]:not(:disabled):hover { background: ${tint(color(dial.unit).toString(), 6)}; }
  [part="picker"] [part~="current"][part~="unit"] { background: ${color(dial.current)}; color: ${color(dial.currentText)}; }
  [part="separator"] { width: ${px(d.separator)}; font-size: ${px(d.unitSize)}; text-align: center; }
  /* Two targets of at least 24 px above each other (WCAG 2.5.8), so the periods are higher than the units. */
  [part="periods"] { box-sizing: border-box; display: flex; flex-direction: column; width: ${px(d.periodWidth)}; height: ${px(d.periodHeight)}; border: 1px solid ${color(dial.outline)}; border-radius: ${px(d.unitRadius)}; overflow: hidden; }
  [part="picker"] [part~="period"] { flex: 1; min-height: 0; color: ${color(dial.period)}; font-size: ${px(d.periodSize)}; }
  [part="picker"] [part~="period"] + [part~="period"] { border-top: 1px solid ${color(dial.outline)}; }
  [part="picker"] [part~="period"]:not(:disabled):hover { background: ${tint("transparent", 6)}; }
  [part="picker"] [part~="period"][part~="current"] { background: ${color(dial.periodCurrent)}; color: ${color(dial.periodCurrentText)}; }

  [part="dial"] { position: relative; width: ${px(d.dial)}; height: ${px(d.dial)}; margin: ${px(d.dialGap)} auto 0; border-radius: 50%; background: ${color(dial.dial)}; color: ${color(dial.number)}; touch-action: none; user-select: none; cursor: pointer; direction: ltr; }
  [part="dial"][aria-disabled="true"] { cursor: default; opacity: .45; }
  [part="number"] { position: absolute; translate: -50% -50%; font-size: ${px(d.numberSize)}; line-height: 20px; pointer-events: none; }
  [part="number"].disabled { opacity: .45; }
  [part="center"], [part="handle"] { position: absolute; translate: -50% -50%; border-radius: 50%; background: ${color(dial.hand)}; pointer-events: none; }
  [part="center"] { left: 50%; top: 50%; width: ${px(d.center)}; height: ${px(d.center)}; }
  [part="handle"] { left: var(--x); top: var(--y); width: ${px(d.handle)}; height: ${px(d.handle)}; }
  [part="track"] { position: absolute; left: calc(50% - ${px(d.track / 2)}); bottom: 50%; width: ${px(d.track)}; height: var(--length); background: ${color(dial.hand)}; transform-origin: bottom; rotate: var(--angle); pointer-events: none; }
  /* The numbers again in the color for the handle, but only as far as it covers them. */
  [part="covered"] { position: absolute; inset: 0; clip-path: circle(${px(d.handle / 2)} at var(--x) var(--y)); color: ${color(dial.handText)}; pointer-events: none; }

  .typed { width: ${px(d.unitWidth)}; }
  [part="picker"].input [part~="unit"] { margin: 0; padding: 0; border: 0; outline: 0; font-family: inherit; background: ${color(input.container)}; color: ${color(input.text)}; box-shadow: inset 0 0 0 1px ${color(input.outline)}; }
  [part="picker"].input [part~="unit"]:focus { box-shadow: inset 0 0 0 2px ${color(input.focus)}; }
  [part="picker"].input [part~="unit"].invalid { box-shadow: inset 0 0 0 2px ${color(design_compact_default2.colors.error)}; }
  [part="caption"] { display: block; margin-top: ${px(d.captionGap)}; font-size: ${px(d.captionSize)}; line-height: 16px; color: ${color(input.caption)}; }
  [part="note"] { margin-top: 8px; font-size: ${px(d.captionSize)}; line-height: 16px; color: ${color(design_compact_default2.colors.error)}; }
  [part="note"]:empty { display: none; }

  [part="actions"] { display: flex; align-items: center; justify-content: flex-end; gap: 8px; margin-top: ${px(d.actionsGap)}; }
  [part="mode"] { margin-inline-end: auto; }
  @media (forced-colors: active) {
    [part="dial"], [part~="unit"] { border: 1px solid CanvasText; }
    [part="picker"] [part~="current"] { outline: 2px solid Highlight; outline-offset: -2px; }
    [part="track"], [part="center"], [part="handle"] { forced-color-adjust: none; background: Highlight; }
    [part="covered"] { forced-color-adjust: none; color: HighlightText; }
  }
`];
var compactTimePicker = {
  modal: false,
  actions: (m, mode, disabled, cancel, confirm, canConfirm, toggle) => compactPickerActions(m, cancel, confirm, canConfirm, b`<h5-icon-button part="mode" aria-label=${mode === "input" ? m.useClock : m.typeTime} ?disabled=${disabled} @click=${toggle}>
      <svg viewBox="0 0 24 24" aria-hidden="true">${mode === "input" ? icons.clock : icons.keyboard}</svg></h5-icon-button>`)
};

// components/values/field-time/renderers/compact.ts
var d2 = design_compact_default.sizes.default;

class H5FieldTime2 extends FieldTimeElement {
  icons = { open: icons.clock };
  clearIcon = icons.close;
  timePicker = compactTimePicker;
  constructor() {
    super("outlined");
  }
  static styles = [compactFieldStyles(d2, { ...design_compact_default.colors, ...design_compact_default.variants.outlined }), compactSideStyles(d2, design_compact_default.colors), compactPickerFieldStyles(design_compact_default.colors), ...compactTimePickerStyles];
}
customElements.define("h5-field-time", H5FieldTime2);
export { H5FieldTime2 };
