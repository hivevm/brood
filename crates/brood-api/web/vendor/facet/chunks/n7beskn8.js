import {
  i3,
  b,
  A,
  same,
  px,
  color
} from "./jpbq8dsq.js";
import {
  FieldElement
} from "./3n1cw6xd.js";
import {
  reveal
} from "./9nfy9hs1.js";
import {
  readOptions,
  observeOptions
} from "./tptd837q.js";
import {
  compactMenuStyles
} from "./xpqzss00.js";

// components/shared/pickers/option-list/view.ts
function optionList({ options, visible, active, isSelected, select, prefix = "option-" }) {
  const groups = visible.map((i) => options[i].group).filter((g, i, all) => i === 0 || g !== all[i - 1]);
  const item = (option, index) => b`<div part="option" id="${prefix}${index}" role="option" class=${index === active ? "active" : ""}
    aria-selected=${isSelected(index)} aria-disabled=${option.disabled} @click=${() => select(index)}><span part="text">${option.label}</span></div>`;
  let at = 0;
  return b`${groups.map((group) => {
    const items = [];
    while (at < visible.length && options[visible[at]].group === group)
      items.push(item(options[visible[at]], visible[at++]));
    return group ? b`<div role="group" aria-label=${group}><div part="group" aria-hidden="true">${group}</div>${items}</div>` : items;
  })}`;
}

// components/shared/options-field-element.ts
class OptionsFieldElement extends FieldElement {
  static properties = {
    variant: { reflect: true },
    value: {},
    values: { attribute: false },
    multiple: { type: Boolean, reflect: true }
  };
  observer;
  started = false;
  constructor(variant) {
    super();
    this.variant = variant;
    this.value = "";
    this.values = [];
    this.multiple = false;
  }
  react(reaction) {
    const { value, values } = this.behavior.state;
    this.value = value;
    if (!same(this.values, values))
      this.values = [...values];
    this.requestUpdate();
    this.emit(reaction);
  }
  connectedCallback() {
    super.connectedCallback();
    const read = () => {
      this.push();
      this.behavior.configure({ options: readOptions(this) });
    };
    this.observer = observeOptions(this, read);
    if (!this.started && this.multiple && !this.value && !this.values.length)
      this.values = this.defaults();
    this.started = true;
    read();
  }
  disconnectedCallback() {
    super.disconnectedCallback();
    this.observer?.disconnect();
    this.behavior.close();
  }
  defaults() {
    const value = this.getAttribute("value");
    if (value || !this.multiple)
      return value ? [value] : [];
    return [...this.querySelectorAll("option")].filter((o) => o.defaultSelected).map((o) => o.value);
  }
  config() {
    return { multiple: this.multiple, required: this.required, disabled: this.disabled, customError: this.error };
  }
  push() {
    const s = this.behavior.state, config = this.config();
    const changed = Object.entries(config).some(([key, value]) => s[key] !== value);
    if (this.value !== this.behavior.state.value)
      config.value = this.value;
    else if (!same(this.values, this.behavior.state.values))
      config.values = this.values;
    else if (!changed)
      return;
    this.behavior.configure(config);
  }
  act(action) {
    this.push();
    action();
  }
  willUpdate() {
    this.push();
  }
  formState() {
    this.submit(this.multiple ? this.values : this.value);
    this.validate(this.disabled ? "" : this.texts.problem(this.behavior.problem), this.control);
  }
  updated() {
    super.updated();
    const { open, active } = this.behavior.state;
    const list = this.find("menu");
    if (this.isConnected && open !== list.matches(":popover-open"))
      list.togglePopover(open);
    if (open)
      reveal(list, this.renderRoot.querySelector(`#option-${active}`));
  }
  formResetCallback() {
    this.behavior.reset(this.defaults());
  }
  find(name) {
    return this.renderRoot.querySelector(`[part="${name}"]`);
  }
  menu(visible) {
    const { options, active } = this.behavior.state;
    return b`<div part="menu" id="menu" role="listbox" aria-labelledby=${this.label ? "label" : A} aria-multiselectable=${this.multiple ? "true" : A} popover="manual"
      @mousedown=${(e) => e.preventDefault()}>
      ${optionList({ options, visible, active, isSelected: (i) => this.behavior.isSelected(i), select: (i) => this.act(() => this.behavior.select(i)) })}
    </div>`;
  }
}
// components/shared/pickers/option-list/spec/design.compact.json
var design_compact_default = {
  sizes: { default: { radius: 8, padding: 4, maxHeight: 280, itemHeight: 28, itemPadding: 6, itemFontSize: 14, itemRadius: 4, groupSize: 12, checkGap: 8 } },
  variants: {
    list: { container: "container", outline: "outline", text: "on-surface", group: "on-surface-muted", active: "fill" }
  },
  anatomy: [
    { name: "List", part: "menu", side: "left", ring: true, at: 0.75 },
    { name: "Option", part: "option", side: "right" },
    { name: "Text of the option, shortened with … where it is too long", part: "text", side: "bottom" }
  ],
  measurements: [
    { name: "Padding, top", size: "padding", from: "menu.top", to: "group|option.top", side: "left", zone: true, across: "menu" },
    { name: "Padding, left", size: "padding", from: "menu.left", to: "option.left", side: "top", zone: true, across: "menu" },
    { name: "Option height", size: "itemHeight", from: "option.top", to: "option.bottom", side: "left" },
    { name: "Option, left padding", size: "itemPadding", from: "option.left", to: "text.left", side: "bottom", zone: true, across: "menu" },
    { name: "Option corner radius", size: "itemRadius", part: "option", style: "border-top-left-radius" },
    { name: "Option font size", size: "itemFontSize", part: "option", style: "font-size" }
  ],
  states: {
    enabled: "Default appearance. A check mark after the text shows the chosen options, the others keep its place free",
    hovered: "Option: 6 % of the text color",
    focused: "The focus stays in the field. The active option: container in fill",
    disabled: "Options that cannot be chosen at 45 % opacity"
  }
};

// components/shared/compact/option-list.ts
var d = design_compact_default.sizes.default;
var c = design_compact_default.variants.list;
var compactOptionListStyles = (fieldHeight) => [compactMenuStyles({ ...d, menuPadding: d.padding, labelSize: d.groupSize }, c), i3`
  /* The height limit leaves enough room either below or above the field. */
  [part="menu"] { min-width: anchor-size(width); max-height: min(${px(d.maxHeight)}, 50dvh - ${px(fieldHeight / 2 + 4)}); }
  /* The text takes the free room and is shortened, so that the check mark after it is never covered. */
  [part="text"] { flex: 1 1 auto; min-width: 0; overflow: hidden; text-overflow: ellipsis; }
  /* Check mark of a chosen option. The others keep its place free. */
  [part="option"]::after {
    content: ""; box-sizing: border-box; flex: none; width: 6px; height: 11px; margin: -3px 3px 0 ${px(d.checkGap)}; border: solid; border-width: 0 2px 2px 0;
    transform: rotate(45deg); visibility: hidden;
  }
  [part="option"][aria-selected="true"]::after { visibility: visible; }
  [part="option"].active { background: ${color(c.active)}; }
  @media (forced-colors: active) { [part="option"].active { outline: 2px solid Highlight; outline-offset: -2px; } }
`];

export { OptionsFieldElement, compactOptionListStyles };
