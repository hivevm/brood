import {
  i3,
  b,
  A,
  px,
  color
} from "./jpbq8dsq.js";
import {
  icons
} from "./pxrb93fj.js";
import {
  OptionsFieldElement,
  compactOptionListStyles
} from "./33zfg2qm.js";
import {
  inOrder,
  toggled
} from "./x3xp0sh1.js";
import {
  compactFieldStyles
} from "./h6jsxw5k.js";
import {
  custom
} from "./vf8y3zjp.js";
import {
  ListBehavior
} from "./t95grjeq.js";
// components/values/select/spec/design.compact.json
var design_compact_default = {
  sizes: { default: { height: 32, padding: 10, radius: 8, outline: 1, outlineFocus: 2, fontSize: 14, lineHeight: 20, labelSize: 12, labelLineHeight: 16, labelGap: 4, supportSize: 12, supportLineHeight: 16, supportGap: 4, icon: 20, iconGap: 8 } },
  variants: {
    outlined: { container: "surface", outline: "outline-strong" }
  },
  colors: { input: "on-surface", label: "on-surface", supporting: "on-surface-muted", icon: "on-surface-muted", hover: "on-surface-muted", focus: "accent", error: "error" },
  picker: "option-list",
  anatomy: [
    { name: "Container", part: "field", side: "left", ring: true, variants: ["outlined"] },
    { name: "Label text", part: "label", side: "top", variants: ["outlined"] },
    { name: "Input text", part: "control", side: "bottom", at: 0.8, variants: ["outlined"] },
    { name: "Supporting text", part: "support", side: "right", variants: ["outlined"] },
    { name: "Trailing icon", part: "icon", side: "top", variants: ["outlined"] }
  ],
  measurements: [
    { name: "Left padding", size: "padding", from: "field.left", to: "control.content.left", side: "top", zone: true, variants: ["outlined"] },
    { name: "Gap to icon", size: "iconGap", from: "control.content.right", to: "icon.left", side: "top", zone: true, variants: ["outlined"] },
    { name: "Right padding", size: "padding", from: "icon.right", to: "field.right", side: "top", zone: true, variants: ["outlined"] },
    { name: "Icon", size: "icon", from: "icon.left", to: "icon.right", side: "top", variants: ["outlined"] },
    { name: "Height", size: "height", from: "field.top", to: "field.bottom", side: "left", variants: ["outlined"] },
    { name: "Label line height", size: "labelLineHeight", from: "label.top", to: "label.bottom", side: "left", variants: ["outlined"] },
    { name: "Gap to label", size: "labelGap", from: "label.bottom", to: "field.top", side: "right", zone: true, variants: ["outlined"] },
    { name: "Supporting text line height", size: "supportLineHeight", from: "support.content.top", to: "support.content.bottom", side: "left", variants: ["outlined"] },
    { name: "Gap to supporting text", size: "supportGap", from: "field.bottom", to: "support.content.top", side: "right", zone: true, across: "support", variants: ["outlined"] },
    { name: "Corner radius", size: "radius", part: "field", style: "border-top-left-radius", variants: ["outlined"] },
    { name: "Input font size", size: "fontSize", part: "control", style: "font-size", variants: ["outlined"] },
    { name: "Input line height", size: "lineHeight", part: "control", style: "line-height", variants: ["outlined"] },
    { name: "Label font size", size: "labelSize", part: "label", style: "font-size", variants: ["outlined"] },
    { name: "Supporting text font size", size: "supportSize", part: "support", style: "font-size", variants: ["outlined"] }
  ],
  states: {
    enabled: "Default appearance. The label always stands above the field",
    hovered: "Stronger outline",
    focused: "Outline of 2 px in accent",
    error: "Outline and message in the error color",
    disabled: "The whole component at 45 % opacity"
  }
};

// components/values/select/behavior.ts
class SelectBehavior extends ListBehavior {
  notify;
  state = {
    options: [],
    value: "",
    values: [],
    multiple: false,
    open: false,
    active: -1,
    required: false,
    disabled: false,
    touched: false,
    customError: "",
    error: null
  };
  constructor(notify = () => {}) {
    super();
    this.notify = notify;
  }
  configure({ value, values, ...patch }) {
    Object.assign(this.state, patch);
    const next = values ?? (value === undefined ? this.state.values : value ? [value] : []);
    this.update(this.choose(next));
    this.settle();
  }
  get selected() {
    return this.state.options.findIndex((o) => this.state.values.includes(o.value));
  }
  isSelected(index) {
    const option = this.state.options[index];
    return !!option && this.state.values.includes(option.value);
  }
  select(index = this.state.active) {
    const option = this.state.options[index];
    if (this.state.disabled || option?.disabled)
      return;
    if (this.state.multiple) {
      if (!option)
        return;
      this.update({ ...this.choose(toggled(this.state.options, this.state.values, option.value)), active: index });
      this.notify("input");
      this.notify("change");
      return;
    }
    const changed = option !== undefined && option.value !== this.state.value;
    if (changed)
      this.update({ value: option.value, values: [option.value] });
    this.close();
    if (!changed)
      return;
    this.notify("input");
    this.notify("change");
  }
  commit() {
    if (this.state.disabled)
      return;
    this.close();
    this.update({ touched: true });
  }
  reset(values) {
    this.close();
    this.update({ ...this.choose(typeof values === "string" ? values ? [values] : [] : values), touched: false });
  }
  get problem() {
    const { customError, required, values } = this.state;
    return custom(customError) ?? (required && !values.length ? { code: "required" } : null);
  }
  get start() {
    return this.enabled.includes(this.selected) ? this.selected : super.start;
  }
  choose(values) {
    const all = inOrder(this.state.options, values);
    const chosen = this.state.multiple ? all : all.slice(0, 1);
    return { value: chosen[0] ?? "", values: chosen };
  }
  update(patch) {
    Object.assign(this.state, patch);
    const { touched, customError, disabled } = this.state;
    this.state.error = !disabled && (touched || customError) ? this.problem : null;
    this.notify();
  }
}

