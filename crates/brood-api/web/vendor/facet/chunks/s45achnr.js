import {
  i3,
  b,
  px,
  color
} from "./jpbq8dsq.js";
import {
  compactPanelStyles
} from "./2jq6mvmk.js";
import {
  compactPickerFieldStyles
} from "./5ry4eph1.js";
import {
  FieldElement
} from "./3n1cw6xd.js";
import {
  icons
} from "./av7xs81f.js";
import {
  isDate,
  FieldDateBehavior,
  CalendarView,
  baseCompactCalendarStyles
} from "./4xtar8zr.js";
import {
  holds
} from "./vtcx9bbb.js";
import {
  leading,
  clearButton,
  trailing,
  sides
} from "./05m0z5mv.js";
import {
  compactFieldStyles,
  compactSideStyles
} from "./h6jsxw5k.js";
import {
  custom
} from "./vf8y3zjp.js";
// components/values/field-date-range/spec/design.compact.json
var design_compact_default = {
  sizes: { default: { height: 32, padding: 10, radius: 8, outline: 1, outlineFocus: 2, fontSize: 14, lineHeight: 20, labelSize: 12, labelLineHeight: 16, labelGap: 4, supportSize: 12, supportLineHeight: 16, supportGap: 4, icon: 16, iconTarget: 24, iconGap: 8, separatorGap: 6 } },
  variants: {
    outlined: { container: "surface", outline: "outline-strong" }
  },
  colors: { input: "on-surface", label: "on-surface", supporting: "on-surface-muted", hover: "on-surface-muted", focus: "accent", error: "error", icon: "on-surface-muted" },
  minTouchTarget: 24,
  picker: "date-range",
  anatomy: [
    { name: "Container", part: "field", side: "left", ring: true, variants: ["outlined"] },
    { name: "Label text", part: "label", side: "top", variants: ["outlined"] },
    { name: "Start date", part: "start", side: "bottom", at: 0.5, variants: ["outlined"] },
    { name: "End date", part: "end", side: "bottom", at: 0.5, variants: ["outlined"] },
    { name: "Supporting text", part: "support", side: "right", variants: ["outlined"] },
    { name: "Button", part: "icon", side: "top", variants: ["outlined"] }
  ],
  measurements: [
    { name: "Left padding", size: "padding", from: "field.left", to: "input.content.left", side: "top", zone: true, variants: ["outlined"] },
    { name: "Right padding", size: "padding", from: "icon.right", to: "field.right", side: "top", zone: true, variants: ["outlined"] },
    { name: "Icon", size: "icon", from: "icon.left", to: "icon.right", side: "top", variants: ["outlined"] },
    { name: "Height", size: "height", from: "field.top", to: "field.bottom", side: "left", variants: ["outlined"] },
    { name: "Label line height", size: "labelLineHeight", from: "label.top", to: "label.bottom", side: "left", variants: ["outlined"] },
    { name: "Gap to label", size: "labelGap", from: "label.bottom", to: "field.top", side: "right", zone: true, variants: ["outlined"] },
    { name: "Supporting text line height", size: "supportLineHeight", from: "support.content.top", to: "support.content.bottom", side: "left", variants: ["outlined"] },
    { name: "Corner radius", size: "radius", part: "field", style: "border-top-left-radius", variants: ["outlined"] },
    { name: "Input font size", size: "fontSize", part: "input", style: "font-size", variants: ["outlined"] },
    { name: "Label font size", size: "labelSize", part: "label", style: "font-size", variants: ["outlined"] }
  ],
  states: {
    enabled: "Default appearance. The label always stands above the field",
    hovered: "Stronger outline",
    focused: "Outline of 2 px in accent. Focus ring of 2 px on the button, for keyboard focus only",
    error: "Outline and message in the error color",
    disabled: "The whole component at 45 % opacity"
  }
};

