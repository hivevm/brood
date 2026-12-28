import {
  i3,
  b,
  px,
  color,
  focusRing
} from "./jpbq8dsq.js";
import {
  ToggleElement
} from "./cceg4x1b.js";
import {
  ToggleBehavior
} from "./ytv8s83n.js";
// components/values/switch/spec/design.compact.json
var design_compact_default = {
  sizes: { default: { width: 32, height: 18, padding: 2, handle: 14 } },
  variants: {
    off: { track: "track", handle: "on-accent" },
    on: { track: "accent", handle: "on-accent" }
  },
  minTouchTarget: 24,
  anatomy: [
    { name: "Track", part: "track", side: "left", ring: true },
    { name: "Handle", part: "handle", side: "top" }
  ],
  measurements: [
    { name: "Track width", size: "width", from: "track.left", to: "track.right", side: "top" },
    { name: "Track height", size: "height", from: "track.top", to: "track.bottom", side: "left" },
    { name: "Handle", size: "handle", from: "handle.left", to: "handle.right", side: "bottom" },
    { name: "Padding", size: "padding", from: "track.left", to: "handle.left", side: "bottom", variants: ["off"] },
    { name: "Padding", size: "padding", from: "handle.right", to: "track.right", side: "bottom", variants: ["on"] },
    { name: "Touch target", size: "minTouchTarget", from: "target.top", to: "target.bottom", side: "right" }
  ],
  states: {
    enabled: "Default appearance",
    hovered: "Track 6 % darker",
    focused: "Focus ring of 2 px in accent, for keyboard focus only",
    pressed: "Track 12 % darker",
    disabled: "The whole component at 45 % opacity"
  }
};

// components/values/switch/behavior.ts
class SwitchBehavior extends ToggleBehavior {
  constructor(react) {
    super({ checked: false, disabled: false }, react);
  }
}

// components/values/switch/element.ts
class SwitchElement extends ToggleElement {
  behavior = new SwitchBehavior((reaction) => this.react(reaction));
  constructor() {
    super("switch");
  }
}

// components/values/switch/renderers/compact.ts
var d = design_compact_default.sizes.default;
var { off, on } = design_compact_default.variants;

class H5Switch2 extends SwitchElement {
  render() {
    return b`<div part="track" class=${this.checked ? "on" : ""}><span part="target"></span><span part="handle"></span></div>`;
  }
  static styles = [i3`
    :host { display: inline-flex; flex: none; vertical-align: middle; cursor: pointer; outline: none; -webkit-tap-highlight-color: transparent; }
    [part="track"] { position: relative; box-sizing: border-box; width: ${px(d.width)}; height: ${px(d.height)};
      border-radius: ${px(d.height / 2)}; background: ${color(off.track)}; transition: background .15s; }
    [part="target"] { position: absolute; inset: 50% 0 auto; height: ${px(design_compact_default.minTouchTarget)}; transform: translateY(-50%); }
    [part="handle"] { position: absolute; top: ${px(d.padding)}; left: ${px(d.padding)}; width: ${px(d.handle)}; height: ${px(d.handle)};
      border-radius: 50%; background: ${color(off.handle)}; transition: left .15s; }
    .on[part="track"] { background: ${color(on.track)}; }
    .on [part="handle"] { left: ${px(d.width - d.padding - d.handle)}; background: ${color(on.handle)}; }
    :host(:hover) [part="track"] { filter: brightness(.94); }
    :host(:active) [part="track"] { filter: brightness(.88); }
    :host(:focus-visible) [part="track"] { ${focusRing} }
    :host([disabled]) { cursor: default; opacity: .45; }
    :host([disabled]) [part="track"] { filter: none; }
    @media (forced-colors: active) {
      [part="track"] { outline: 1px solid; }
      [part="handle"] { forced-color-adjust: none; background: ButtonText; }
      .on [part="handle"] { background: Highlight; }
    }
    @media (prefers-reduced-motion: reduce) { [part="track"], [part="handle"] { transition: none; } }
  `];
}
customElements.define("h5-switch", H5Switch2);
export { H5Switch2 };
