import {
  i3,
  b,
  px
} from "./jpbq8dsq.js";
import {
  c
} from "./y06eab6t.js";
import {
  icons
} from "./av7xs81f.js";
import {
  compactOptionListStyles
} from "./n7beskn8.js";
import {
  design_compact_default
} from "./qpncmx16.js";
import {
  FieldOptionBehavior,
  FieldOptionElement
} from "./hg598dwg.js";
import {
  compactFieldStyles,
  compactSideStyles
} from "./h6jsxw5k.js";
// components/values/area-chip/spec/design.compact.json
var design_compact_default2 = {
  sizes: {
    default: { height: 32, padding: 10, radius: 8, outline: 1, outlineFocus: 2, fontSize: 14, lineHeight: 20, labelSize: 12, labelLineHeight: 16, labelGap: 4, supportSize: 12, supportLineHeight: 16, supportGap: 4, icon: 20, iconGap: 8, chipGap: 4, iconTarget: 24 }
  },
  variants: {
    outlined: { container: "surface", outline: "outline-strong" }
  },
  colors: { input: "on-surface", label: "on-surface", supporting: "on-surface-muted", icon: "on-surface-muted", hover: "on-surface-muted", focus: "accent", error: "error" },
  picker: "option-list",
  anatomy: [
    { name: "Container", part: "field", side: "left", ring: true },
    { name: "Label text", part: "label", side: "top" },
    { name: "Input text", part: "input", side: "bottom", at: 0.8 },
    { name: "Supporting text", part: "support", side: "right" },
    { name: "Button that opens the list", part: "button", side: "top" },
    { name: "Chosen value: a removable chip in the field, see Chip", part: "chip", side: "bottom" }
  ],
  measurements: [
    { name: "Left padding", size: "padding", from: "field.left", to: "input.content.left", side: "top", zone: true },
    { name: "Gap to icon", size: "iconGap", from: "input.content.right", to: "button.left", side: "top", zone: true },
    { name: "Right padding", size: "padding", from: "button.right", to: "field.right", side: "top", zone: true },
    { name: "Icon", size: "icon", from: "button.left", to: "button.right", side: "top" },
    { name: "Height", size: "height", from: "field.top", to: "field.bottom", side: "left" },
    { name: "Label line height", size: "labelLineHeight", from: "label.top", to: "label.bottom", side: "left" },
    { name: "Gap to label", size: "labelGap", from: "label.bottom", to: "field.top", side: "right", zone: true },
    { name: "Supporting text line height", size: "supportLineHeight", from: "support.content.top", to: "support.content.bottom", side: "left" },
    { name: "Gap to supporting text", size: "supportGap", from: "field.bottom", to: "support.content.top", side: "right", zone: true, across: "support" },
    { name: "Corner radius", size: "radius", part: "field", style: "border-top-left-radius" },
    { name: "Input font size", size: "fontSize", part: "input", style: "font-size" },
    { name: "Label font size", size: "labelSize", part: "label", style: "font-size" },
    { name: "Supporting text font size", size: "supportSize", part: "support", style: "font-size" },
    { name: "Gap between chips, and to the input", size: "chipGap", from: "chip.right", to: "chip.left", side: "bottom", zone: true }
  ],
  states: {
    enabled: "Default appearance. The label always stands above the field. A chip for every chosen value in the field, in the order of the options, the input after them. Chips and input wrap into lines, the field grows with them; icon and buttons stay beside the first line",
    hovered: "Stronger outline",
    focused: "Outline of 2 px in accent",
    error: "Outline and message in the error color",
    disabled: "The whole component at 45 % opacity"
  }
};

// components/values/area-chip/behavior.ts
class AreaChipBehavior extends FieldOptionBehavior {
  configure(patch) {
    super.configure({ ...patch, multiple: true });
  }
}

// components/values/area-chip/element.ts
class AreaChipElement extends FieldOptionElement {
  behavior = new AreaChipBehavior((reaction) => this.react(reaction));
  follow = -1;
  constructor(variant) {
    super(variant);
    this.multiple = true;
  }
  willUpdate() {
    this.multiple = true;
    super.willUpdate();
  }
  updated() {
    super.updated();
    if (this.follow < 0)
      return;
    const chips = this.renderRoot.querySelectorAll('[part="chip"]');
    (chips[Math.min(this.follow, chips.length - 1)] ?? this.control).focus();
    this.follow = -1;
  }
  get clearable() {
    return false;
  }
  chips() {
    const { values } = this.behavior.state, { labels } = this.behavior, m = this.texts.messages;
    return b`<span part="chips" role="group" aria-label=${m.chosenValues} ?hidden=${!values.length}>${c(values, (value) => value, (value, i) => b`<h5-chip part="chip" removable ?disabled=${this.disabled} @remove=${(e) => this.onRemove(e, value)}>${labels[i]}</h5-chip>`)}</span>
      <span id="chosen" hidden>${labels.length ? m.chosen(labels.join(", ")) : ""}</span>`;
  }
  onRemove(e, value) {
    e.stopPropagation();
    this.follow = this.behavior.state.values.indexOf(value);
    this.act(() => this.behavior.remove(value));
  }
}

// components/values/area-chip/renderers/compact.ts
var d = design_compact_default2.sizes.default;
var chip = design_compact_default.sizes.default.height;
var top = (d.height - chip) / 2;
var bottom = (d.height - chip) / 2;

class H5AreaChip2 extends AreaChipElement {
  icons = { expand: icons.arrowDown, collapse: icons.arrowUp, remove: icons.close };
  clearIcon = icons.close;
  constructor() {
    super("outlined");
  }
  static styles = [compactFieldStyles(d, { ...design_compact_default2.colors, ...design_compact_default2.variants.outlined }), compactSideStyles(d, design_compact_default2.colors), i3`
    :host { width: 360px; max-width: 100%; vertical-align: top; }
    .control { text-overflow: ellipsis; }
    /* The chips and the input share the lines of the field, which grows with them. Icon and buttons stay beside the first line. */
    [part="field"] {
      anchor-name: --field; flex-wrap: wrap; align-content: flex-start; gap: ${px(d.chipGap)}; box-sizing: border-box; height: auto;
      min-height: ${px(top + chip + bottom)}; padding: ${px(top)} var(--end) ${px(bottom)} calc(${px((d.height - chip) / 2)} + var(--leading));
    }
    [part="field"].with-leading { padding-left: calc(${px(d.padding)} + var(--leading)); }
    :is([part="leading"], .trailing) { position: absolute; top: ${px(top + chip / 2)}; transform: translateY(-50%); margin: 0; }
    [part="leading"] { left: ${px(d.padding)}; }
    .trailing { right: ${px(d.padding - (d.iconTarget - d.icon) / 2)}; }
    :host [part="field"] > .control { flex: 1 1 64px; width: auto; min-width: 64px; height: ${px(chip)}; padding: 0 0 0 ${px(d.padding - (d.height - chip) / 2)}; }
    [part="chips"] { display: contents; }
    [part="chip"] { max-width: 100%; }
  `, compactOptionListStyles(d.height)];
}
customElements.define("h5-area-chip", H5AreaChip2);
export { H5AreaChip2 };
