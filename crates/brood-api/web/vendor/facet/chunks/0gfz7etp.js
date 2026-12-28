import {
  i3,
  b,
  A,
  px,
  color,
  tint,
  font
} from "./jpbq8dsq.js";
import {
  ChoiceBehavior,
  ChoiceElement
} from "./7cgx8k3d.js";
// components/containers/tabs/spec/design.compact.json
var design_compact_default = {
  sizes: { default: { height: 32, padding: 10, radius: 6, fontSize: 14, lineHeight: 20, indicator: 2, divider: 1, panelPadding: 12 } },
  variants: {
    tabs: { active: "on-surface", inactive: "on-surface-muted", indicator: "accent", divider: "outline" }
  },
  minTouchTarget: 24,
  anatomy: [
    { name: "Container", part: "list", side: "left", ring: true },
    { name: "Label text", part: "label", side: "top" },
    { name: "Active indicator", part: "indicator", side: "bottom" }
  ],
  measurements: [
    { name: "Height", size: "height", from: "selected.top", to: "selected.bottom", side: "left" },
    { name: "Left padding", size: "padding", from: "selected.left", to: "selected label.left", side: "top", zone: true, across: "selected" },
    { name: "Right padding", size: "padding", from: "selected label.right", to: "selected.right", side: "top", zone: true, across: "selected" },
    { name: "Active indicator", size: "indicator", from: "indicator.top", to: "indicator.bottom", side: "right" },
    { name: "Font size", size: "fontSize", part: "tab", style: "font-size" }
  ],
  states: {
    enabled: "Default appearance",
    hovered: "6 % of the label color",
    focused: "Focus ring of 2 px in accent, for keyboard focus only",
    pressed: "12 % of the label color",
    disabled: "Every tab at 45 % opacity"
  }
};

// components/containers/tabs/behavior.ts
class TabsBehavior extends ChoiceBehavior {
  constructor(notify) {
    super({ options: [], value: "", disabled: false }, notify);
  }
  changed() {
    const { state } = this;
    if (state.options.length && this.selected < 0)
      state.value = (state.options.find((o) => !o.disabled) ?? state.options[0]).value;
  }
}

// components/containers/tabs/element.ts
class TabsElement extends ChoiceElement {
  static properties = { variant: { reflect: true } };
  behavior = new TabsBehavior((reaction) => this.react(reaction));
  source = ":scope > option";
  steps = { ArrowRight: 1, ArrowLeft: -1, Home: -Infinity, End: Infinity };
  shown = "";
  constructor() {
    super();
    this.variant = "primary";
  }
  hasPanel(value) {
    return [...this.children].some((el) => el.slot === value);
  }
  ariaTargets() {
    return [{ control: this.renderRoot.querySelector('[part="list"]'), named: !!this.label }];
  }
  render() {
    const { selected, entry, state } = this.behavior;
    return b`
      <div part="list" role="tablist" aria-label=${this.label || A}>
        ${state.options.map((option, i) => b`
          <button part=${i === selected ? "tab selected" : "tab"} id="tab-${i}" type="button" role="tab" aria-selected=${i === selected}
            aria-controls=${i === selected && this.hasPanel(option.value) ? `panel-${i}` : A}
            tabindex=${i === entry ? 0 : -1} ?disabled=${this.disabled || option.disabled}
            @click=${() => this.choose(i)} @keydown=${(e) => this.onKey(e, i)}>
            <span part="label">${option.label}</span>${i === selected ? b`<span part="indicator"></span>` : A}
          </button>`)}
      </div>
      ${state.options.map((option, i) => this.hasPanel(option.value) ? b`
        <div part="panel" id="panel-${i}" role="tabpanel" aria-labelledby="tab-${i}" tabindex="0" ?hidden=${i !== selected}>
          <slot name=${option.value}></slot></div>` : A)}`;
  }
  updated() {
    super.updated();
    if (this.shown === this.value)
      return;
    this.shown = this.value;
    const list = this.renderRoot.querySelector('[part="list"]'), tab = list.querySelector('[aria-selected="true"]');
    if (!tab)
      return;
    const box = list.getBoundingClientRect(), { left, right } = tab.getBoundingClientRect();
    if (left < box.left)
      list.scrollLeft += left - box.left;
    else if (right > box.right)
      list.scrollLeft += right - box.right;
  }
}

// components/containers/tabs/frame.ts
var tabsFrame = (d) => i3`
  :host { display: block; min-width: 0; }
  [part="list"] { display: flex; overflow-x: auto; overscroll-behavior-x: contain; scrollbar-width: none; }
  button {
    position: relative; flex: none; display: flex; align-items: center; box-sizing: border-box; height: ${px(d.height)}; margin: 0; padding: 0 ${px(d.padding)};
    border: 0; background: transparent; font: inherit; font-size: ${px(d.fontSize)}; line-height: ${px(d.lineHeight)}; font-weight: 500; white-space: nowrap; cursor: pointer;
  }
  button:disabled { cursor: default; }
  [part="indicator"] { position: absolute; bottom: 0; }
  [part="panel"] { padding: ${px(d.panelPadding)} 0; }
  [part="panel"][hidden] { display: none; }
  @media (forced-colors: active) {
    [part="list"] { border-bottom: ${px(d.divider)} solid CanvasText; }
    [part="indicator"] { background: Highlight !important; }
  }
`;

// components/containers/tabs/renderers/compact.ts
var d = design_compact_default.sizes.default;
var { tabs } = design_compact_default.variants;

class H5Tabs2 extends TabsElement {
  static styles = [tabsFrame(d), i3`
    :host { font-family: ${font}; }
    [part="list"] { box-shadow: inset 0 ${px(-d.divider)} ${color(tabs.divider)}; }
    button { border-radius: ${px(d.radius)} ${px(d.radius)} 0 0; color: ${color(tabs.inactive)}; }
    button[aria-selected="true"] { color: ${color(tabs.active)}; }
    button:hover { background: ${tint("transparent", 6)}; }
    button:active { background: ${tint("transparent", 12)}; }
    button:disabled { opacity: .45; background: none; }
    /* Inside, because the row cuts off what extends beyond it. */
    :is(button, [part="panel"]):focus-visible { outline: 2px solid ${color("accent")}; outline-offset: -2px; }
    [part="indicator"] { left: 0; right: 0; height: ${px(d.indicator)}; background: ${color(tabs.indicator)}; }
  `];
}
customElements.define("h5-tabs", H5Tabs2);
export { H5Tabs2 };
