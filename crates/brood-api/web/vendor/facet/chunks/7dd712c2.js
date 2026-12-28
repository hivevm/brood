import {
  i3,
  b,
  A,
  px
} from "./jpbq8dsq.js";
import {
  icons
} from "./av7xs81f.js";
import {
  TextBehavior,
  TextElement
} from "./a81h6m6p.js";
import {
  trailing
} from "./05m0z5mv.js";
import {
  compactFieldStyles,
  compactSideStyles
} from "./h6jsxw5k.js";
// components/values/area-text/spec/design.compact.json
var design_compact_default = {
  sizes: {
    default: { height: 32, padding: 10, radius: 8, outline: 1, outlineFocus: 2, fontSize: 14, lineHeight: 20, labelSize: 12, labelLineHeight: 16, labelGap: 4, supportSize: 12, supportLineHeight: 16, supportGap: 4, paddingBlock: 6, counterGap: 8, icon: 16, iconTarget: 24, iconGap: 8 }
  },
  variants: {
    outlined: { container: "surface", outline: "outline-strong" }
  },
  colors: { input: "on-surface", label: "on-surface", supporting: "on-surface-muted", hover: "on-surface-muted", focus: "accent", error: "error", icon: "on-surface-muted" },
  anatomy: [
    { name: "Container", part: "field", side: "left", ring: true },
    { name: "Label text", part: "label", side: "top" },
    { name: "Input text", part: "input", side: "bottom", at: 0.62 },
    { name: "Clear button, with a text and not required", part: "clear", side: "right" },
    { name: "Supporting text", part: "support", side: "right" },
    { name: "Character counter (optional)", part: "counter", side: "right" }
  ],
  measurements: [
    { name: "Left padding", size: "padding", from: "field.left", to: "input.content.left", side: "top", zone: true },
    { name: "Right padding", size: "padding", from: "input.content.right", to: "field.right", side: "top", zone: true },
    { name: "Label line height", size: "labelLineHeight", from: "label.top", to: "label.bottom", side: "left" },
    { name: "Gap to label", size: "labelGap", from: "label.bottom", to: "field.top", side: "right", zone: true },
    { name: "Supporting text line height", size: "supportLineHeight", from: "support.content.top", to: "support.content.bottom", side: "left" },
    { name: "Gap to supporting text", size: "supportGap", from: "field.bottom", to: "support.content.top", side: "right", zone: true, across: "support" },
    { name: "Corner radius", size: "radius", part: "field", style: "border-top-left-radius" },
    { name: "Input font size", size: "fontSize", part: "input", style: "font-size" },
    { name: "Label font size", size: "labelSize", part: "label", style: "font-size" },
    { name: "Supporting text font size", size: "supportSize", part: "support", style: "font-size" },
    { name: "Character counter font size", size: "supportSize", part: "counter", style: "font-size" },
    { name: "Top padding", size: "paddingBlock", from: "field.top", to: "input.top", side: "left", zone: true },
    { name: "Bottom padding", size: "paddingBlock", from: "input.bottom", to: "field.bottom", side: "left", zone: true },
    { name: "Input line height", size: "lineHeight", part: "input", style: "line-height" }
  ],
  states: {
    enabled: "Default appearance. The label always stands above the field",
    hovered: "Stronger outline",
    focused: "Outline of 2 px in accent",
    error: "Outline, message and character counter in the error color",
    disabled: "The whole component at 45 % opacity"
  }
};

// components/values/area-text/behavior.ts
class AreaTextBehavior extends TextBehavior {
}

// components/values/area-text/element.ts
class AreaTextElement extends TextElement {
  static properties = {
    rows: { type: Number },
    maxRows: { type: Number, attribute: "max-rows" }
  };
  behavior = new AreaTextBehavior((reaction) => this.react(reaction));
  constructor(variant) {
    super(variant);
    this.rows = 3;
    this.maxRows = 10;
  }
  ariaTargets() {
    return [{ control: this.renderRoot.querySelector(".control"), named: !!this.label }];
  }
  render() {
    const { error } = this.behavior.state, buttons = this.buttons(), h = this.hints();
    return b`
      <div part="field" class="${error ? "error" : ""} ${this.value ? "populated" : ""} ${buttons.length ? "with-trailing" : ""}"
        style="--rows: ${this.rows}; --max-rows: ${this.maxRows}; --buttons: ${buttons.length}">
        <textarea part="input" id="input" class="control" rows=${this.rows} .value=${this.value} ?disabled=${this.disabled} ?readonly=${this.readOnly}
          spellcheck=${h.spellcheck ?? A} autocapitalize=${h.autocapitalize ?? A} autocomplete=${h.autocomplete ?? A} inputmode=${h.inputmode ?? A}
          ?required=${this.required} aria-invalid=${error ? "true" : "false"} aria-describedby="support counter"
          @input=${this.onInput} @change=${(e) => e.stopPropagation()} @blur=${() => this.behavior.commit()}></textarea>
        ${trailing(buttons, this.tooltip)}
        ${this.labelText()}
      </div>
      ${this.below()}`;
  }
}

// components/values/area-text/frame.ts
var areaTextFrame = (d) => i3`
  [part="field"] { height: auto; cursor: text; }
  .control {
    display: block; height: auto; margin: 0; padding: 0 ${px(d.padding)}; border-radius: 0; resize: none; overflow-y: auto;
    /* Where it is not supported, the attribute rows decides. */
    field-sizing: content; min-height: calc(var(--rows) * ${px(d.lineHeight)}); max-height: calc(max(var(--rows), var(--max-rows)) * ${px(d.lineHeight)});
  }
  .below { display: flex; }
  [part="support"] { flex: 1; min-width: 0; }
`;

// components/values/area-text/renderers/compact.ts
var d = design_compact_default.sizes.default;

class H5AreaText2 extends AreaTextElement {
  clearIcon = icons.close;
  constructor() {
    super("outlined");
  }
  static styles = [compactFieldStyles(d, { ...design_compact_default.colors, ...design_compact_default.variants.outlined }), areaTextFrame(d), compactSideStyles(d, design_compact_default.colors), i3`
    /* The clear button stands beside the first line. */
    [part="field"] { align-items: flex-start; }
    .trailing { margin-top: ${px((d.lineHeight - d.iconTarget) / 2)}; }
    [part="field"] { padding: ${px(d.paddingBlock)} 0; }
    .below { gap: ${px(d.counterGap)}; }
    [part="counter"] { flex: none; }
  `];
}
customElements.define("h5-area-text", H5AreaText2);
export { H5AreaText2 };
