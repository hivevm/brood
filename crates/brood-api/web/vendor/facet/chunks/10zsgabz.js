import {
  A
} from "./qe1tmd43.js";
import {
  e,
  i2,
  p
} from "./2gzwt4d7.js";

// node_modules/.bun/lit-html@3.3.3/node_modules/lit-html/directives/keyed.js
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
export { i };