// components/values/field-date-range/behavior.ts
class FieldDateRangeBehavior {
  notify;
  state = {
    start: "",
    end: "",
    startText: "",
    endText: "",
    min: "",
    max: "",
    locale: "en",
    required: false,
    open: false,
    disabled: false,
    readOnly: false,
    touched: false,
    customError: "",
    error: null
  };
  from;
  to;
  reported = "/";
  committed = "/";
  constructor(notify = () => {}, now) {
    this.notify = notify;
    this.from = new FieldDateBehavior(undefined, now);
    this.to = new FieldDateBehavior(undefined, now);
    this.sync();
  }
  configure({ start, end, customError, ...patch }) {
    if (customError !== undefined)
      this.state.customError = customError;
    const shared = patch;
    this.from.configure({ ...shared, ...start === undefined ? {} : { value: start } });
    this.to.configure({ ...shared, ...end === undefined ? {} : { value: end } });
    if (start !== undefined || end !== undefined)
      this.reported = this.committed = this.pair;
    if (this.locked)
      this.close();
    this.update();
  }
  input(which, text) {
    if (this.locked)
      return;
    const field = which === "start" ? this.from : this.to;
    field.input(text);
    this.update();
  }
  complete(which) {
    if (this.state.disabled)
      return;
    (which === "start" ? this.from : this.to).commit();
    this.update();
  }
  commit() {
    if (this.state.disabled)
      return;
    this.close();
    this.from.commit();
    this.to.commit();
    this.state.touched = true;
    this.update();
    if (this.pair === this.committed)
      return;
    this.committed = this.pair;
    this.notify("change");
  }
  open() {
    if (this.locked || this.state.open)
      return;
    this.state.open = true;
    this.update();
  }
  close() {
    if (!this.state.open)
      return;
    this.state.open = false;
    this.update();
  }
  toggle() {
    if (this.state.open)
      this.close();
    else
      this.open();
  }
  pick(start, end) {
    if (!this.state.open || !isDate(start) || !isDate(end) || this.from.beyond(start) || this.from.beyond(end))
      return;
    this.from.configure({ value: start });
    this.to.configure({ value: end });
    this.close();
    this.commit();
  }
  get canClear() {
    return !this.locked && (this.state.startText !== "" || this.state.endText !== "");
  }
  clear() {
    if (!this.canClear)
      return;
    this.close();
    this.from.clear();
    this.to.clear();
    this.update();
  }
  reset(start, end) {
    this.close();
    this.from.reset(start);
    this.to.reset(end);
    this.reported = this.committed = this.pair;
    this.state.touched = false;
    this.update();
  }
  get problem() {
    const { customError, start, end } = this.state;
    return custom(customError) ?? this.from.problem ?? this.to.problem ?? (start && end && end < start ? { code: "order" } : null);
  }
  hint(fields) {
    return this.from.hint(fields);
  }
  get locked() {
    return this.state.disabled || this.state.readOnly;
  }
  get pair() {
    return `${this.from.state.value}/${this.to.state.value}`;
  }
  sync() {
    const f = this.from.state, t = this.to.state;
    Object.assign(this.state, {
      start: f.value,
      end: t.value,
      startText: f.text,
      endText: t.text,
      min: f.min,
      max: f.max,
      locale: f.locale,
      required: f.required,
      disabled: f.disabled,
      readOnly: !!f.readOnly
    });
  }
  update() {
    this.sync();
    const { touched, customError } = this.state;
    this.state.error = !this.locked && (touched || customError) ? this.problem : null;
    this.notify();
    if (this.pair === this.reported)
      return;
    this.reported = this.pair;
    this.notify("input");
  }
}

