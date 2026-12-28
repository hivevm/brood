import {
  i3,
  px,
  color,
  font
} from "./jpbq8dsq.js";
// components/others/tooltip/spec/design.compact.json
var design_compact_default = {
  sizes: { default: { padding: 8, paddingBlock: 4, radius: 6, maxWidth: 240, fontSize: 12, lineHeight: 16, gap: 4 } },
  variants: {
    plain: { container: "on-surface", text: "surface" }
  },
  anatomy: [
    { name: "Container", part: "tooltip", side: "left", ring: true },
    { name: "Text", part: "tooltip", side: "bottom" }
  ],
  measurements: [
    { name: "Left padding", size: "padding", from: "tooltip.left", to: "tooltip.content.left", side: "top", zone: true },
    { name: "Right padding", size: "padding", from: "tooltip.content.right", to: "tooltip.right", side: "top", zone: true },
    { name: "Top padding", size: "paddingBlock", from: "tooltip.top", to: "tooltip.content.top", side: "left", zone: true },
    { name: "Bottom padding", size: "paddingBlock", from: "tooltip.content.bottom", to: "tooltip.bottom", side: "left", zone: true },
    { name: "Corner radius", size: "radius", part: "tooltip", style: "border-top-left-radius" },
    { name: "Largest width", size: "maxWidth", part: "tooltip", style: "max-width" },
    { name: "Font size", size: "fontSize", part: "tooltip", style: "font-size" },
    { name: "Line height", size: "lineHeight", part: "tooltip", style: "line-height" }
  ],
  states: {
    enabled: "Appears above the element, below it where there is no room. Gap of 4 px"
  }
};

// components/others/tooltip/frame.ts
var tooltipBox = (d) => i3`
  [part="tooltip"] {
    position-area: block-start; position-try-fallbacks: flip-block; position-visibility: anchors-visible;
    box-sizing: border-box; inset: auto; width: max-content; max-width: ${px(d.maxWidth)}; margin: ${px(d.gap)} 8px; padding: ${px(d.paddingBlock)} ${px(d.padding)}; border: 0;
    border-radius: ${px(d.radius)}; font-size: ${px(d.fontSize)}; line-height: ${px(d.lineHeight)}; font-weight: 400; text-align: start; white-space: normal; overflow-wrap: anywhere;
    letter-spacing: normal; pointer-events: auto;
  }
  /* The part the tooltip belongs to, while it shows (view.ts). h5-tooltip anchors it to its own part. */
  [data-tooltip-anchor] { anchor-name: --tooltip; }
  [part="tooltip"] { position-anchor: --tooltip; }
  @media (prefers-reduced-motion: no-preference) {
    [part="tooltip"]:popover-open { transition: opacity .1s; }
    @starting-style { [part="tooltip"]:popover-open { opacity: 0; } }
  }
  @media (forced-colors: active) { [part="tooltip"] { border: 1px solid CanvasText; } }
`;
var tooltipFrame = i3`
  :host { display: inline-flex; vertical-align: middle; }
  [part="anchor"] { display: inline-flex; min-width: 0; anchor-name: --anchor; }
  [part="tooltip"] { position-anchor: --anchor; }
`;

// components/shared/compact/tooltip.ts
var { container, text } = design_compact_default.variants.plain;
var tooltipLook = [tooltipBox(design_compact_default.sizes.default), i3`
  [part="tooltip"] { background: ${color(container)}; color: ${color(text)}; font-family: ${font}; }
`];

export { tooltipFrame, tooltipLook };
