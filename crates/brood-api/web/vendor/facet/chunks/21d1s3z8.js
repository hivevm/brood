import {
  install,
  b,
  fieldDateRangeHeadless,
  compact
} from "./qe1tmd43.js";
import {
  headlessPickerButtons
} from "./e15pcmfk.js";
import {
  FieldElement
} from "./p6233tyh.js";
import {
  isDate,
  FieldDateBehavior,
  CalendarView
} from "./fz4pkz1b.js";
import {
  holds
} from "./jzqrj6hv.js";
import {
  leading,
  clearButton,
  trailing,
  sides
} from "./2gkxw3wf.js";
import {
  custom
} from "./vf8y3zjp.js";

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
  static component = "field-date-range";
  static styles = fieldDateRangeHeadless;
  static defaults = { variant: "outlined" };
  static properties = {
    variant: { reflect: true },
    start: {},
    end: {},
    min: {},
    max: {},
    locale: {},
    readOnly: { type: Boolean, attribute: "readonly", reflect: true }
  };
  get calendar() {
    return { icons: { previous: this.designIcon("previous"), next: this.designIcon("next"), menu: this.designIcon("menu"), chosen: this.designIcon("chosen") }, confirms: false, buttons: headlessPickerButtons };
  }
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
  constructor() {
    super();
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
    const clear = !this.required && this.behavior.canClear ? [clearButton(m.clear, this.designIcon("clear"), () => {
      this.find("start").focus();
      this.act(() => this.behavior.clear());
    })] : [];
    const buttons = this.readOnly ? clear : [...clear, b`<button part="button" type="button" aria-label=${m.chooseDates} data-tooltip=${m.chooseDates} aria-haspopup="dialog" aria-expanded=${open}
      aria-controls="popup" ?disabled=${this.disabled} @click=${this.onButton} @keydown=${this.onEscape}>
      <svg part="icon" viewBox="0 0 24 24" aria-hidden="true">${this.designIcon("open")}</svg></button>`];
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

// components/values/field-date-range/tag.ts
class H5FieldDateRange2 extends FieldDateRangeElement {
}
customElements.define("h5-field-date-range", H5FieldDateRange2);

// dist/browser/facet-compact-0.2.0.entries/field-date-range.ts
install(compact);

export { H5FieldDateRange2 };
