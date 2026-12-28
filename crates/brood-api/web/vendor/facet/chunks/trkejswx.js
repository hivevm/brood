import {
  b
} from "./jpbq8dsq.js";
import {
  compactPickerFieldStyles
} from "./5ry4eph1.js";
import {
  icons
} from "./av7xs81f.js";
import {
  FieldDateBehavior,
  CalendarView,
  compactCalendarStyles,
  compactCalendar
} from "./4xtar8zr.js";
import {
  DateTimeElement
} from "./skty28de.js";
import {
  compactFieldStyles,
  compactSideStyles
} from "./h6jsxw5k.js";
// components/values/field-date/spec/design.compact.json
var design_compact_default = {
  sizes: { default: { height: 32, padding: 10, radius: 8, outline: 1, outlineFocus: 2, fontSize: 14, lineHeight: 20, labelSize: 12, labelLineHeight: 16, labelGap: 4, supportSize: 12, supportLineHeight: 16, supportGap: 4, icon: 16, iconTarget: 24, iconGap: 8 } },
  variants: {
    outlined: { container: "surface", outline: "outline-strong" }
  },
  colors: { input: "on-surface", label: "on-surface", supporting: "on-surface-muted", hover: "on-surface-muted", focus: "accent", error: "error", icon: "on-surface-muted" },
  picker: "calendar",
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

// components/values/field-date/element.ts
class FieldDateElement extends DateTimeElement {
  behavior = new FieldDateBehavior((reaction) => this.react(reaction));
  get action() {
    return this.texts.messages.chooseDate;
  }
  narrow = "";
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
    const calendar = this.picker.render({ value, start: "", end: "", range: false, confirm: true, min, max, locale, disabled }, this.modal, this.calendar);
    if (this.calendar.confirms)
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

// components/values/field-date/renderers/compact.ts
var d = design_compact_default.sizes.default;

class H5FieldDate2 extends FieldDateElement {
  icons = { open: icons.calendar };
  clearIcon = icons.close;
  calendar = compactCalendar;
  constructor() {
    super("outlined");
  }
  static styles = [compactFieldStyles(d, { ...design_compact_default.colors, ...design_compact_default.variants.outlined }), compactSideStyles(d, design_compact_default.colors), compactPickerFieldStyles(design_compact_default.colors), ...compactCalendarStyles];
}
customElements.define("h5-field-date", H5FieldDate2);
export { H5FieldDate2 };
