import {
  i3,
  b,
  A,
  px,
  color,
  tint,
  font,
  focusRing
} from "./jpbq8dsq.js";
import {
  ChoiceFieldElement
} from "./cd4ewqaa.js";
import {
  tooltipLook
} from "./xv7k3pzr.js";
import {
  ChoiceBehavior
} from "./7cgx8k3d.js";
import {
  TooltipView
} from "./6gq3s85a.js";
// components/values/segmented-button/spec/design.compact.json
var design_compact_default = {
  sizes: { default: { height: 28, segment: 24, inset: 2, padding: 10, radius: 8, fontSize: 13, icon: 16, gap: 6, iconPadding: 6 } },
  variants: {
    selected: { container: "raised", label: "on-surface" },
    unselected: { label: "on-surface" }
  },
  colors: { container: "fill" },
  minTouchTarget: 24,
  anatomy: [
    { name: "Container", part: "group", side: "left", ring: true },
    { name: "Selected segment", part: "selected", side: "top", at: 0.15, ring: true },
    { name: "Label text", part: "label", side: "bottom" }
  ],
  measurements: [
    { name: "Container height", size: "height", from: "group.top", to: "group.bottom", side: "left" },
    { name: "Segment height", size: "segment", from: "selected.top", to: "selected.bottom", side: "right" },
    { name: "Inset", size: "inset", from: "group.left", to: "selected.left", side: "bottom", zone: true },
    { name: "Left padding", size: "padding", from: "selected.left", to: "selected label.left", side: "top", zone: true, across: "selected" },
    { name: "Right padding", size: "padding", from: "selected label.right", to: "selected.right", side: "top", zone: true, across: "selected" },
    { name: "Corner radius", size: "radius", part: "group", style: "border-top-left-radius" },
    { name: "Font size", size: "fontSize", part: "segment", style: "font-size" }
  ],
  states: {
    enabled: "Default appearance",
    hovered: "6 % of the label color behind an unselected segment",
    focused: "Focus ring of 2 px in accent, for keyboard focus only",
    pressed: "12 % of the label color behind an unselected segment",
    disabled: "Every segment at 45 % opacity"
  }
};

// components/values/segmented-button/behavior.ts
class SegmentedButtonBehavior extends ChoiceBehavior {
  constructor(notify) {
    super({ options: [], value: "", disabled: false }, notify);
  }
}

// components/values/segmented-button/element.ts
class SegmentedButtonElement extends ChoiceFieldElement {
  behavior = new SegmentedButtonBehavior((reaction) => this.react(reaction));
  copies = new WeakMap;
  tooltip = new TooltipView(this);
  mark() {
    return A;
  }
  ariaTargets() {
    return [{ control: this.renderRoot.querySelector('[part="group"]'), named: !!this.label }];
  }
  icon(source) {
    if (!source)
      return { nodes: [], alone: false };
    let copy = this.copies.get(source);
    if (copy?.markup !== source.innerHTML)
      this.copies.set(source, copy = { markup: source.innerHTML, nodes: [...source.children].map((c) => c.cloneNode(true)) });
    const text = [...source.childNodes].some((n) => n.nodeType === Node.TEXT_NODE && n.textContent.trim());
    return { nodes: copy.nodes, alone: copy.nodes.length > 0 && !text };
  }
  render() {
    const { selected, entry, state } = this.behavior, sources = [...this.querySelectorAll(this.source)];
    return b`<div part="group" role="radiogroup" aria-label=${this.label || A} aria-disabled=${this.disabled}>
      ${state.options.map((option, i) => {
      const { nodes, alone } = this.icon(sources[i]);
      return b`
        <button part=${i === selected ? "segment selected" : "segment"} class=${alone ? "icon-only" : ""} type="button" role="radio" aria-checked=${i === selected}
          aria-label=${alone ? option.label : A} data-tooltip=${alone ? option.label : A}
          tabindex=${i === entry ? 0 : -1} ?disabled=${this.disabled || option.disabled}
          @click=${() => this.choose(i)} @keydown=${(e) => this.onKey(e, i)}>
          ${i === selected ? this.mark() : A}
          ${nodes.length ? b`<span part="icon" aria-hidden="true">${nodes}</span>` : A}
          ${alone ? A : b`<span part="label">${option.label}</span>`}
        </button>`;
    })}
    </div>${this.tooltip.render()}`;
  }
}

// components/values/segmented-button/renderers/compact.ts
var d = design_compact_default.sizes.default;
var { selected, unselected } = design_compact_default.variants;

class H5SegmentedButton2 extends SegmentedButtonElement {
  static styles = [tooltipLook, i3`
    :host { display: inline-block; vertical-align: middle; }
    [part="group"] { display: inline-flex; box-sizing: border-box; height: ${px(d.height)}; padding: ${px(d.inset)};
      border-radius: ${px(d.radius)}; background: ${color(design_compact_default.colors.container)}; }
    button {
      display: flex; align-items: center; gap: ${px(d.gap)}; box-sizing: border-box; height: ${px(d.segment)}; margin: 0; padding: 0 ${px(d.padding)};
      border: 0; border-radius: ${px(d.radius - d.inset)}; background: transparent; color: ${color(unselected.label)};
      font-family: ${font}; font-size: ${px(d.fontSize)}; white-space: nowrap; cursor: pointer;
    }
    /* An icon alone stands in a square-ish segment. */
    button.icon-only { padding: 0 ${px(d.iconPadding)}; }
    [part="icon"] { flex: none; display: flex; width: ${px(d.icon)}; height: ${px(d.icon)}; fill: currentColor; }
    [part="icon"] > * { width: 100%; height: 100%; }
    button:hover { background: ${tint("transparent", 6)}; }
    button:active { background: ${tint("transparent", 12)}; }
    button[aria-checked="true"] { background: ${color(selected.container)}; color: ${color(selected.label)}; }
    button:focus-visible { ${focusRing} }
    button:disabled { cursor: default; opacity: .45; }
    button:disabled:not([aria-checked="true"]) { background: transparent; }
    @media (forced-colors: active) {
      [part="group"] { outline: 1px solid; outline-offset: -1px; }
      button[aria-checked="true"]:not(:focus-visible) { outline: 2px solid Highlight; outline-offset: -2px; }
    }
  `];
}
customElements.define("h5-segmented-button", H5SegmentedButton2);
export { H5SegmentedButton2 };
