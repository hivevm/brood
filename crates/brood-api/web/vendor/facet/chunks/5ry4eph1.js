import {
  i3,
  A,
  color
} from "./jpbq8dsq.js";
import {
  e,
  i2,
  p
} from "./0k6mn498.js";

// node_modules/lit-html/directives/keyed.js
var i = e(class extends i2 {
  constructor() {
    super(...arguments), this.key = A;
  }
  render(r, t) {
    return this.key = r, t;
  }
  update(r, [t, e]) {
    return t !== this.key && (p(r), this.key = t), e;
  }
});
// components/shared/compact/picker-field.ts
var compactPickerFieldStyles = (c) => i3`
  [part="field"] { anchor-name: --field; }
  [part="input"]::placeholder { color: ${color(c.supporting)}; opacity: 1; }
`;

export { i, compactPickerFieldStyles };
