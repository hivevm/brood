import {
  install,
  b,
  fieldHeadless,
  pickerButtonHeadless,
  panelHeadless,
  tooltipHeadless,
  calendarHeadless,
  compact
} from "./qe1tmd43.js";
import {
  headlessPickerButtons
} from "./e15pcmfk.js";
import {
  DateTimeElement
} from "./hvg0c6gh.js";
import {
  FieldDateBehavior,
  CalendarView
} from "./fz4pkz1b.js";

// components/values/field-date/frame.ts
var fieldDateHeadless = [tooltipHeadless, fieldHeadless, pickerButtonHeadless, panelHeadless, calendarHeadless];

// components/values/field-date/element.ts
class FieldDateElement extends DateTimeElement {
  static component = "field-date";
  static styles = fieldDateHeadless;
  static defaults = { variant: "outlined" };
  behavior = new FieldDateBehavior((reaction) => this.react(reaction));
  get action() {
    return this.texts.messages.chooseDate;
  }
  get calendar() {
    return {
      icons: { previous: this.designIcon("previous"), next: this.designIcon("next"), menu: this.designIcon("menu"), chosen: this.designIcon("chosen") },
      confirms: this.option("confirms", false),
      buttons: this.option("buttons", headlessPickerButtons)
    };
  }
  get narrow() {
    return this.option("narrow", "");
  }
  picker = new CalendarView(this, this.texts, {
    change: ({ value }) => {
      this.behavior.pick(value);
      this.find("button").focus();
    },
    cancel: () => {
      this.behavior.close();
      this.find("button").focus();
    }
  });
  wasOpen = false;
  focusCalendar = false;
  blocks() {
    return !!this.narrow && matchMedia(this.narrow).matches;
  }
  willUpdate() {
    super.willUpdate();
    const { open } = this.behavior.state;
    if (open && !this.wasOpen)
      this.picker.open();
    this.wasOpen = open;
  }
  updated() {
    super.updated();
    if (!this.focusCalendar || !this.behavior.state.open)
      return;
    this.focusCalendar = false;
    this.picker.focus();
  }
  popup() {
    const { value, locale } = this.behavior.state, { min, max, disabled } = this;
    const look = this.calendar;
    const calendar = this.picker.render({ value, start: "", end: "", range: false, confirm: true, min, max, locale, disabled }, this.modal, look);
    if (look.confirms)
      return this.dialog(b`${calendar}`, "", this.modal ? this.texts.messages.selectDate : this.action);
    return b`<div part="panel" id="popup" role="dialog" aria-label=${this.action} popover="manual" @keydown=${this.onEscape}>${calendar}</div>`;
  }
  onButton() {
    super.onButton();
    if (this.behavior.state.open)
      this.focusCalendar = true;
  }
  onKey(e) {
    const { open } = this.behavior.state;
    super.onKey(e);
    if (!open && this.behavior.state.open)
      this.focusCalendar = true;
  }
}

// components/values/field-date/tag.ts
class H5FieldDate2 extends FieldDateElement {
}
customElements.define("h5-field-date", H5FieldDate2);

// dist/browser/facet-compact-0.2.0.entries/field-date.ts
install(compact);

export { H5FieldDate2 };
