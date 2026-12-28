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
  TextBehavior,
  TextElement
} from "./qdbj368q.js";
import {
  compactFieldStyles,
  compactSideStyles
} from "./h6jsxw5k.js";
// components/values/field-text/spec/design.compact.json
var design_compact_default = {
  sizes: { default: { height: 32, padding: 10, radius: 8, outline: 1, outlineFocus: 2, fontSize: 14, lineHeight: 20, labelSize: 12, labelLineHeight: 16, labelGap: 4, supportSize: 12, supportLineHeight: 16, supportGap: 4, icon: 16, iconGap: 8, affixGap: 2, iconTarget: 24 } },
  variants: {
    outlined: { container: "surface", outline: "outline-strong" }
  },
  colors: { input: "on-surface", label: "on-surface", supporting: "on-surface-muted", icon: "on-surface-muted", affix: "on-surface-muted", hover: "on-surface-muted", focus: "accent", error: "error" },
  anatomy: [
    { name: "Container", part: "field", side: "left", ring: true },
    { name: "Label text", part: "label", side: "top" },
    { name: "Input text", part: "input", side: "bottom", at: 0.62 },
    { name: "Supporting text", part: "support", side: "right", variants: ["outlined", "with icons"] },
    { name: "Leading icon (optional)", part: "leading", side: "bottom" },
    { name: "Clear button, with a value and not required", part: "clear", side: "top" },
    { name: "Prefix (optional)", part: "prefix", side: "bottom" },
    { name: "Suffix (optional)", part: "suffix", side: "top" },
    { name: "Character counter (optional)", part: "counter", side: "right" }
  ],
  measurements: [
    { name: "Left padding", size: "padding", from: "field.left", to: "leading|prefix|input.content.left", side: "top", zone: true },
    { name: "Leading icon", size: "icon", from: "leading.left", to: "leading.right", side: "top" },
    { name: "Gap to leading icon", size: "iconGap", from: "leading.right", to: "prefix|input.content.left", side: "top", zone: true },
    { name: "Gap to prefix", size: "affixGap", from: "prefix.content.right", to: "input.content.left", side: "top", zone: true },
    { name: "Gap to suffix", size: "affixGap", from: "input.content.right", to: "suffix.content.left", side: "top", zone: true },
    { name: "Gap to trailing icon", size: "iconGap", from: "suffix|input.content.right", to: "trailing.left", side: "top", zone: true },
    { name: "Trailing icon", size: "icon", from: "trailing.left", to: "trailing.right", side: "top" },
    { name: "Right padding", size: "padding", from: "trailing|suffix|input.content.right", to: "field.right", side: "top", zone: true },
    { name: "Height", size: "height", from: "field.top", to: "field.bottom", side: "left" },
    { name: "Label line height", size: "labelLineHeight", from: "label.top", to: "label.bottom", side: "left" },
    { name: "Gap to label", size: "labelGap", from: "label.bottom", to: "field.top", side: "right", zone: true },
    { name: "Supporting text line height", size: "supportLineHeight", from: "support.content.top", to: "support.content.bottom", side: "left" },
    { name: "Gap to supporting text", size: "supportGap", from: "field.bottom", to: "support.content.top", side: "right", zone: true, across: "support" },
    { name: "Corner radius", size: "radius", part: "field", style: "border-top-left-radius" },
    { name: "Input font size", size: "fontSize", part: "input", style: "font-size" },
    { name: "Input line height", size: "lineHeight", part: "input", style: "line-height" },
    { name: "Label font size", size: "labelSize", part: "label", style: "font-size" },
    { name: "Prefix font size", size: "fontSize", part: "prefix", style: "font-size" },
    { name: "Suffix font size", size: "fontSize", part: "suffix", style: "font-size" },
    { name: "Supporting text font size", size: "supportSize", part: "support", style: "font-size" },
    { name: "Character counter font size", size: "supportSize", part: "counter", style: "font-size" }
  ],
  states: {
    enabled: "Default appearance. The label always stands above the field",
    hovered: "Stronger outline",
    focused: "Outline of 2 px in accent",
    error: "Outline, message and character counter in the error color",
    disabled: "The whole component at 45 % opacity"
  }
};

// components/values/field-text/behavior.ts
class FieldTextBehavior extends TextBehavior {
}

// components/values/field-text/element.ts
class FieldTextElement extends TextElement {
  static properties = {
    prefixText: { attribute: "prefix-text" },
    suffixText: { attribute: "suffix-text" },
    pattern: {}
  };
  behavior = new FieldTextBehavior((reaction) => this.react(reaction));
  constructor(variant) {
    super(variant);
    this.prefixText = "";
    this.suffixText = "";
    this.pattern = "";
  }
  config() {
    return { ...super.config(), pattern: this.pattern };
  }
  get hint() {
    return this.title;
  }
  inputAttributes() {
    return { describedby: "prefix suffix support counter" };
  }
  beforeInput() {
    return this.prefixText ? b`<span part="prefix" id="prefix" class="affix">${this.prefixText}</span>` : A;
  }
  afterInput() {
    return this.suffixText ? b`<span part="suffix" id="suffix" class="affix">${this.suffixText}</span>` : A;
  }
}

// components/values/field-text/renderers/compact.ts
var d = design_compact_default.sizes.default;

class H5FieldText2 extends FieldTextElement {
  clearIcon = icons.close;
  constructor() {
    super("outlined");
  }
  static styles = [compactFieldStyles(d, { ...design_compact_default.colors, ...design_compact_default.variants.outlined }), compactSideStyles(d, design_compact_default.colors), i3`

    .affix { flex: none; white-space: pre; cursor: text; font-size: ${px(d.fontSize)}; line-height: ${px(d.lineHeight)}; color: ${color(design_compact_default.colors.affix)}; }
    [part="prefix"] { padding-left: ${px(d.padding)}; }
    .with-leading > [part="prefix"] { padding-left: ${px(d.iconGap)}; }
    [part="prefix"] ~ .control { padding-left: ${px(d.affixGap)}; }
    [part="suffix"] { padding-right: ${px(d.padding)}; }
    .with-trailing > [part="suffix"] { padding-right: ${px(d.iconGap - (d.iconTarget - d.icon) / 2)}; }
    .control:has(~ [part="suffix"]) { padding-right: ${px(d.affixGap)}; }

    .below { display: flex; gap: ${px(d.iconGap)}; }
    [part="support"] { flex: 1; min-width: 0; }
    [part="counter"] { flex: none; }
  `];
}
customElements.define("h5-field-text", H5FieldText2);
export { H5FieldText2 };