// components/values/select/element.ts
class SelectElement extends OptionsFieldElement {
  behavior = new SelectBehavior((reaction) => this.react(reaction));
  get control() {
    return this.find("control");
  }
  get text() {
    const { options, values } = this.behavior.state;
    return values.map((v) => options.find((o) => o.value === v)?.label).filter(Boolean).join(", ");
  }
  ariaTargets() {
    return [{ control: this.renderRoot.querySelector(".control"), named: !!this.label }, { control: this.renderRoot.querySelector("#menu"), named: !!this.label }];
  }
  render() {
    const { error, open, active, options } = this.behavior.state;
    const { text } = this;
    return b`
      <div part="field" class="${error ? "error" : ""} ${text ? "populated" : ""}" @click=${() => this.act(() => this.behavior.toggle())}>
        <div part="control" class="control" role="combobox" tabindex=${this.disabled ? -1 : 0}
          aria-haspopup="listbox" aria-controls="menu" aria-expanded=${open} aria-activedescendant=${open ? `option-${active}` : A}
          aria-labelledby=${this.label ? "label" : A} aria-describedby="support" aria-required=${this.required} aria-invalid=${!!error} aria-disabled=${this.disabled}
          @keydown=${this.onKey} @blur=${() => this.behavior.commit()}><span>${text}</span></div>
        <span part="label" id="label">${this.labelContent}</span>
        <svg part="icon" viewBox="0 0 24 24" aria-hidden="true">${open ? this.icons.collapse : this.icons.expand}</svg>
      </div>
      ${this.menu(options.map((_, i) => i))}
      ${this.supportText(error, this.required)}`;
  }
  onKey(e) {
    if (e.isComposing)
      return;
    this.push();
    const b = this.behavior;
    const { open, multiple } = b.state;
    const keys = {
      Home: () => {
        b.open();
        b.move(-Infinity);
      },
      End: () => {
        b.open();
        b.move(Infinity);
      },
      ...open ? {
        ArrowDown: () => b.move(1),
        ArrowUp: () => e.altKey ? multiple ? b.close() : b.select() : b.move(-1),
        PageDown: () => b.move(10),
        PageUp: () => b.move(-10),
        Enter: () => b.select(),
        " ": () => b.select(),
        Tab: () => multiple ? b.close() : b.select(),
        Escape: () => b.close()
      } : { ArrowDown: () => b.open(), ArrowUp: () => b.open(), Enter: () => b.open(), " ": () => b.open() }
    };
    const typed = e.key.length === 1 && !e.ctrlKey && !e.metaKey && !e.altKey && (e.key !== " " || b.searching());
    const action = typed ? () => b.search(e.key) : Object.hasOwn(keys, e.key) ? keys[e.key] : undefined;
    if (!action)
      return;
    action();
    if (e.key === "Tab")
      return;
    e.preventDefault();
    e.stopPropagation();
  }
}

// components/values/select/renderers/compact.ts
var d = design_compact_default.sizes.default;

class H5Select2 extends SelectElement {
  icons = { expand: icons.arrowDown, collapse: icons.arrowUp };
  constructor() {
    super("outlined");
  }
  static styles = [compactFieldStyles(d, { ...design_compact_default.colors, ...design_compact_default.variants.outlined }), i3`
    [part="field"] { anchor-name: --field; cursor: pointer; }
    .control { display: flex; align-items: center; padding-right: ${px(d.iconGap)}; user-select: none; }
    /* A press on the label only moves the focus, as with a native select. */
    [part="label"] { pointer-events: none; }
    [part="icon"] { flex: none; width: ${px(d.icon)}; height: ${px(d.icon)}; margin-right: ${px(d.padding)}; pointer-events: none; fill: ${color(design_compact_default.colors.icon)}; }
  `, compactOptionListStyles(d.height)];
}
customElements.define("h5-select", H5Select2);
export { H5Select2 };
