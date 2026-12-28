import {
  i3,
  px,
  color
} from "./jpbq8dsq.js";
import {
  icons
} from "./pxrb93fj.js";
import {
  compactOptionListStyles
} from "./33zfg2qm.js";
import {
  FieldOptionElement
} from "./kxpatdhn.js";
import {
  compactFieldStyles,
  compactSideStyles
} from "./h6jsxw5k.js";
// components/values/field-option/spec/design.compact.json
var design_compact_default = {
  sizes: { default: { height: 32, padding: 10, radius: 8, outline: 1, outlineFocus: 2, fontSize: 14, lineHeight: 20, labelSize: 12, labelLineHeight: 16, labelGap: 4, supportSize: 12, supportLineHeight: 16, supportGap: 4, icon: 20, iconGap: 8, chipHeight: 20, chipRadius: 4, chipGap: 4, chipIcon: 16, iconTarget: 24 } },
  variants: {
    outlined: { container: "surface", outline: "outline-strong" }
  },
  colors: { input: "on-surface", label: "on-surface", supporting: "on-surface-muted", icon: "on-surface-muted", hover: "on-surface-muted", focus: "accent", error: "error", chip: "fill", chipText: "on-surface" },
  picker: "option-list",
  anatomy: [
    { name: "Container", part: "field", side: "left", ring: true, variants: ["outlined"] },
    { name: "Label text", part: "label", side: "top", variants: ["outlined"] },
    { name: "Input text", part: "input", side: "bottom", at: 0.8, variants: ["outlined"] },
    { name: "Supporting text", part: "support", side: "right", variants: ["outlined"] },
    { name: "Trailing icon", part: "button", side: "top", variants: ["outlined"] },
    { name: "Chosen value", part: "chip", side: "top", variants: ["multiple"] }
  ],
  measurements: [
    { name: "Left padding", size: "padding", from: "field.left", to: "input.content.left", side: "top", zone: true, variants: ["outlined"] },
    { name: "Gap to icon", size: "iconGap", from: "input.content.right", to: "button.left", side: "top", zone: true, variants: ["outlined"] },
    { name: "Right padding", size: "padding", from: "button.right", to: "field.right", side: "top", zone: true, variants: ["outlined"] },
    { name: "Icon", size: "icon", from: "button.left", to: "button.right", side: "top", variants: ["outlined"] },
    { name: "Height", size: "height", from: "field.top", to: "field.bottom", side: "left", variants: ["outlined"] },
    { name: "Label line height", size: "labelLineHeight", from: "label.top", to: "label.bottom", side: "left", variants: ["outlined"] },
    { name: "Gap to label", size: "labelGap", from: "label.bottom", to: "field.top", side: "right", zone: true, variants: ["outlined"] },
    { name: "Supporting text line height", size: "supportLineHeight", from: "support.content.top", to: "support.content.bottom", side: "left", variants: ["outlined"] },
    { name: "Gap to supporting text", size: "supportGap", from: "field.bottom", to: "support.content.top", side: "right", zone: true, across: "support", variants: ["outlined"] },
    { name: "Corner radius", size: "radius", part: "field", style: "border-top-left-radius", variants: ["outlined"] },
    { name: "Input font size", size: "fontSize", part: "input", style: "font-size", variants: ["outlined"] },
    { name: "Input line height", size: "lineHeight", part: "input", style: "line-height", variants: ["outlined"] },
    { name: "Label font size", size: "labelSize", part: "label", style: "font-size", variants: ["outlined"] },
    { name: "Supporting text font size", size: "supportSize", part: "support", style: "font-size", variants: ["outlined"] },
    { name: "Chosen value, height", size: "chipHeight", from: "chip.top", to: "chip.bottom", side: "left", variants: ["multiple"] },
    { name: "Chosen value, corner radius", size: "chipRadius", part: "chip", style: "border-top-left-radius", variants: ["multiple"] }
  ],
  states: {
    enabled: "Default appearance. The label always stands above the field",
    hovered: "Stronger outline",
    focused: "Outline of 2 px in accent",
    error: "Outline and message in the error color",
    disabled: "The whole component at 45 % opacity"
  }
};

// components/values/field-option/renderers/compact.ts
var d = design_compact_default.sizes.default;

class H5FieldOption2 extends FieldOptionElement {
  icons = { expand: icons.arrowDown, collapse: icons.arrowUp, remove: icons.close };
  clearIcon = icons.close;
  constructor() {
    super("outlined");
  }
  static styles = [compactFieldStyles(d, { ...design_compact_default.colors, ...design_compact_default.variants.outlined }), compactSideStyles(d, design_compact_default.colors), i3`
    [part="field"] { anchor-name: --field; }
    .control { text-overflow: ellipsis; }

    /* With multiple, the chosen values and the input share the lines of the field, which grows with them. Icon and buttons stay in the middle. */
    :host([multiple]) [part="field"] {
      flex-wrap: wrap; gap: ${px(d.chipGap)}; box-sizing: border-box; height: auto; min-height: ${px(d.height)};
      padding: ${px((d.height - d.chipHeight) / 2)} var(--end) ${px((d.height - d.chipHeight) / 2)} calc(${px((d.height - d.chipHeight) / 2)} + var(--leading));
    }
    :host([multiple]) :is([part="leading"], .trailing) { position: absolute; top: 50%; transform: translateY(-50%); margin: 0; }
    :host([multiple]) [part="leading"] { left: ${px(d.padding)}; }
    :host([multiple]) .trailing { right: ${px(d.padding - (d.iconTarget - d.icon) / 2)}; }
    :host([multiple]) .control { flex: 1 1 64px; width: auto; min-width: 64px; height: ${px(d.chipHeight)}; padding: 0 0 0 ${px(d.padding - (d.height - d.chipHeight) / 2)}; }
    [part="chips"] { display: contents; }
    [part="chip"] {
      display: inline-flex; align-items: center; gap: 2px; box-sizing: border-box; max-width: 100%; height: ${px(d.chipHeight)}; padding: 0 2px 0 6px;
      border-radius: ${px(d.chipRadius)}; background: ${color(design_compact_default.colors.chip)}; color: ${color(design_compact_default.colors.chipText)};
      font-size: 12px; line-height: 16px; cursor: pointer;
    }
    [part="chip"]:hover { background: color-mix(in srgb, ${color(design_compact_default.colors.chipText)} 10%, ${color(design_compact_default.colors.chip)}); }
    [part="chip-label"] { overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
    [part="remove"] { flex: none; width: ${px(d.chipIcon)}; height: ${px(d.chipIcon)}; fill: currentColor; }
    @media (forced-colors: active) { [part="chip"] { outline: 1px solid CanvasText; } }
  `, compactOptionListStyles(d.height)];
}
customElements.define("h5-field-option", H5FieldOption2);
export { H5FieldOption2 };