// components/values/field-date-range/element.ts
class FieldDateRangeElement extends FieldElement {
  static properties = {
    variant: { reflect: true },
    start: {},
    end: {},
    min: {},
    max: {},
    locale: {},
    readOnly: { type: Boolean, attribute: "readonly", reflect: true }
  };
  behavior = new FieldDateRangeBehavior((reaction) => this.react(reaction));
  focusCalendar = false;
  rendering = false;
  picker = new CalendarView(this, this.texts, {
    change: ({ start, end }) => {
      this.behavior.pick(start, end);
      this.find("button").focus();
    }
  });
  wasOpen = false;
  constructor(variant) {
    super();
    this.variant = variant;
    this.start = "";
    this.end = "";
    this.min = "";
    this.max = "";
    this.readOnly = false;
    this.locale = "";
    this.addEventListener("focusout", (e) => {
      if (!this.rendering && !holds(this, e.relatedTarget))
        this.behavior.commit();
    });
  }
  disconnectedCallback() {
    super.disconnectedCallback();
    this.behavior.close();
  }
  performUpdate() {
    this.rendering = true;
    try {
      super.performUpdate();
    } finally {
      this.rendering = false;
    }
  }
  react(reaction) {
    this.start = this.behavior.state.start;
    this.end = this.behavior.state.end;
    this.requestUpdate();
    this.emit(reaction);
  }
  push() {
    const { start, end, min, max, required, disabled, readOnly } = this, s = this.behavior.state;
    const config = { start, end, min, max, required, disabled, readOnly, locale: this.locale || this.texts.lang, customError: this.error };
    if (Object.keys(config).some((key) => s[key] !== config[key]))
      this.behavior.configure(config);
  }
  willUpdate() {
    this.push();
    const { open } = this.behavior.state;
    if (open && !this.wasOpen)
      this.picker.open();
    this.wasOpen = open;
  }
  formState() {
    this.submit(this.start || this.end ? [this.start, this.end] : []);
    this.validate(this.disabled || this.readOnly ? "" : this.texts.problem(this.behavior.problem, this.hint), this.find("start"));
  }
  updated() {
    super.updated();
    const { open } = this.behavior.state, popup = this.find("panel");
    if (this.isConnected && open !== popup.matches(":popover-open"))
      popup.togglePopover(open);
    if (!this.focusCalendar || !open)
      return;
    this.focusCalendar = false;
    this.picker.focus();
  }
  formResetCallback() {
    this.behavior.reset(this.getAttribute("start") ?? "", this.getAttribute("end") ?? "");
  }
  find(name) {
    return this.renderRoot.querySelector(`[part="${name}"]`);
  }
  get hint() {
    return this.behavior.hint(this.texts.messages.dateFields);
  }
  ariaTargets() {
    return ["start", "end"].map((which) => ({ control: this.renderRoot.querySelector(`#${which}`), named: !!this.label, nameSuffix: [`${which}-name`] }));
  }
  render() {
    const { error, startText, endText, open } = this.behavior.state, m = this.texts.messages;
    const clear = !this.required && this.behavior.canClear ? [clearButton(m.clear, this.clearIcon, () => {
      this.find("start").focus();
      this.act(() => this.behavior.clear());
    })] : [];
    const buttons = this.readOnly ? clear : [...clear, b`<button part="button" type="button" aria-label=${m.chooseDates} data-tooltip=${m.chooseDates} aria-haspopup="dialog" aria-expanded=${open}
      aria-controls="popup" ?disabled=${this.disabled} @click=${this.onButton} @keydown=${this.onEscape}>
      <svg part="icon" viewBox="0 0 24 24" aria-hidden="true">${this.icons.open}</svg></button>`];
    const side = sides(this, buttons.length);
    return b`
      <div part="field" class="${error ? "error" : ""} ${startText || endText ? "populated" : ""} ${side.classes}" style=${side.style}>
        ${leading(this, () => this.requestUpdate())}
        <div part="input" class="control">
          ${this.input("start", startText, m.startDate)}<span part="separator" aria-hidden="true">–</span>${this.input("end", endText, m.endDate)}
        </div>
        ${trailing(buttons, this.tooltip)}
        <label part="label" id="label" for="start">${this.labelContent}</label>
      </div>
      ${this.popup()}
      ${this.supportText(error, this.required, this.hint)}`;
  }
  input(which, text, name) {
    const { error } = this.behavior.state;
    return b`<input part=${which} id=${which} .value=${text} ?disabled=${this.disabled} ?readonly=${this.readOnly} autocomplete="off" spellcheck="false"
      placeholder=${this.hint} ?required=${this.required} aria-labelledby=${this.label ? `label ${which}-name` : `${which}-name`} aria-invalid=${!!error} aria-describedby="support"
      @input=${(e) => {
      e.stopPropagation();
      this.act(() => this.behavior.input(which, e.target.value));
    }}
      @change=${(e) => {
      e.stopPropagation();
      this.behavior.complete(which);
    }}
      @keydown=${this.onKey}><span class="name" id="${which}-name">${name}</span>`;
  }
  popup() {
    const { start, end, min, max, locale } = this.behavior.state;
    const calendar = { value: "", start, end, range: true, confirm: false, min, max, locale, disabled: this.disabled };
    return b`<div part="panel" id="popup" role="dialog" aria-label=${this.texts.messages.chooseDates} popover="manual" @keydown=${this.onEscape}>
      ${this.picker.render(calendar, false, this.calendar)}</div>`;
  }
  act(action) {
    this.push();
    action();
  }
  onButton() {
    this.act(() => this.behavior.toggle());
    if (this.behavior.state.open)
      this.focusCalendar = true;
  }
  onKey(e) {
    if (e.isComposing)
      return;
    this.onEscape(e);
    if (e.key === "ArrowDown" && !this.behavior.state.open) {
      e.preventDefault();
      this.act(() => this.behavior.open());
      this.focusCalendar = true;
    } else if (e.key === "Enter") {
      this.behavior.commit();
      this.updateComplete.then(() => this.internals.form?.requestSubmit());
    }
  }
  onEscape(e) {
    if (e.key !== "Escape" || !this.behavior.state.open)
      return;
    e.preventDefault();
    e.stopPropagation();
    this.behavior.close();
    this.find("button").focus();
  }
}
// components/shared/pickers/date-range/spec/design.compact.json
var design_compact_default2 = {
  sizes: { default: { padding: 8, header: 28, title: 14, cell: 28, day: 28, dayRadius: 6, daySize: 13, weekdaySize: 12, icon: 16, panelRadius: 8 } },
  variants: {
    range: { container: "container", outline: "outline", text: "on-surface", weekday: "on-surface-muted", selected: "accent-strong", selectedText: "on-accent", today: "outline-strong", range: "accent" }
  },
  anatomy: [
    { name: "Panel beside the field", part: "panel", side: "left", ring: true, at: 0.9 },
    { name: "Container", part: "picker", side: "left", ring: true },
    { name: "Month and year, with previous and next month", part: "title", side: "top" },
    { name: "Weekday", part: "weekday", side: "right" },
    { name: "Start and end", part: "selected", side: "bottom" },
    { name: "Days in the range", part: "between", side: "right" }
  ],
  measurements: [
    { name: "Padding, left", size: "padding", from: "picker.left", to: "calendar.left", side: "bottom", zone: true, across: "picker" },
    { name: "Padding, right", size: "padding", from: "calendar.right", to: "picker.right", side: "bottom", zone: true, across: "picker" },
    { name: "Padding, top", size: "padding", from: "picker.top", to: "header.top", side: "left", zone: true, across: "picker" },
    { name: "Header", size: "header", from: "header.top", to: "header.bottom", side: "left" },
    { name: "Weekdays", size: "cell", from: "weekday.top", to: "weekday.bottom", side: "left" },
    { name: "Day, width", size: "day", from: "selected.left", to: "selected.right", side: "top" },
    { name: "Day, height", size: "day", from: "selected.top", to: "selected.bottom", side: "right" },
    { name: "Day corner radius", size: "dayRadius", part: "selected", style: "border-top-left-radius" },
    { name: "Day font size", size: "daySize", part: "day", style: "font-size" },
    { name: "Weekday font size", size: "weekdaySize", part: "weekday", style: "font-size" },
    { name: "Month and year font size", size: "title", part: "title", style: "font-size" },
    { name: "Panel, corner radius", size: "panelRadius", part: "panel", style: "border-top-left-radius" }
  ],
  states: {
    enabled: "Default appearance. The days from start to end in a light shade of the color of the range (16 %)",
    hovered: "Shade of 6 % on buttons and days. Until the end is chosen: the range up to the day under the pointer",
    focused: "Focus ring of 2 px on the buttons and on a day, for keyboard focus only. Until the end is chosen: the range up to the active day",
    pressed: "Shade of 12 %",
    disabled: "Days beyond the limits at 38 % opacity"
  }
};

