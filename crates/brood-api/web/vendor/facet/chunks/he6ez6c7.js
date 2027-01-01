import {
  E
} from "./qe1tmd43.js";
import {
  t,
  e,
  i2,
  v,
  u,
  p,
  M,
  h
} from "./2gzwt4d7.js";

// node_modules/.bun/lit-html@3.3.3/node_modules/lit-html/directives/repeat.js
var u2 = (e, s, t2) => {
  const r = new Map;
  for (let l = s;l <= t2; l++)
    r.set(e[l], l);
  return r;
};
var c = e(class extends i2 {
  constructor(e) {
    if (super(e), e.type !== t.CHILD)
      throw Error("repeat() can only be used in text expressions");
  }
  dt(e, s, t2) {
    let r;
    t2 === undefined ? t2 = s : s !== undefined && (r = s);
    const l = [], o = [];
    let i = 0;
    for (const s of e)
      l[i] = r ? r(s, i) : i, o[i] = t2(s, i), i++;
    return { values: o, keys: l };
  }
  render(e, s, t2) {
    return this.dt(e, s, t2).values;
  }
  update(s, [t2, r, c]) {
    const d = M(s), { values: p2, keys: a } = this.dt(t2, r, c);
    if (!Array.isArray(d))
      return this.ut = a, p2;
    const h2 = this.ut ??= [], v2 = [];
    let m, y, x = 0, j = d.length - 1, k = 0, w = p2.length - 1;
    for (;x <= j && k <= w; )
      if (d[x] === null)
        x++;
      else if (d[j] === null)
        j--;
      else if (h2[x] === a[k])
        v2[k] = u(d[x], p2[k]), x++, k++;
      else if (h2[j] === a[w])
        v2[w] = u(d[j], p2[w]), j--, w--;
      else if (h2[x] === a[w])
        v2[w] = u(d[x], p2[w]), v(s, v2[w + 1], d[x]), x++, w--;
      else if (h2[j] === a[k])
        v2[k] = u(d[j], p2[k]), v(s, d[x], d[j]), j--, k++;
      else if (m === undefined && (m = u2(a, k, w), y = u2(h2, x, j)), m.has(h2[x]))
        if (m.has(h2[j])) {
          const e = y.get(a[k]), t2 = e !== undefined ? d[e] : null;
          if (t2 === null) {
            const e = v(s, d[x]);
            u(e, p2[k]), v2[k] = e;
          } else
            v2[k] = u(t2, p2[k]), v(s, d[x], t2), d[e] = null;
          k++;
        } else
          h(d[j]), j--;
      else
        h(d[x]), x++;
    for (;k <= w; ) {
      const e = v(s, v2[w + 1]);
      u(e, p2[k]), v2[k++] = e;
    }
    for (;x <= j; ) {
      const e = d[x++];
      e !== null && h(e);
    }
    return this.ut = a, p(s, v2), E;
  }
});
export { c };
