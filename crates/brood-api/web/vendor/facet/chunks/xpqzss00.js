import {
  i3,
  px,
  dropdown,
  color,
  tint
} from "./jpbq8dsq.js";

// components/shared/compact/menu.ts
var compactMenuStyles = (d, c) => i3`
  [part~="menu"] {
    ${dropdown} padding: ${px(d.menuPadding)};
    border-radius: ${px(d.radius)}; background: ${color(c.container)}; color: ${color(c.text)};
    box-shadow: inset 0 0 0 1px ${color(c.outline)}, 0 4px 16px rgb(0 0 0 / .16); font-size: ${px(d.itemFontSize)};
  }
  [part="option"], [part="group"] { display: flex; align-items: center; height: ${px(d.itemHeight)}; padding: 0 ${px(d.itemPadding)}; white-space: nowrap; }
  [part="option"] { border-radius: ${px(d.itemRadius)}; cursor: pointer; }
  [part="group"] { font-size: ${px(d.labelSize)}; font-weight: 500; color: ${color(c.group)}; }
  [part="option"]:hover { background: ${tint("transparent", 6)}; }
  [part="option"][aria-disabled="true"] { cursor: default; opacity: .45; background: none; }
  @media (forced-colors: active) { [part~="menu"] { border: 1px solid CanvasText; } }
`;

export { compactMenuStyles };