// components/shared/compact/date-range.ts
var d = design_compact_default2.sizes.default;
var c = design_compact_default2.variants.range;
var compactDateRangeStyles = [compactPanelStyles(d.panelRadius, c), baseCompactCalendarStyles(d, c), i3`
  /* The range: a light shade of its color. */
  [part~="cell"]:is([part~="start"], [part~="between"], [part~="end"]) { background: color-mix(in srgb, ${color(c.range)} 16%, ${color(c.container)}); }
  [part~="cell"][part~="start"] { border-radius: ${px(d.dayRadius)} 0 0 ${px(d.dayRadius)}; }
  [part~="cell"][part~="end"] { border-radius: 0 ${px(d.dayRadius)} ${px(d.dayRadius)} 0; }
  @media (forced-colors: active) { [part~="between"] { outline: 1px solid Highlight; outline-offset: -3px; } }
`];
var compactDateRange = {
  icons: { previous: icons.previous, next: icons.next, menu: icons.arrowDown, chosen: icons.check },
  confirms: false,
  actions: () => b``
};

// components/values/field-date-range/renderers/compact.ts
var d2 = design_compact_default.sizes.default;

class H5FieldDateRange2 extends FieldDateRangeElement {
  icons = { open: icons.calendar };
  clearIcon = icons.close;
  calendar = compactDateRange;
  constructor() {
    super("outlined");
  }
  static styles = [compactFieldStyles(d2, { ...design_compact_default.colors, ...design_compact_default.variants.outlined }), compactSideStyles(d2, design_compact_default.colors), compactPickerFieldStyles(design_compact_default.colors), i3`
    :host { width: 260px; }
    .control { display: flex; align-items: center; }
    .control input {
      flex: 1; width: 0; min-width: 0; margin: 0; padding: 0; border: 0; outline: 0; background: transparent;
      font: inherit; line-height: inherit; color: inherit;
    }
    .control input::placeholder { color: ${color(design_compact_default.colors.supporting)}; opacity: 1; }
    [part="separator"] { flex: none; padding: 0 ${px(d2.separatorGap)}; color: ${color(design_compact_default.colors.supporting)}; }
  `, ...compactDateRangeStyles];
}
customElements.define("h5-field-date-range", H5FieldDateRange2);
export { H5FieldDateRange2 };
