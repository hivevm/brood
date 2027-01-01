import {
  w,
  A
} from "./qe1tmd43.js";

// components/shared/icon.ts
var iconOr = (icon, glyph) => icon === A || icon === undefined ? w`<text x="12" y="17" text-anchor="middle" font-size="16" fill="currentColor">${glyph}</text>` : icon;

export { iconOr };
