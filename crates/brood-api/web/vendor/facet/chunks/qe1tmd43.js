// components/shared/design.ts
class DesignRegistry {
  installed;
  listeners = new Set;
  install(design) {
    if (this.installed === design)
      return;
    if (this.installed)
      throw new Error("facet: another design is installed; an application installs one design once");
    this.installed = design;
    for (const listener of [...this.listeners])
      listener();
  }
  entry(component) {
    return this.installed?.[component];
  }
  onInstall(listener) {
    this.listeners.add(listener);
    return () => {
      this.listeners.delete(listener);
    };
  }
}
var designs = new DesignRegistry;
var install = (design) => designs.install(design);

// node_modules/.bun/@lit+reactive-element@2.1.2/node_modules/@lit/reactive-element/css-tag.js
var t = globalThis;
var e = t.ShadowRoot && (t.ShadyCSS === undefined || t.ShadyCSS.nativeShadow) && "adoptedStyleSheets" in Document.prototype && "replace" in CSSStyleSheet.prototype;
var s = Symbol();
var o = new WeakMap;

class n {
  constructor(t, e, o) {
    if (this._$cssResult$ = true, o !== s)
      throw Error("CSSResult is not constructable. Use `unsafeCSS` or `css` instead.");
    this.cssText = t, this.t = e;
  }
  get styleSheet() {
    let t = this.o;
    const s = this.t;
    if (e && t === undefined) {
      const e = s !== undefined && s.length === 1;
      e && (t = o.get(s)), t === undefined && ((this.o = t = new CSSStyleSheet).replaceSync(this.cssText), e && o.set(s, t));
    }
    return t;
  }
  toString() {
    return this.cssText;
  }
}
var r = (t) => new n(typeof t == "string" ? t : t + "", undefined, s);
var i = (t, ...e) => {
  const o = t.length === 1 ? t[0] : e.reduce((e, s, o) => e + ((t) => {
    if (t._$cssResult$ === true)
      return t.cssText;
    if (typeof t == "number")
      return t;
    throw Error("Value passed to 'css' function must be a 'css' function result: " + t + ". Use 'unsafeCSS' to pass non-literal values, but take care to ensure page security.");
  })(s) + t[o + 1], t[0]);
  return new n(o, t, s);
};
var S = (s, o) => {
  if (e)
    s.adoptedStyleSheets = o.map((t) => t instanceof CSSStyleSheet ? t : t.styleSheet);
  else
    for (const e of o) {
      const o = document.createElement("style"), n = t.litNonce;
      n !== undefined && o.setAttribute("nonce", n), o.textContent = e.cssText, s.appendChild(o);
    }
};
var c = e ? (t) => t : (t) => t instanceof CSSStyleSheet ? ((t) => {
  let e = "";
  for (const s of t.cssRules)
    e += s.cssText;
  return r(e);
})(t) : t;

// node_modules/.bun/@lit+reactive-element@2.1.2/node_modules/@lit/reactive-element/reactive-element.js
var { is: i2, defineProperty: e2, getOwnPropertyDescriptor: h, getOwnPropertyNames: r2, getOwnPropertySymbols: o2, getPrototypeOf: n2 } = Object;
var a = globalThis;
var c2 = a.trustedTypes;
var l = c2 ? c2.emptyScript : "";
var p = a.reactiveElementPolyfillSupport;
var d = (t, s) => t;
var u = { toAttribute(t, s) {
  switch (s) {
    case Boolean:
      t = t ? l : null;
      break;
    case Object:
    case Array:
      t = t == null ? t : JSON.stringify(t);
  }
  return t;
}, fromAttribute(t, s) {
  let i = t;
  switch (s) {
    case Boolean:
      i = t !== null;
      break;
    case Number:
      i = t === null ? null : Number(t);
      break;
    case Object:
    case Array:
      try {
        i = JSON.parse(t);
      } catch (t) {
        i = null;
      }
  }
  return i;
} };
var f = (t, s) => !i2(t, s);
var b2 = { attribute: true, type: String, converter: u, reflect: false, useDefault: false, hasChanged: f };
Symbol.metadata ??= Symbol("metadata"), a.litPropertyMetadata ??= new WeakMap;

class y extends HTMLElement {
  static addInitializer(t) {
    this._$Ei(), (this.l ??= []).push(t);
  }
  static get observedAttributes() {
    return this.finalize(), this._$Eh && [...this._$Eh.keys()];
  }
  static createProperty(t, s = b2) {
    if (s.state && (s.attribute = false), this._$Ei(), this.prototype.hasOwnProperty(t) && ((s = Object.create(s)).wrapped = true), this.elementProperties.set(t, s), !s.noAccessor) {
      const i = Symbol(), h = this.getPropertyDescriptor(t, i, s);
      h !== undefined && e2(this.prototype, t, h);
    }
  }
  static getPropertyDescriptor(t, s, i) {
    const { get: e, set: r } = h(this.prototype, t) ?? { get() {
      return this[s];
    }, set(t) {
      this[s] = t;
    } };
    return { get: e, set(s) {
      const h = e?.call(this);
      r?.call(this, s), this.requestUpdate(t, h, i);
    }, configurable: true, enumerable: true };
  }
  static getPropertyOptions(t) {
    return this.elementProperties.get(t) ?? b2;
  }
  static _$Ei() {
    if (this.hasOwnProperty(d("elementProperties")))
      return;
    const t = n2(this);
    t.finalize(), t.l !== undefined && (this.l = [...t.l]), this.elementProperties = new Map(t.elementProperties);
  }
  static finalize() {
    if (this.hasOwnProperty(d("finalized")))
      return;
    if (this.finalized = true, this._$Ei(), this.hasOwnProperty(d("properties"))) {
      const t = this.properties, s = [...r2(t), ...o2(t)];
      for (const i of s)
        this.createProperty(i, t[i]);
    }
    const t = this[Symbol.metadata];
    if (t !== null) {
      const s = litPropertyMetadata.get(t);
      if (s !== undefined)
        for (const [t, i] of s)
          this.elementProperties.set(t, i);
    }
    this._$Eh = new Map;
    for (const [t, s] of this.elementProperties) {
      const i = this._$Eu(t, s);
      i !== undefined && this._$Eh.set(i, t);
    }
    this.elementStyles = this.finalizeStyles(this.styles);
  }
  static finalizeStyles(s) {
    const i = [];
    if (Array.isArray(s)) {
      const e = new Set(s.flat(1 / 0).reverse());
      for (const s of e)
        i.unshift(c(s));
    } else
      s !== undefined && i.push(c(s));
    return i;
  }
  static _$Eu(t, s) {
    const i = s.attribute;
    return i === false ? undefined : typeof i == "string" ? i : typeof t == "string" ? t.toLowerCase() : undefined;
  }
  constructor() {
    super(), this._$Ep = undefined, this.isUpdatePending = false, this.hasUpdated = false, this._$Em = null, this._$Ev();
  }
  _$Ev() {
    this._$ES = new Promise((t) => this.enableUpdating = t), this._$AL = new Map, this._$E_(), this.requestUpdate(), this.constructor.l?.forEach((t) => t(this));
  }
  addController(t) {
    (this._$EO ??= new Set).add(t), this.renderRoot !== undefined && this.isConnected && t.hostConnected?.();
  }
  removeController(t) {
    this._$EO?.delete(t);
  }
  _$E_() {
    const t = new Map, s = this.constructor.elementProperties;
    for (const i of s.keys())
      this.hasOwnProperty(i) && (t.set(i, this[i]), delete this[i]);
    t.size > 0 && (this._$Ep = t);
  }
  createRenderRoot() {
    const t = this.shadowRoot ?? this.attachShadow(this.constructor.shadowRootOptions);
    return S(t, this.constructor.elementStyles), t;
  }
  connectedCallback() {
    this.renderRoot ??= this.createRenderRoot(), this.enableUpdating(true), this._$EO?.forEach((t) => t.hostConnected?.());
  }
  enableUpdating(t) {}
  disconnectedCallback() {
    this._$EO?.forEach((t) => t.hostDisconnected?.());
  }
  attributeChangedCallback(t, s, i) {
    this._$AK(t, i);
  }
  _$ET(t, s) {
    const i = this.constructor.elementProperties.get(t), e = this.constructor._$Eu(t, i);
    if (e !== undefined && i.reflect === true) {
      const h = (i.converter?.toAttribute !== undefined ? i.converter : u).toAttribute(s, i.type);
      this._$Em = t, h == null ? this.removeAttribute(e) : this.setAttribute(e, h), this._$Em = null;
    }
  }
  _$AK(t, s) {
    const i = this.constructor, e = i._$Eh.get(t);
    if (e !== undefined && this._$Em !== e) {
      const t = i.getPropertyOptions(e), h = typeof t.converter == "function" ? { fromAttribute: t.converter } : t.converter?.fromAttribute !== undefined ? t.converter : u;
      this._$Em = e;
      const r = h.fromAttribute(s, t.type);
      this[e] = r ?? this._$Ej?.get(e) ?? r, this._$Em = null;
    }
  }
  requestUpdate(t, s, i, e = false, h) {
    if (t !== undefined) {
      const r = this.constructor;
      if (e === false && (h = this[t]), i ??= r.getPropertyOptions(t), !((i.hasChanged ?? f)(h, s) || i.useDefault && i.reflect && h === this._$Ej?.get(t) && !this.hasAttribute(r._$Eu(t, i))))
        return;
      this.C(t, s, i);
    }
    this.isUpdatePending === false && (this._$ES = this._$EP());
  }
  C(t, s, { useDefault: i, reflect: e, wrapped: h }, r) {
    i && !(this._$Ej ??= new Map).has(t) && (this._$Ej.set(t, r ?? s ?? this[t]), h !== true || r !== undefined) || (this._$AL.has(t) || (this.hasUpdated || i || (s = undefined), this._$AL.set(t, s)), e === true && this._$Em !== t && (this._$Eq ??= new Set).add(t));
  }
  async _$EP() {
    this.isUpdatePending = true;
    try {
      await this._$ES;
    } catch (t) {
      Promise.reject(t);
    }
    const t = this.scheduleUpdate();
    return t != null && await t, !this.isUpdatePending;
  }
  scheduleUpdate() {
    return this.performUpdate();
  }
  performUpdate() {
    if (!this.isUpdatePending)
      return;
    if (!this.hasUpdated) {
      if (this.renderRoot ??= this.createRenderRoot(), this._$Ep) {
        for (const [t, s] of this._$Ep)
          this[t] = s;
        this._$Ep = undefined;
      }
      const t = this.constructor.elementProperties;
      if (t.size > 0)
        for (const [s, i] of t) {
          const { wrapped: t } = i, e = this[s];
          t !== true || this._$AL.has(s) || e === undefined || this.C(s, undefined, i, e);
        }
    }
    let t = false;
    const s = this._$AL;
    try {
      t = this.shouldUpdate(s), t ? (this.willUpdate(s), this._$EO?.forEach((t) => t.hostUpdate?.()), this.update(s)) : this._$EM();
    } catch (s) {
      throw t = false, this._$EM(), s;
    }
    t && this._$AE(s);
  }
  willUpdate(t) {}
  _$AE(t) {
    this._$EO?.forEach((t) => t.hostUpdated?.()), this.hasUpdated || (this.hasUpdated = true, this.firstUpdated(t)), this.updated(t);
  }
  _$EM() {
    this._$AL = new Map, this.isUpdatePending = false;
  }
  get updateComplete() {
    return this.getUpdateComplete();
  }
  getUpdateComplete() {
    return this._$ES;
  }
  shouldUpdate(t) {
    return true;
  }
  update(t) {
    this._$Eq &&= this._$Eq.forEach((t) => this._$ET(t, this[t])), this._$EM();
  }
  updated(t) {}
  firstUpdated(t) {}
}
y.elementStyles = [], y.shadowRootOptions = { mode: "open" }, y[d("elementProperties")] = new Map, y[d("finalized")] = new Map, p?.({ ReactiveElement: y }), (a.reactiveElementVersions ??= []).push("2.1.2");

// node_modules/.bun/lit-html@3.3.3/node_modules/lit-html/lit-html.js
var t2 = globalThis;
var i4 = (t) => t;
var s2 = t2.trustedTypes;
var e3 = s2 ? s2.createPolicy("lit-html", { createHTML: (t) => t }) : undefined;
var h2 = "$lit$";
var o3 = `lit$${Math.random().toFixed(9).slice(2)}$`;
var n3 = "?" + o3;
var r3 = `<${n3}>`;
var l2 = document;
var c3 = () => l2.createComment("");
var a2 = (t) => t === null || typeof t != "object" && typeof t != "function";
var u2 = Array.isArray;
var d2 = (t) => u2(t) || typeof t?.[Symbol.iterator] == "function";
var f2 = `[ 	
\f\r]`;
var v = /<(?:(!--|\/[^a-zA-Z])|(\/?[a-zA-Z][^>\s]*)|(\/?$))/g;
var _ = /-->/g;
var m = />/g;
var p2 = RegExp(`>|${f2}(?:([^\\s"'>=/]+)(${f2}*=${f2}*(?:[^ 	
\f\r"'\`<>=]|("|')|))|$)`, "g");
var g = /'/g;
var $ = /"/g;
var y2 = /^(?:script|style|textarea|title)$/i;
var x = (t) => (i, ...s) => ({ _$litType$: t, strings: i, values: s });
var b = x(1);
var w = x(2);
var T = x(3);
var E = Symbol.for("lit-noChange");
var A = Symbol.for("lit-nothing");
var C = new WeakMap;
var P = l2.createTreeWalker(l2, 129);
function V(t, i) {
  if (!u2(t) || !t.hasOwnProperty("raw"))
    throw Error("invalid template strings array");
  return e3 !== undefined ? e3.createHTML(i) : i;
}
var N = (t, i) => {
  const s = t.length - 1, e = [];
  let n, l = i === 2 ? "<svg>" : i === 3 ? "<math>" : "", c = v;
  for (let i = 0;i < s; i++) {
    const s = t[i];
    let a, u, d = -1, f = 0;
    for (;f < s.length && (c.lastIndex = f, u = c.exec(s), u !== null); )
      f = c.lastIndex, c === v ? u[1] === "!--" ? c = _ : u[1] !== undefined ? c = m : u[2] !== undefined ? (y2.test(u[2]) && (n = RegExp("</" + u[2], "g")), c = p2) : u[3] !== undefined && (c = p2) : c === p2 ? u[0] === ">" ? (c = n ?? v, d = -1) : u[1] === undefined ? d = -2 : (d = c.lastIndex - u[2].length, a = u[1], c = u[3] === undefined ? p2 : u[3] === '"' ? $ : g) : c === $ || c === g ? c = p2 : c === _ || c === m ? c = v : (c = p2, n = undefined);
    const x = c === p2 && t[i + 1].startsWith("/>") ? " " : "";
    l += c === v ? s + r3 : d >= 0 ? (e.push(a), s.slice(0, d) + h2 + s.slice(d) + o3 + x) : s + o3 + (d === -2 ? i : x);
  }
  return [V(t, l + (t[s] || "<?>") + (i === 2 ? "</svg>" : i === 3 ? "</math>" : "")), e];
};

class S2 {
  constructor({ strings: t, _$litType$: i }, e) {
    let r;
    this.parts = [];
    let l = 0, a = 0;
    const u = t.length - 1, d = this.parts, [f, v] = N(t, i);
    if (this.el = S2.createElement(f, e), P.currentNode = this.el.content, i === 2 || i === 3) {
      const t = this.el.content.firstChild;
      t.replaceWith(...t.childNodes);
    }
    for (;(r = P.nextNode()) !== null && d.length < u; ) {
      if (r.nodeType === 1) {
        if (r.hasAttributes())
          for (const t of r.getAttributeNames())
            if (t.endsWith(h2)) {
              const i = v[a++], s = r.getAttribute(t).split(o3), e = /([.?@])?(.*)/.exec(i);
              d.push({ type: 1, index: l, name: e[2], strings: s, ctor: e[1] === "." ? I : e[1] === "?" ? L : e[1] === "@" ? z : H }), r.removeAttribute(t);
            } else
              t.startsWith(o3) && (d.push({ type: 6, index: l }), r.removeAttribute(t));
        if (y2.test(r.tagName)) {
          const t = r.textContent.split(o3), i = t.length - 1;
          if (i > 0) {
            r.textContent = s2 ? s2.emptyScript : "";
            for (let s = 0;s < i; s++)
              r.append(t[s], c3()), P.nextNode(), d.push({ type: 2, index: ++l });
            r.append(t[i], c3());
          }
        }
      } else if (r.nodeType === 8)
        if (r.data === n3)
          d.push({ type: 2, index: l });
        else {
          let t = -1;
          for (;(t = r.data.indexOf(o3, t + 1)) !== -1; )
            d.push({ type: 7, index: l }), t += o3.length - 1;
        }
      l++;
    }
  }
  static createElement(t, i) {
    const s = l2.createElement("template");
    return s.innerHTML = t, s;
  }
}
function M(t, i, s = t, e) {
  if (i === E)
    return i;
  let h = e !== undefined ? s._$Co?.[e] : s._$Cl;
  const o = a2(i) ? undefined : i._$litDirective$;
  return h?.constructor !== o && (h?._$AO?.(false), o === undefined ? h = undefined : (h = new o(t), h._$AT(t, s, e)), e !== undefined ? (s._$Co ??= [])[e] = h : s._$Cl = h), h !== undefined && (i = M(t, h._$AS(t, i.values), h, e)), i;
}

class R {
  constructor(t, i) {
    this._$AV = [], this._$AN = undefined, this._$AD = t, this._$AM = i;
  }
  get parentNode() {
    return this._$AM.parentNode;
  }
  get _$AU() {
    return this._$AM._$AU;
  }
  u(t) {
    const { el: { content: i }, parts: s } = this._$AD, e = (t?.creationScope ?? l2).importNode(i, true);
    P.currentNode = e;
    let h = P.nextNode(), o = 0, n = 0, r = s[0];
    for (;r !== undefined; ) {
      if (o === r.index) {
        let i;
        r.type === 2 ? i = new k(h, h.nextSibling, this, t) : r.type === 1 ? i = new r.ctor(h, r.name, r.strings, this, t) : r.type === 6 && (i = new Z(h, this, t)), this._$AV.push(i), r = s[++n];
      }
      o !== r?.index && (h = P.nextNode(), o++);
    }
    return P.currentNode = l2, e;
  }
  p(t) {
    let i = 0;
    for (const s of this._$AV)
      s !== undefined && (s.strings !== undefined ? (s._$AI(t, s, i), i += s.strings.length - 2) : s._$AI(t[i])), i++;
  }
}

class k {
  get _$AU() {
    return this._$AM?._$AU ?? this._$Cv;
  }
  constructor(t, i, s, e) {
    this.type = 2, this._$AH = A, this._$AN = undefined, this._$AA = t, this._$AB = i, this._$AM = s, this.options = e, this._$Cv = e?.isConnected ?? true;
  }
  get parentNode() {
    let t = this._$AA.parentNode;
    const i = this._$AM;
    return i !== undefined && t?.nodeType === 11 && (t = i.parentNode), t;
  }
  get startNode() {
    return this._$AA;
  }
  get endNode() {
    return this._$AB;
  }
  _$AI(t, i = this) {
    t = M(this, t, i), a2(t) ? t === A || t == null || t === "" ? (this._$AH !== A && this._$AR(), this._$AH = A) : t !== this._$AH && t !== E && this._(t) : t._$litType$ !== undefined ? this.$(t) : t.nodeType !== undefined ? this.T(t) : d2(t) ? this.k(t) : this._(t);
  }
  O(t) {
    return this._$AA.parentNode.insertBefore(t, this._$AB);
  }
  T(t) {
    this._$AH !== t && (this._$AR(), this._$AH = this.O(t));
  }
  _(t) {
    this._$AH !== A && a2(this._$AH) ? this._$AA.nextSibling.data = t : this.T(l2.createTextNode(t)), this._$AH = t;
  }
  $(t) {
    const { values: i, _$litType$: s } = t, e = typeof s == "number" ? this._$AC(t) : (s.el === undefined && (s.el = S2.createElement(V(s.h, s.h[0]), this.options)), s);
    if (this._$AH?._$AD === e)
      this._$AH.p(i);
    else {
      const t = new R(e, this), s = t.u(this.options);
      t.p(i), this.T(s), this._$AH = t;
    }
  }
  _$AC(t) {
    let i = C.get(t.strings);
    return i === undefined && C.set(t.strings, i = new S2(t)), i;
  }
  k(t) {
    u2(this._$AH) || (this._$AH = [], this._$AR());
    const i = this._$AH;
    let s, e = 0;
    for (const h of t)
      e === i.length ? i.push(s = new k(this.O(c3()), this.O(c3()), this, this.options)) : s = i[e], s._$AI(h), e++;
    e < i.length && (this._$AR(s && s._$AB.nextSibling, e), i.length = e);
  }
  _$AR(t = this._$AA.nextSibling, s) {
    for (this._$AP?.(false, true, s);t !== this._$AB; ) {
      const s = i4(t).nextSibling;
      i4(t).remove(), t = s;
    }
  }
  setConnected(t) {
    this._$AM === undefined && (this._$Cv = t, this._$AP?.(t));
  }
}

class H {
  get tagName() {
    return this.element.tagName;
  }
  get _$AU() {
    return this._$AM._$AU;
  }
  constructor(t, i, s, e, h) {
    this.type = 1, this._$AH = A, this._$AN = undefined, this.element = t, this.name = i, this._$AM = e, this.options = h, s.length > 2 || s[0] !== "" || s[1] !== "" ? (this._$AH = Array(s.length - 1).fill(new String), this.strings = s) : this._$AH = A;
  }
  _$AI(t, i = this, s, e) {
    const h = this.strings;
    let o = false;
    if (h === undefined)
      t = M(this, t, i, 0), o = !a2(t) || t !== this._$AH && t !== E, o && (this._$AH = t);
    else {
      const e = t;
      let n, r;
      for (t = h[0], n = 0;n < h.length - 1; n++)
        r = M(this, e[s + n], i, n), r === E && (r = this._$AH[n]), o ||= !a2(r) || r !== this._$AH[n], r === A ? t = A : t !== A && (t += (r ?? "") + h[n + 1]), this._$AH[n] = r;
    }
    o && !e && this.j(t);
  }
  j(t) {
    t === A ? this.element.removeAttribute(this.name) : this.element.setAttribute(this.name, t ?? "");
  }
}

class I extends H {
  constructor() {
    super(...arguments), this.type = 3;
  }
  j(t) {
    this.element[this.name] = t === A ? undefined : t;
  }
}

class L extends H {
  constructor() {
    super(...arguments), this.type = 4;
  }
  j(t) {
    this.element.toggleAttribute(this.name, !!t && t !== A);
  }
}

class z extends H {
  constructor(t, i, s, e, h) {
    super(t, i, s, e, h), this.type = 5;
  }
  _$AI(t, i = this) {
    if ((t = M(this, t, i, 0) ?? A) === E)
      return;
    const s = this._$AH, e = t === A && s !== A || t.capture !== s.capture || t.once !== s.once || t.passive !== s.passive, h = t !== A && (s === A || e);
    e && this.element.removeEventListener(this.name, this, s), h && this.element.addEventListener(this.name, this, t), this._$AH = t;
  }
  handleEvent(t) {
    typeof this._$AH == "function" ? this._$AH.call(this.options?.host ?? this.element, t) : this._$AH.handleEvent(t);
  }
}

class Z {
  constructor(t, i, s) {
    this.element = t, this.type = 6, this._$AN = undefined, this._$AM = i, this.options = s;
  }
  get _$AU() {
    return this._$AM._$AU;
  }
  _$AI(t) {
    M(this, t);
  }
}
var j = { M: h2, P: o3, A: n3, C: 1, L: N, R, D: d2, V: M, I: k, H, N: L, U: z, B: I, F: Z };
var B = t2.litHtmlPolyfillSupport;
B?.(S2, k), (t2.litHtmlVersions ??= []).push("3.3.3");
var D = (t, i, s) => {
  const e = s?.renderBefore ?? i;
  let h = e._$litPart$;
  if (h === undefined) {
    const t = s?.renderBefore ?? null;
    e._$litPart$ = h = new k(i.insertBefore(c3(), t), t, undefined, s ?? {});
  }
  return h._$AI(t), h;
};
// node_modules/.bun/lit-element@4.2.2/node_modules/lit-element/lit-element.js
var s3 = globalThis;

class i3 extends y {
  constructor() {
    super(...arguments), this.renderOptions = { host: this }, this._$Do = undefined;
  }
  createRenderRoot() {
    const t = super.createRenderRoot();
    return this.renderOptions.renderBefore ??= t.firstChild, t;
  }
  update(t) {
    const r = this.render();
    this.hasUpdated || (this.renderOptions.isConnected = this.isConnected), super.update(t), this._$Do = D(r, this.renderRoot, this.renderOptions);
  }
  connectedCallback() {
    super.connectedCallback(), this._$Do?.setConnected(true);
  }
  disconnectedCallback() {
    super.disconnectedCallback(), this._$Do?.setConnected(false);
  }
  render() {
    return E;
  }
}
i3._$litElement$ = true, i3["finalized"] = true, s3.litElementHydrateSupport?.({ LitElement: i3 });
var o4 = s3.litElementPolyfillSupport;
o4?.({ LitElement: i3 });
(s3.litElementVersions ??= []).push("4.2.2");
// designs/compact/actions/button.json
var button_default = {
  sizes: { default: { height: 32, padding: 12, icon: 16, gap: 6, outline: 1, radius: 8, fontSize: 14, lineHeight: 20, fontWeight: 400 } },
  variants: {
    outlined: { container: "surface", label: "on-surface", outline: "outline" },
    filled: { container: "accent-strong", label: "on-accent" },
    tonal: { container: "on-surface", label: "surface" },
    text: { label: "on-surface" }
  },
  tones: {
    error: {
      outlined: { container: "surface", label: "error", outline: "error" },
      filled: { container: "error-strong", label: "on-error" },
      tonal: { container: "error-strong", label: "on-error" },
      text: { label: "error" }
    }
  },
  pressed: {
    outlined: { container: "accent-strong", label: "on-accent", outline: "accent" },
    filled: { container: "accent-strong", label: "on-accent", outline: "accent" },
    tonal: { container: "accent-strong", label: "on-accent", outline: "accent" },
    text: { container: "accent-strong", label: "on-accent", outline: "accent" }
  },
  minTouchTarget: 24,
  anatomy: [
    { name: "Container", part: "button", side: "left", ring: true },
    { name: "Icon (optional)", part: "icon", side: "top" },
    { name: "Label text", part: "label", side: "bottom" }
  ],
  measurements: [
    { name: "Height", size: "height", from: "button.top", to: "button.bottom", side: "left" },
    { name: "Left padding", size: "padding", from: "button.left", to: "icon|label.left", side: "top", zone: true },
    { name: "Gap", size: "gap", from: "icon.right", to: "label.left", side: "top", zone: true },
    { name: "Right padding", size: "padding", from: "label.right", to: "button.right", side: "top", zone: true },
    { name: "Icon", size: "icon", from: "icon.left", to: "icon.right", side: "top" },
    { name: "Corner radius", size: "radius", part: "button", style: "border-top-left-radius" },
    { name: "Font size", size: "fontSize", part: "button", style: "font-size" }
  ],
  states: {
    enabled: "Default appearance",
    hovered: "6 % of the label color mixed into the container",
    focused: "Focus ring of 2 px in accent, for keyboard focus only",
    pressed: "12 % of the label color mixed into the container",
    disabled: "The whole component at 45 % opacity",
    toggled: "With toggle, off: filled and tonal look outlined, as they look on otherwise. On: container in accent-strong with an outline in accent, which stands out from the page also in dark, label in on-accent",
    toned: 'tone="error": an action that destroys. filled and tonal in error-strong, outlined and text with the label in error, outlined with its outline in error. A toggle takes no tone'
  }
};

// components/actions/button/frame.ts
var buttonFrame = i`
  :host { display: inline-block; vertical-align: middle; }
  button { display: inline-flex; align-items: center; box-sizing: border-box; white-space: nowrap; cursor: pointer; }
  [part="icon"] { display: inline-flex; }
  [part="icon"][hidden] { display: none; }
  ::slotted([slot="icon"]) { width: 100%; height: 100%; fill: currentColor; }
  :host([disabled]) button { cursor: default; }
`;
var buttonHeadless = [buttonFrame, i`
  button { justify-content: center; gap: 8px; min-height: 24px; padding: 4px 12px; font: inherit; }
  [part="icon"] { width: 18px; height: 18px; }
  :host([toggle][pressed]) button { outline: 2px solid Highlight; outline-offset: -2px; }
`];
var buttonForced = i`
  @media (forced-colors: active) {
    button { outline: 1px solid ButtonText; outline-offset: -1px; }
    :host([disabled]) button { color: GrayText !important; outline-color: GrayText; opacity: 1; }
    :host button:focus-visible { outline: 2px solid Highlight; outline-offset: 2px; }
    :host([toggle][pressed]:not([disabled])) button:not(:focus-visible) { outline: 2px solid Highlight; outline-offset: -2px; }
    :host([toggle][pressed][disabled]) button { outline: 2px solid GrayText; outline-offset: -2px; }
  }
`;

// components/shared/css.ts
var px = (n) => r(`${n}px`);
var dropdown = i`
  position-anchor: --field; position-area: block-end span-inline-end; justify-self: start;
  position-try-fallbacks: flip-block, flip-inline, flip-block flip-inline;
  box-sizing: border-box; inset: auto; margin: 4px 0; border: 0; max-width: calc(100vw - 16px); overflow-y: auto;`;
var labelSupportHeadless = i`
  [part="label"] { display: block; margin-bottom: 4px; }
  [part="label"]:empty { display: none; }
  [part="support"] { margin-top: 4px; font-size: .875em; }
  [part="support"].empty { display: none; }
  :host([disabled]) [part="label"], :host([disabled]) [part="support"] { color: GrayText; }
`;
var fieldHeadless = i`
  :host { display: inline-block; vertical-align: top; }
  [part="field"] { position: relative; display: grid; grid-template-columns: auto auto minmax(0, 1fr) auto auto; align-items: center; }
  [part="field"]::before { content: ""; grid-area: 2 / 1 / 3 / -1; align-self: stretch; border: 1px solid currentColor; border-radius: 2px; pointer-events: none; }
  [part="field"] > * { grid-row: 2; }
  [part="label"] { grid-row: 1; grid-column: 1 / -1; margin-bottom: 4px; }
  [part="label"]:empty { display: none; }
  [part="leading"] { grid-column: 1; display: flex; width: 24px; height: 24px; margin-left: 4px; }
  [part="leading"][hidden] { display: none; }
  ::slotted([slot="leading-icon"]) { width: 100%; height: 100%; fill: currentColor; }
  [part="prefix"] { grid-column: 2; padding-left: 4px; white-space: pre; }
  .control {
    grid-column: 3; box-sizing: border-box; width: 100%; min-width: 0; min-height: 28px; margin: 0; padding: 4px;
    border: 0; outline: none; background: transparent; font: inherit; color: inherit;
  }
  [part="suffix"] { grid-column: 4; padding-right: 4px; white-space: pre; }
  .trailing { grid-column: 5; display: flex; margin-right: 2px; }
  .trailing > button {
    display: flex; align-items: center; justify-content: center; width: 24px; height: 24px; margin: 0; padding: 0;
    border: 0; background: transparent; color: inherit; font: inherit; cursor: pointer;
  }
  .trailing > button:focus-visible { outline: 2px solid Highlight; outline-offset: -2px; }
  :is([part="clear-icon"], [part="icon"], [part="file-icon"]) { display: none; }
  [part="clear"]::before { content: "×"; font-size: 1.25em; line-height: 1; }
  [part="field"]:focus-within::before { outline: 2px solid Highlight; outline-offset: 1px; }
  [part="field"].error::before { border-style: double; border-width: 3px; }
  :host([readonly]) [part="field"]::before { border-style: dashed; }
  :host([disabled]) { color: GrayText; }
  :host([disabled]) [part="field"] { pointer-events: none; }
  .below { display: flex; gap: 8px; }
  [part="support"] { flex: 1; min-width: 0; margin-top: 4px; font-size: .875em; }
  [part="support"].empty { display: none; }
  [part="counter"] { flex: none; margin-top: 4px; margin-left: auto; font-size: .875em; }
`;
var disabledForced = (item = "") => i`
  :host([disabled])${r(item && `, ${item}`)} { opacity: 1 !important; }
  :host([disabled]) *${r(item && `, ${item}, ${item} *`)} {
    color: GrayText !important; fill: GrayText !important; border-color: GrayText !important; outline-color: GrayText !important;
  }
`;
var panelForced = i`@media (forced-colors: active) { [part="panel"] { border: 1px solid CanvasText; } }`;
var optionAreaForced = (box) => i`
  ${r(box)} { outline: 1px solid CanvasText !important; outline-offset: -1px !important; }
  .error ${r(box)}, ${r(box)}.error { outline-width: 2px !important; outline-offset: -2px !important; }
  [part="option"]:focus-visible { outline: 2px solid Highlight; outline-offset: 2px; }
  :host([disabled]), [part="option"]:disabled { opacity: 1 !important; }
  :host([disabled]) :is([part="option"], [part="label"], [part="support"]), [part="option"]:disabled { color: GrayText !important; }
`;
var valueChipForced = i`@media (forced-colors: active) { [part="chip"] { outline: 1px solid CanvasText; outline-offset: -1px; } }`;
var fieldForced = i`
  @media (forced-colors: active) {
    [part="field"] { outline: 1px solid CanvasText; outline-offset: -1px; }
    [part="field"].error { outline: 2px solid CanvasText; outline-offset: -2px; }
    [part="field"]:focus-within { outline: 2px solid Highlight; outline-offset: -2px; }
    :host([disabled]) :is([part="field"], .control, [part="label"], [part="support"], [part="counter"], [part="leading"], .trailing > *) { color: GrayText; }
    :host([disabled]) [part="field"] { border-color: GrayText; outline-color: GrayText; }
    :host([disabled]) { opacity: 1 !important; }
  }
`;
var pickerButtonHeadless = i`
  [part="button"]::before { content: "▾"; }
`;
var panelHeadless = i`
  [part="field"] { anchor-name: --field; }
  [part="panel"] { ${dropdown} padding: 8px; border: 1px solid CanvasText; background: Canvas; color: CanvasText; max-height: calc(100dvh - 16px); }
  /* The focus rings a control outside it, apart from what marks its state inside. */
  [part="panel"] :is(button, input):focus-visible { outline: 2px solid Highlight; outline-offset: 2px; }
  [part="actions"] { display: flex; align-items: center; justify-content: flex-end; gap: 8px; margin-top: 8px; }
  .name { position: absolute; width: 1px; height: 1px; overflow: hidden; clip-path: inset(50%); white-space: nowrap; }
`;
var markHeadless = (selected, multiple, self = ":not(*)") => i`
  [part~="mark"] { position: relative; flex: none; display: inline-block; box-sizing: border-box; width: 16px; height: 16px; vertical-align: middle; }
  [part="check"] { display: none; }
  ${r(selected)} [part~="mark"]::after, [part~="mark"]${r(self)}::after {
    content: ""; position: absolute; left: 4px; top: 0; box-sizing: border-box; width: 6px; height: 11px;
    border: solid; border-width: 0 2px 2px 0; transform: rotate(45deg);
  }
  ${r(multiple)} [part~="mark"] { border: 1px solid currentColor; }
`;

// designs/compact/css.ts
var color = (role) => r(`var(--h5-compact-${role})`);
var tint = (container, percent) => r(`color-mix(in srgb, currentColor ${percent}%, ${container})`);
var font = i`var(--h5-compact-typeface, Inter, Roboto, system-ui, sans-serif)`;
var focusRing = i`outline: 2px solid ${color("accent")}; outline-offset: 2px;`;

// designs/compact/actions/button.ts
var d3 = button_default.sizes.default;
var { outlined } = button_default.variants;
var look = (host, v) => `
  :host(${host}) button {
    --container: ${v.container ? color(v.container) : "transparent"};
    color: ${color(v.label)}; border-color: ${v.outline ? color(v.outline) : "transparent"};
  }`;
var variants = { ...button_default.variants, elevated: outlined };
var tones = { ...button_default.tones.error, elevated: button_default.tones.error.outlined };
var pressed = { ...button_default.pressed, elevated: button_default.pressed.outlined };
var variantCss = Object.entries(variants).map(([name, v]) => look(`[variant="${name}"]`, v)).join("") + Object.entries(tones).map(([name, v]) => look(`[variant="${name}"][tone="error"]:not([toggle])`, v)).join("") + look(':is([variant="filled"], [variant="tonal"])[toggle]:not([pressed])', outlined) + Object.entries(pressed).map(([name, v]) => look(`[variant="${name}"][toggle][pressed]`, v)).join("");
var button = {
  styles: [buttonFrame, i`
    button {
      justify-content: center; gap: ${px(d3.gap)}; height: ${px(d3.height)}; margin: 0; padding: 0 ${px(d3.padding - d3.outline)};
      border: ${px(d3.outline)} solid; border-radius: ${px(d3.radius)}; background: var(--container);
      font-family: ${font}; font-size: ${px(d3.fontSize)}; line-height: ${px(d3.lineHeight)}; font-weight: ${d3.fontWeight};
    }
    button:hover { background: ${tint("var(--container)", 6)}; }
    button:active { background: ${tint("var(--container)", 12)}; }
    button:focus-visible { ${focusRing} }
    [part="icon"] { width: ${px(d3.icon)}; height: ${px(d3.icon)}; }
    ::slotted([slot="icon"]) { pointer-events: none; }
    :host([disabled]) button { opacity: .45; background: var(--container); }
    ${buttonForced}
  `, r(variantCss)],
  defaults: { variant: "outlined" }
};
// designs/compact/actions/icon-button.json
var icon_button_default = {
  sizes: { default: { height: 28, padding: 6, icon: 16, radius: 6 } },
  variants: {
    standard: { icon: "on-surface-muted" },
    filled: { container: "accent-strong", icon: "on-accent" }
  },
  tones: { error: { standard: { icon: "error" }, filled: { container: "error-strong", icon: "on-error" } } },
  pressed: { standard: { container: "accent", icon: "on-accent" } },
  minTouchTarget: 24,
  anatomy: [
    { name: "Container", part: "container", side: "left", ring: true },
    { name: "Icon", part: "icon", side: "top" }
  ],
  measurements: [
    { name: "Height", size: "height", from: "container.top", to: "container.bottom", side: "left" },
    { name: "Left padding", size: "padding", from: "container.left", to: "icon.left", side: "top", zone: true },
    { name: "Icon", size: "icon", from: "icon.left", to: "icon.right", side: "top" },
    { name: "Right padding", size: "padding", from: "icon.right", to: "container.right", side: "top", zone: true },
    { name: "Width", size: "height", from: "container.left", to: "container.right", side: "bottom" },
    { name: "Corner radius", size: "radius", part: "container", style: "border-top-left-radius" }
  ],
  states: {
    enabled: "Default appearance. standard without a visible container; filled in accent-strong, for the one action of a view that is an icon alone. tonal and outlined look standard",
    hovered: "Container in the icon color at 10 %",
    focused: "Focus ring of 2 px in accent, for keyboard focus only",
    pressed: "Container in the icon color at 18 %",
    disabled: "The whole component at 45 % opacity",
    toned: 'tone="error": an action that destroys. standard with the icon in error, filled in error-strong. A toggle takes no tone',
    toggled: "With toggle and on: container in accent, icon in on-accent. Off: as standard, also when filled"
  }
};

// components/actions/icon-button/frame.ts
var iconButtonFrame = i`
  :host { display: inline-flex; flex: none; vertical-align: middle; cursor: pointer; outline: none; -webkit-tap-highlight-color: transparent; }
  [part="container"] { display: flex; box-sizing: border-box; }
  [part="icon"] { display: flex; }
  ::slotted(*) { width: 100%; height: 100%; fill: currentColor; }
  :host([disabled]) { cursor: default; }
`;
var iconButtonHeadless = [iconButtonFrame, i`
  [part="target"] { display: none; }
  [part="container"] { width: 40px; height: 40px; padding: 8px; border-radius: 4px; }
  [part="icon"] { width: 24px; height: 24px; }
  :host(:focus-visible) [part="container"] { outline: 2px solid Highlight; outline-offset: 2px; }
  :host([toggle][pressed]) [part="container"] { background: Highlight; color: HighlightText; }
  :host([disabled]) [part="container"] { color: GrayText; }
`];
var iconButtonForced = i`
  @media (forced-colors: active) {
    :host(:not([variant="standard"])) [part="container"] { outline: 1px solid ButtonText; outline-offset: -1px; }
    :host([disabled]) { opacity: 1; }
    :host([disabled]) [part="container"] { color: GrayText !important; outline-color: GrayText; }
    :host(:focus-visible) [part="container"] { outline: 2px solid Highlight; outline-offset: 2px; }
    :host([toggle][pressed]:not([disabled]):not(:focus-visible)) [part="container"] { outline: 2px solid Highlight; outline-offset: -2px; }
    :host([toggle][pressed][disabled]) [part="container"] { outline: 2px solid GrayText; outline-offset: -2px; }
  }
`;

// designs/compact/actions/icon-button.ts
var d4 = icon_button_default.sizes.default;
var on = icon_button_default.pressed.standard;
var filled = icon_button_default.variants.filled;
var error = icon_button_default.tones.error;
var solid = (host, v) => `
  :host(${host}) [part="container"] { background: ${color(v.container)}; color: ${color(v.icon)}; }
  :host(${host}:not([disabled]):hover) [part="container"] { background: ${tint(`var(--h5-compact-${v.container})`, 10)}; }
  :host(${host}:not([disabled]):active) [part="container"] { background: ${tint(`var(--h5-compact-${v.container})`, 18)}; }`;
var iconButton = {
  styles: [iconButtonFrame, r(solid('[variant="filled"]:not([toggle])', filled) + solid('[variant="filled"][tone="error"]:not([toggle])', error.filled) + `:host(:not([variant="filled"])[tone="error"]:not([toggle])) [part="container"] { color: ${color(error.standard.icon)}; }`), i`
    [part="target"] { display: none; }
    [part="container"] { width: ${px(d4.height)}; height: ${px(d4.height)}; padding: ${px(d4.padding)};
      border-radius: ${px(d4.radius)}; color: ${color(icon_button_default.variants.standard.icon)}; }
    :host(:hover) [part="container"] { background: ${tint("transparent", 10)}; }
    :host(:active) [part="container"] { background: ${tint("transparent", 18)}; }
    :host(:focus-visible) [part="container"] { ${focusRing} }
    [part="icon"] { width: ${px(d4.icon)}; height: ${px(d4.icon)}; }
    ::slotted(*) { pointer-events: none; }
    /*
     * On: in the accent. Disabled, it keeps it at the opacity of the whole component, so that its
     * state stays visible.
     */
    :host([toggle][pressed]) [part="container"] { background: ${color(on.container)}; color: ${color(on.icon)}; }
    :host([toggle][pressed]:not([disabled]):hover) [part="container"] { background: ${tint(`var(--h5-compact-${on.container})`, 10)}; }
    :host([toggle][pressed]:not([disabled]):active) [part="container"] { background: ${tint(`var(--h5-compact-${on.container})`, 18)}; }
    :host([disabled]) { opacity: .45; }
    :host([disabled]) [part="container"] { background: none; }
    ${iconButtonForced}
  `]
};
// designs/compact/others/badge.json
var badge_default = {
  sizes: { default: { small: 6, height: 14, padding: 4, fontSize: 10, overlapX: 8, overlapY: 8 } },
  variants: {
    small: { container: "accent" },
    large: { container: "accent-strong", text: "on-accent" }
  },
  anatomy: [
    { name: "Container", part: "badge", side: "left", ring: true },
    { name: "Text", part: "badge", side: "bottom", variants: ["large"] }
  ],
  measurements: [
    { name: "Diameter", size: "small", from: "small.left", to: "small.right", side: "top", variants: ["small"] },
    { name: "Height", size: "height", from: "large.top", to: "large.bottom", side: "left", variants: ["large"] },
    { name: "Left padding", size: "padding", from: "large.left", to: "large.content.left", side: "top", zone: true, variants: ["large"] },
    { name: "Right padding", size: "padding", from: "large.content.right", to: "large.right", side: "top", zone: true, variants: ["large"] },
    { name: "Smallest width", size: "height", part: "large", style: "min-width", variants: ["large"] },
    { name: "Font size", size: "fontSize", part: "large", style: "font-size", variants: ["large"] }
  ],
  states: {
    enabled: "On an icon, a dot sits in the corner. A text covers 8 px of its width and height"
  }
};

// components/others/badge/frame.ts
var badgeFrame = (d) => i`
  :host { position: relative; display: inline-flex; vertical-align: middle; }
  ::slotted(svg) { width: 100%; height: 100%; fill: currentColor; }
  [part~="badge"] { flex: none; box-sizing: border-box; pointer-events: none; }
  [part~="small"] { width: ${px(d.small)}; height: ${px(d.small)}; border-radius: 50%; }
  [part~="large"] {
    min-width: ${px(d.height)}; height: ${px(d.height)}; padding: 0 ${px(d.padding)}; border-radius: ${px(d.height / 2)};
    font-size: ${px(d.fontSize)}; line-height: ${px(d.height)}; font-weight: 500; text-align: center; white-space: nowrap;
  }
  .attached { position: absolute; z-index: 1; }
  .attached[part~="small"] { top: 0; right: 0; }
  .attached[part~="large"] { left: calc(100% - ${px(d.overlapX)}); bottom: calc(100% - ${px(d.overlapY)}); }
  @media (forced-colors: active) {
    [part~="small"] { background: CanvasText !important; }
    [part~="large"] { outline: 1px solid CanvasText; }
  }
`;
var headlessSize = { small: 6, height: 16, padding: 4, fontSize: 11, overlapX: 12, overlapY: 14 };
var badgeHeadless = [badgeFrame(headlessSize), i`
  [part~="small"] { background: currentColor; }
  [part~="large"] { background: CanvasText; color: Canvas; font-family: inherit; }
`];

// designs/compact/others/badge.ts
var { small, large } = badge_default.variants;
var badge = {
  styles: [badgeFrame(badge_default.sizes.default), i`
    [part~="small"] { background: ${color(small.container)}; }
    [part~="large"] { background: ${color(large.container)}; color: ${color(large.text)}; font-family: ${font}; }
  `]
};
// designs/compact/values/checkbox.json
var checkbox_default = {
  sizes: { default: { height: 16, padding: 0, icon: 16, radius: 4, outline: 1 } },
  variants: {
    unselected: { container: "surface", outline: "outline-strong" },
    selected: { container: "accent", icon: "on-accent" },
    indeterminate: { container: "accent", icon: "on-accent" },
    error: { container: "error", icon: "surface", outline: "error" }
  },
  minTouchTarget: 24,
  anatomy: [
    { name: "Container", part: "container", side: "left", ring: true },
    { name: "Icon", part: "icon", side: "top" }
  ],
  measurements: [
    { name: "Container", size: "height", from: "container.left", to: "container.right", side: "top" },
    { name: "Height", size: "height", from: "container.top", to: "container.bottom", side: "left" },
    { name: "Touch target", size: "minTouchTarget", from: "target.left", to: "target.right", side: "bottom" },
    { name: "Corner radius", size: "radius", part: "container", style: "border-top-left-radius" }
  ],
  states: {
    enabled: "Default appearance",
    hovered: "Container 6 % darker",
    focused: "Focus ring of 2 px in accent, for keyboard focus only",
    pressed: "Container 12 % darker",
    disabled: "The whole component at 45 % opacity"
  }
};

// components/values/checkbox/frame.ts
var boxHeadless = (on, mixed) => i`
  [part="container"] { position: relative; flex: none; box-sizing: border-box; width: 18px; height: 18px; margin: 3px; border: 2px solid currentColor; border-radius: 2px; }
  [part="mark"] { position: absolute; display: none; pointer-events: none; }
  ${r(on)} [part="mark"] { display: block; left: 4px; top: 0; width: 4px; height: 9px; border: solid currentColor; border-width: 0 2px 2px 0; transform: rotate(45deg); }
  ${mixed ? i`${r(mixed)} [part="mark"] { left: 2px; top: 5px; width: 10px; height: 0; border-width: 0 0 2px; transform: none; }` : i``}
`;
var checkboxFrame = (d) => i`
  :host { display: inline-flex; flex: none; vertical-align: middle; cursor: pointer; outline: none; -webkit-tap-highlight-color: transparent; }
  :host([disabled]) { cursor: default; }
  [part="root"] { position: relative; display: flex; }
  [part="mark"] { display: none; }
  [part="container"] { box-sizing: border-box; width: ${px(d.height)}; height: ${px(d.height)}; border-radius: ${px(d.radius)}; }
  [part="icon"] { width: ${px(d.icon)}; height: ${px(d.icon)}; visibility: hidden; }
  .on [part="icon"] { visibility: visible; }
`;
var checkboxHeadless = [boxHeadless(".on", ".indeterminate"), i`
  :host { position: relative; display: inline-flex; flex: none; vertical-align: middle; cursor: pointer; outline: none; }
  [part="root"] { position: relative; display: flex; }
  [part="state"], [part="icon"] { display: none; }
  :host([disabled]) { cursor: default; color: GrayText; }
  [part="target"] { position: absolute; top: 50%; left: 50%; width: 24px; height: 24px; transform: translate(-50%, -50%); }
  .error [part="container"] { border-style: double; border-width: 3px; }
  :host(:focus-visible) [part="container"] { outline: 2px solid Highlight; outline-offset: 2px; }
`];
var boxForced = (on, disabled, disabledOn) => {
  const off = (part, of = disabled) => r(of.map((d) => `${d} ${part}`).join(", "));
  return i`
    [part="container"] {
      forced-color-adjust: none; border-color: CanvasText !important; background: Canvas !important; box-shadow: none !important;
      outline: 2px solid CanvasText !important; outline-offset: -2px !important; filter: none !important; opacity: 1 !important;
    }
    ${r(on)} [part="container"] { border-color: Highlight !important; background: Highlight !important; outline-color: Highlight !important; }
    .error [part="container"] { outline-width: 3px !important; outline-offset: -3px !important; }
    [part="icon"] { color: HighlightText !important; }
    ${off('[part="container"]')} { border-color: GrayText !important; outline-color: GrayText !important; }
    ${off('[part="container"]', disabledOn)} { background: GrayText !important; }
    ${off('[part="icon"]')} { color: Canvas !important; }
  `;
};
var checkboxForced = i`
  @media (forced-colors: active) {
    :host([disabled]) { color: GrayText; opacity: 1 !important; }
    ${boxForced(".on", [":host([disabled])"], [":host([disabled]) .on"])}
    :host(:focus-visible) [part="container"] { box-shadow: 0 0 0 2px Canvas, 0 0 0 4px Highlight !important; }
  }
`;

// designs/compact/values/checkbox.ts
var d5 = checkbox_default.sizes.default;
var { unselected, selected, error: error2 } = checkbox_default.variants;
var checkbox = {
  styles: [checkboxFrame(d5), i`
    [part="state"] { display: none; }
    [part="container"] { position: relative;
      background: ${color(unselected.container)}; box-shadow: inset 0 0 0 ${px(d5.outline)} ${color(unselected.outline)}; }
    [part="target"] { position: absolute; top: 50%; left: 50%; width: ${px(checkbox_default.minTouchTarget)}; height: ${px(checkbox_default.minTouchTarget)}; transform: translate(-50%, -50%); }
    [part="icon"] { position: absolute; inset: 0; fill: none; color: ${color(selected.icon)}; stroke: currentColor; stroke-width: 2; pointer-events: none; }
    .on [part="container"] { background: ${color(selected.container)}; box-shadow: none; }
    .error [part="container"] { box-shadow: inset 0 0 0 ${px(d5.outline)} ${color(error2.outline)}; }
    .error.on [part="container"] { background: ${color(error2.container)}; }
    .error [part="icon"] { color: ${color(error2.icon)}; }
    :host(:hover) [part="container"] { filter: brightness(.94); }
    :host(:active) [part="container"] { filter: brightness(.88); }
    :host(:focus-visible) [part="container"] { ${focusRing} }
    :host([disabled]) { opacity: .45; }
    :host([disabled]) [part="container"] { filter: none; }
    ${checkboxForced}
  `],
  icons: {
    check: w`<svg viewBox="0 0 16 16"><path d="M3.5 8.5l3 3 6-6.5"></path></svg>`,
    indeterminate: w`<svg viewBox="0 0 16 16"><path d="M4 8h8"></path></svg>`
  }
};
// designs/compact/values/switch.json
var switch_default = {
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

// components/values/switch/frame.ts
var switchFrame = (d) => i`
  :host { display: inline-flex; flex: none; vertical-align: middle; cursor: pointer; outline: none; -webkit-tap-highlight-color: transparent; }
  :host([disabled]) { cursor: default; }
  [part="track"] { position: relative; box-sizing: border-box; width: ${px(d.width)}; height: ${px(d.height)}; border-radius: ${px(d.height / 2)}; transition: background .15s; }
  [part="handle"] { width: ${px(d.handle)}; height: ${px(d.handle)}; border-radius: 50%; }
`;
var switchHeadless = i`
  :host { position: relative; display: inline-flex; flex: none; vertical-align: middle; cursor: pointer; outline: none; }
  :host([disabled]) { cursor: default; color: GrayText; }
  [part="track"] { position: relative; box-sizing: border-box; width: 40px; height: 24px; border: 2px solid currentColor; border-radius: 12px; }
  [part="target"] { position: absolute; inset: -2px; }
  [part="position"] { display: contents; }
  [part="state"] { display: none; }
  [part="handle"] { position: absolute; top: 2px; left: 2px; box-sizing: border-box; width: 16px; height: 16px; border: 2px solid currentColor; border-radius: 50%; pointer-events: none; }
  .on [part="handle"] { left: 18px; background: currentColor; }
  :host(:focus-visible) [part="track"] { outline: 2px solid Highlight; outline-offset: 2px; }
`;
var switchForced = i`
  @media (forced-colors: active) {
    :host([disabled]) { color: GrayText; opacity: 1 !important; }
    [part="state"] { display: none; }
    [part="track"] {
      forced-color-adjust: none; background: Canvas !important; box-shadow: inset 0 0 0 2px CanvasText !important;
      filter: none !important; opacity: 1 !important;
    }
    [part="handle"] { forced-color-adjust: none; background: CanvasText !important; box-shadow: none !important; }
    .on[part="track"] { background: Highlight !important; box-shadow: none !important; }
    .on [part="handle"] { background: HighlightText !important; }
    :host(:focus-visible) [part="track"] { outline: 2px solid Highlight !important; outline-offset: 2px !important; }
    :host([disabled]) [part="track"] { box-shadow: inset 0 0 0 2px GrayText !important; }
    :host([disabled]) [part="handle"] { background: GrayText !important; }
    :host([disabled]) .on[part="track"] { background: GrayText !important; box-shadow: none !important; }
    :host([disabled]) .on [part="handle"] { background: Canvas !important; }
  }
`;

// designs/compact/values/switch.ts
var d6 = switch_default.sizes.default;
var { off, on: on2 } = switch_default.variants;
var toggleSwitch = {
  styles: [switchFrame(d6), i`
    [part="track"] { background: ${color(off.track)}; }
    /* The handle has no state layer: it lies in the track itself. */
    [part="position"] { display: contents; }
    [part="state"] { display: none; }
    [part="target"] { position: absolute; inset: 50% 0 auto; height: ${px(switch_default.minTouchTarget)}; transform: translateY(-50%); }
    [part="handle"] { position: absolute; top: ${px(d6.padding)}; left: ${px(d6.padding)}; background: ${color(off.handle)}; transition: left .15s; }
    .on[part="track"] { background: ${color(on2.track)}; }
    .on [part="handle"] { left: ${px(d6.width - d6.padding - d6.handle)}; background: ${color(on2.handle)}; }
    :host(:hover) [part="track"] { filter: brightness(.94); }
    :host(:active) [part="track"] { filter: brightness(.88); }
    :host(:focus-visible) [part="track"] { ${focusRing} }
    :host([disabled]) { opacity: .45; }
    :host([disabled]) [part="track"] { filter: none; }
    ${switchForced}
    @media (prefers-reduced-motion: reduce) { [part="track"], [part="handle"] { transition: none; } }
  `]
};
// designs/compact/values/segmented-button.json
var segmented_button_default = {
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

// components/others/tooltip/frame.ts
var tooltipBox = (d) => i`
  [part="tooltip"] {
    position-area: block-start; position-try-fallbacks: flip-block; position-visibility: anchors-visible;
    box-sizing: border-box; inset: auto; width: max-content; max-width: ${px(d.maxWidth)}; margin: ${px(d.gap)} 8px; padding: ${px(d.paddingBlock)} ${px(d.padding)}; border: 0;
    border-radius: ${px(d.radius)}; font-size: ${px(d.fontSize)}; line-height: ${px(d.lineHeight)}; font-weight: 400; text-align: start; white-space: normal; overflow-wrap: anywhere;
    letter-spacing: normal; pointer-events: auto;
  }
  /*
   * The part the tooltip belongs to, while it shows (view.ts). h5-tooltip anchors it to its own
   * part.
   */
  [data-tooltip-anchor] { anchor-name: --tooltip; }
  [part="tooltip"] { position-anchor: --tooltip; }
  @media (prefers-reduced-motion: no-preference) {
    [part="tooltip"]:popover-open { transition: opacity .1s; }
    @starting-style { [part="tooltip"]:popover-open { opacity: 0; } }
  }
  @media (forced-colors: active) { [part="tooltip"] { border: 1px solid CanvasText; } }
`;
var tooltipFrame = i`
  :host { display: inline-flex; vertical-align: middle; }
  [part="anchor"] { display: inline-flex; min-width: 0; anchor-name: --anchor; }
  [part="tooltip"] { position-anchor: --anchor; }
`;
var headlessTooltipSize = { padding: 8, paddingBlock: 4, radius: 4, maxWidth: 200, fontSize: 12, lineHeight: 16, gap: 4 };
var tooltipHeadless = [tooltipBox(headlessTooltipSize), i`
  [part="tooltip"] { background: Canvas; color: CanvasText; border: 1px solid CanvasText; font-family: inherit; }
`];
var tooltipElementHeadless = [tooltipHeadless, tooltipFrame];

// components/values/segmented-button/frame.ts
var segmentedButtonFrame = (d) => i`
  :host { display: inline-block; vertical-align: middle; }
  button {
    display: flex; align-items: center; gap: ${px(d.gap)}; box-sizing: border-box; margin: 0; border: 0; background: transparent;
    font-size: ${px(d.fontSize)}; white-space: nowrap; cursor: pointer;
  }
  [part="icon"] { flex: none; display: flex; width: ${px(d.icon)}; height: ${px(d.icon)}; fill: currentColor; }
  [part="icon"] > * { width: 100%; height: 100%; }
  button:disabled { cursor: default; }
`;
var segmentedButtonHeadless = [tooltipHeadless, i`
  :host { display: inline-block; vertical-align: middle; }
  [part="group"] { display: inline-flex; }
  button { display: inline-flex; align-items: center; justify-content: center; gap: 4px; min-height: 24px; padding: 2px 12px; font: inherit; }
  button[aria-checked="true"] { font-weight: bold; outline: 2px solid Highlight; outline-offset: -2px; }
  /* The focus ring stands outside the segment, apart from the outline of the selection. */
  button:focus-visible { outline: 2px solid Highlight; outline-offset: 2px; }
  [part="check"] { display: none; }
  [part="icon"] { display: flex; width: 18px; height: 18px; fill: currentColor; }
  [part="icon"] > * { width: 100%; height: 100%; }
`];
var segmentedButtonForced = i`
  @media (forced-colors: active) {
    button { outline: 1px solid ButtonText; outline-offset: -1px; }
    button:focus-visible { outline: 2px solid Highlight; outline-offset: -2px; }
    button[aria-checked="true"]:not(:focus-visible) { outline: 2px solid Highlight; outline-offset: -2px; }
    button:disabled { color: GrayText !important; opacity: 1 !important; }
    button[aria-checked="true"]:disabled { outline-color: GrayText; }
  }
`;
// designs/compact/others/tooltip.json
var tooltip_default = {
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

// designs/compact/tooltip.ts
var { container, text } = tooltip_default.variants.plain;
var tooltipLook = [tooltipBox(tooltip_default.sizes.default), i`
  [part="tooltip"] { background: ${color(container)}; color: ${color(text)}; font-family: ${font}; }
`];

// designs/compact/values/segmented-button.ts
var d7 = segmented_button_default.sizes.default;
var { selected: selected2, unselected: unselected2 } = segmented_button_default.variants;
var segmentedButton = {
  styles: [tooltipLook, segmentedButtonFrame(d7), i`
    /* No check mark in front of the selected label. */
    [part="check"] { display: none; }
    [part="group"] { display: inline-flex; box-sizing: border-box; height: ${px(d7.height)}; padding: ${px(d7.inset)};
      border-radius: ${px(d7.radius)}; background: ${color(segmented_button_default.colors.container)}; }
    button {
      height: ${px(d7.segment)}; padding: 0 ${px(d7.padding)}; border-radius: ${px(d7.radius - d7.inset)}; color: ${color(unselected2.label)};
      font-family: ${font};
    }
    /* An icon alone stands in a square-ish segment. */
    button.icon-only { padding: 0 ${px(d7.iconPadding)}; }
    button:hover { background: ${tint("transparent", 6)}; }
    button:active { background: ${tint("transparent", 12)}; }
    button[aria-checked="true"] { background: ${color(selected2.container)}; color: ${color(selected2.label)}; }
    button:focus-visible { ${focusRing} }
    button:disabled { opacity: .45; }
    button:disabled:not([aria-checked="true"]) { background: transparent; }
    ${segmentedButtonForced}
  `]
};
// designs/compact/values/area-checkbox.json
var area_checkbox_default = {
  sizes: {
    default: { height: 24, padding: 0, container: 16, outline: 1, radius: 4, icon: 16, gap: 8, fontSize: 14, lineHeight: 20, labelSize: 12, labelLineHeight: 16, labelGap: 4, supportSize: 12, supportLineHeight: 16, supportGap: 4, areaPadding: 10, areaPaddingBlock: 4, areaRadius: 8, areaOutline: 1, areaOutlineFocus: 2 }
  },
  variants: {
    unselected: { container: "surface", outline: "outline-strong" },
    selected: { container: "accent", icon: "on-accent" },
    error: { container: "error", icon: "surface", outline: "error" }
  },
  colors: { label: "on-surface", text: "on-surface", supporting: "on-surface-muted", container: "surface", areaOutline: "outline-strong", hover: "on-surface-muted", focus: "accent" },
  minTouchTarget: 24,
  anatomy: [
    { name: "Area", part: "area", side: "left", ring: true },
    { name: "Checkbox", part: "container", side: "left", ring: true },
    { name: "Label text", part: "text", side: "right" },
    { name: "Group label", part: "label", side: "top" },
    { name: "Supporting text (optional)", part: "support", side: "bottom" }
  ],
  measurements: [
    { name: "Checkbox", size: "container", from: "container.left", to: "container.right", side: "top" },
    { name: "Gap to label text", size: "gap", from: "container.right", to: "text.left", side: "top", zone: true, across: "option" },
    { name: "Target size, height", size: "minTouchTarget", from: "option.top", to: "option.bottom", side: "left" },
    { name: "Group label line height", size: "labelLineHeight", from: "label.top", to: "label.bottom", side: "right" },
    { name: "Gap to group label", size: "labelGap", from: "label.bottom", to: "option.top", side: "left", zone: true, across: "label" },
    { name: "Label text line height", size: "lineHeight", from: "text.top", to: "text.bottom", side: "right" },
    { name: "Supporting text line height", size: "supportLineHeight", from: "support.content.top", to: "support.content.bottom", side: "right" },
    { name: "Corner radius", size: "radius", part: "container", style: "border-top-left-radius" },
    { name: "Label text font size", size: "fontSize", part: "text", style: "font-size" },
    { name: "Group label font size", size: "labelSize", part: "label", style: "font-size" },
    { name: "Area, left padding", size: "areaPadding", from: "area.left", to: "container.left", side: "bottom", zone: true },
    { name: "Area, corner radius", size: "areaRadius", part: "area", style: "border-top-left-radius" }
  ],
  states: {
    enabled: "The checkboxes in an area: filled or outlined, like the field of a text field",
    hovered: "Checkbox 6 % darker. The area: stronger outline",
    focused: "Focus ring of 2 px in accent, for keyboard focus only. The area: outline of 2 px in accent",
    pressed: "Checkbox 12 % darker",
    error: "Checkboxes and message in the error color",
    disabled: "The whole component at 45 % opacity, also a single checkbox"
  }
};

// components/values/area-checkbox/frame.ts
var areaCheckboxFrame = (d) => i`
  :host { display: inline-block; vertical-align: top; }
  [part="group"] { display: flex; flex-direction: column; align-items: stretch; }
  [part="area"] { display: flex; flex-direction: column; align-items: start; }
  [part="label"] { font-size: ${px(d.labelSize)}; line-height: ${px(d.labelLineHeight)}; cursor: default; }
  [part="label"]:empty { display: none; }
  [part="option"] {
    display: flex; align-items: center; gap: ${px(d.gap)}; min-height: ${px(d.height)}; margin: 0; padding: ${px((d.height - d.lineHeight) / 2)} 0; border: 0;
    background: transparent; outline: none; cursor: pointer; text-align: left;
    font: inherit; font-size: ${px(d.fontSize)}; line-height: ${px(d.lineHeight)}; -webkit-tap-highlight-color: transparent;
  }
  [part="mark"] { display: none; }
  [part="container"] { position: relative; flex: none; box-sizing: border-box; width: ${px(d.container)}; height: ${px(d.container)}; border-radius: ${px(d.radius)}; }
  [part="icon"] { position: absolute; width: ${px(d.icon)}; height: ${px(d.icon)}; visibility: hidden; }
  [aria-checked="true"] [part="icon"] { visibility: visible; }
  [part="support"] { font-size: ${px(d.supportSize)}; line-height: ${px(d.supportLineHeight)}; }
  [part="support"].empty { display: none; }
  [part="option"]:disabled { cursor: default; }
`;
var areaCheckboxHeadless = [labelSupportHeadless, boxHeadless('[aria-checked="true"]'), i`
  :host { display: inline-block; vertical-align: top; }
  [part="group"] { display: flex; flex-direction: column; }
  [part="area"] { display: flex; flex-direction: column; gap: 4px; }
  [part="option"] { display: inline-flex; align-items: center; gap: 8px; min-height: 24px; margin: 0; padding: 0; border: 0; background: none; color: inherit; font: inherit; text-align: start; cursor: pointer; }
  [part="option"]:disabled { color: GrayText; cursor: default; }
  [part="option"]:focus-visible { outline: 2px solid Highlight; outline-offset: 2px; }
  [part="state"], [part="icon"] { display: none; }
  .error [part="container"] { border-style: double; border-width: 3px; }
`];
var areaCheckboxForced = (box) => i`
  @media (forced-colors: active) {
    ${optionAreaForced(box)}
    ${boxForced('[aria-checked="true"]', ['[part="option"]:disabled', ":host([disabled])"], ['[part="option"][aria-checked="true"]:disabled', ':host([disabled]) [aria-checked="true"]'])}
    [part="state"] { display: none; }
  }
`;

// designs/compact/values/area-checkbox.ts
var d8 = area_checkbox_default.sizes.default;
var { unselected: unselected3, selected: selected3, error: error3 } = area_checkbox_default.variants;
var c4 = area_checkbox_default.colors;
var areaCheckbox = {
  styles: [areaCheckboxFrame(d8), i`
    :host { font-family: ${font}; }
    /* The checkboxes are in an area like the field of the other areas, the label above it. */
    [part="area"] {
      --line: ${color(c4.areaOutline)}; --width: ${px(d8.areaOutline)};
      padding: ${px(d8.areaPaddingBlock)} ${px(d8.areaPadding)}; border-radius: ${px(d8.areaRadius)};
      background: ${color(c4.container)}; box-shadow: inset 0 0 0 var(--width) var(--line);
    }
    [part="area"]:hover { --line: ${color(c4.hover)}; }
    [part="area"]:focus-within { --line: ${color(c4.focus)}; --width: ${px(d8.areaOutlineFocus)}; }
    .error [part="area"] { --line: ${color(error3.outline)}; }
    [part="label"] { margin-bottom: ${px(d8.labelGap)}; font-weight: 500; color: ${color(c4.label)}; }

    [part="option"] { color: ${color(c4.text)}; }
    [part="state"] { display: none; }
    [part="container"] {
      background: ${color(unselected3.container)}; box-shadow: inset 0 0 0 ${px(d8.outline)} ${color(unselected3.outline)};
    }
    [part="icon"] { inset: 0; fill: none; color: ${color(selected3.icon)}; stroke: currentColor; stroke-width: 2; }
    [aria-checked="true"] [part="container"] { background: ${color(selected3.container)}; box-shadow: none; }
    .error [part="container"] { box-shadow: inset 0 0 0 ${px(d8.outline)} ${color(error3.outline)}; }
    .error [aria-checked="true"] [part="container"] { background: ${color(error3.container)}; }
    .error [part="icon"] { color: ${color(error3.icon)}; }
    [part="option"]:hover [part="container"] { filter: brightness(.94); }
    [part="option"]:active [part="container"] { filter: brightness(.88); }
    [part="option"]:focus-visible [part="container"] { ${focusRing} }

    [part="support"] { padding-top: ${px(d8.supportGap)}; color: ${color(c4.supporting)}; }
    [part="support"].error { color: ${color(error3.outline)}; }
    [part="option"]:disabled { opacity: .45; }
    [part="option"]:disabled [part="container"] { filter: none; }
    :host([disabled]) { opacity: .45; }
    :host([disabled]) [part="option"] { opacity: 1; }
    ${areaCheckboxForced('[part="area"]')}
  `],
  icons: { check: w`<svg viewBox="0 0 16 16"><path d="M3.5 8.5l3 3 6-6.5"></path></svg>` }
};
// designs/compact/values/area-radio.json
var area_radio_default = {
  sizes: {
    default: { height: 24, padding: 0, container: 16, outline: 1, dot: 6, gap: 8, fontSize: 14, lineHeight: 20, labelSize: 12, labelLineHeight: 16, labelGap: 4, supportSize: 12, supportLineHeight: 16, supportGap: 4, areaPadding: 10, areaPaddingBlock: 4, areaRadius: 8, areaOutline: 1, areaOutlineFocus: 2 }
  },
  variants: {
    unselected: { container: "surface", outline: "outline-strong" },
    selected: { container: "accent", dot: "on-accent" },
    error: { container: "error", dot: "surface", outline: "error" }
  },
  colors: { label: "on-surface", text: "on-surface", supporting: "on-surface-muted", container: "surface", areaOutline: "outline-strong", hover: "on-surface-muted", focus: "accent" },
  minTouchTarget: 24,
  anatomy: [
    { name: "Area", part: "area", side: "left", ring: true },
    { name: "Radio button", part: "container", side: "left", ring: true },
    { name: "Label text", part: "text", side: "right" },
    { name: "Group label", part: "label", side: "top" },
    { name: "Supporting text (optional)", part: "support", side: "bottom" }
  ],
  measurements: [
    { name: "Radio button", size: "container", from: "container.left", to: "container.right", side: "top" },
    { name: "Dot", size: "dot", part: "dot", style: "width" },
    { name: "Gap to label text", size: "gap", from: "container.right", to: "text.left", side: "top", zone: true, across: "option" },
    { name: "Target size, height", size: "minTouchTarget", from: "option.top", to: "option.bottom", side: "left" },
    { name: "Group label line height", size: "labelLineHeight", from: "label.top", to: "label.bottom", side: "right" },
    { name: "Gap to group label", size: "labelGap", from: "label.bottom", to: "option.top", side: "left", zone: true, across: "label" },
    { name: "Label text line height", size: "lineHeight", from: "text.top", to: "text.bottom", side: "right" },
    { name: "Supporting text line height", size: "supportLineHeight", from: "support.content.top", to: "support.content.bottom", side: "right" },
    { name: "Outline", size: "outline", part: "container", style: "border-top-width" },
    { name: "Label text font size", size: "fontSize", part: "text", style: "font-size" },
    { name: "Group label font size", size: "labelSize", part: "label", style: "font-size" },
    { name: "Area, left padding", size: "areaPadding", from: "area.left", to: "container.left", side: "bottom", zone: true },
    { name: "Area, corner radius", size: "areaRadius", part: "area", style: "border-top-left-radius" }
  ],
  states: {
    enabled: "The radio buttons in an area: filled or outlined, like the field of a text field",
    hovered: "Radio button 6 % darker. The area: stronger outline",
    focused: "Focus ring of 2 px in accent, for keyboard focus only. The area: outline of 2 px in accent",
    pressed: "Radio button 12 % darker",
    error: "Radio buttons and message in the error color",
    disabled: "The whole component at 45 % opacity, also a single radio button"
  }
};

// components/values/area-radio/frame.ts
var areaRadioFrame = (d) => i`
  :host { display: inline-block; vertical-align: top; }
  [part="group"] { display: flex; flex-direction: column; align-items: stretch; }
  [part="area"] { display: flex; flex-direction: column; align-items: start; }
  [part="label"] { font-size: ${px(d.labelSize)}; line-height: ${px(d.labelLineHeight)}; cursor: default; }
  [part="label"]:empty { display: none; }
  [part="option"] {
    display: flex; align-items: center; gap: ${px(d.gap)}; min-height: ${px(d.height)}; margin: 0; padding: ${px((d.height - d.lineHeight) / 2)} 0; border: 0;
    background: transparent; outline: none; cursor: pointer; text-align: left;
    font: inherit; font-size: ${px(d.fontSize)}; line-height: ${px(d.lineHeight)}; -webkit-tap-highlight-color: transparent;
  }
  [part="container"] {
    flex: none; display: flex; align-items: center; justify-content: center; box-sizing: border-box;
    width: ${px(d.container)}; height: ${px(d.container)}; border-radius: 50%;
  }
  [part="dot"] { box-sizing: border-box; width: ${px(d.dot)}; height: ${px(d.dot)}; border-radius: 50%; visibility: hidden; }
  [aria-checked="true"] [part="dot"] { visibility: visible; }
  [part="support"] { font-size: ${px(d.supportSize)}; line-height: ${px(d.supportLineHeight)}; }
  [part="support"].empty { display: none; }
  [part="option"]:disabled { cursor: default; }
`;
var areaRadioHeadless = [labelSupportHeadless, i`
  :host { display: inline-block; vertical-align: top; }
  [part="group"] { display: flex; flex-direction: column; }
  [part="area"] { display: flex; flex-direction: column; gap: 4px; }
  [part="option"] { display: inline-flex; align-items: center; gap: 8px; min-height: 24px; margin: 0; padding: 0; border: 0; background: none; color: inherit; font: inherit; text-align: start; cursor: pointer; }
  [part="option"]:disabled { color: GrayText; cursor: default; }
  [part="option"]:focus-visible { outline: 2px solid Highlight; outline-offset: 2px; }
  [part="container"] { position: relative; flex: none; box-sizing: border-box; width: 18px; height: 18px; margin: 3px; border: 2px solid currentColor; border-radius: 50%; }
  [part="dot"] { position: absolute; inset: 3px; border-radius: 50%; }
  [aria-checked="true"] [part="dot"] { background: currentColor; }
  [part="state"] { display: none; }
  .error [part="container"] { border-style: double; border-width: 3px; }
`];
var areaRadioForced = (box) => i`
  @media (forced-colors: active) {
    ${optionAreaForced(box)}
    [part="container"] { filter: none !important; }
    [part="option"]:focus-visible [part="container"] { outline: none !important; }
    :is([part="container"], [part="dot"]) { border-color: CanvasText !important; }
    [aria-checked="true"] :is([part="container"], [part="dot"]) { border-color: Highlight !important; }
    [part="option"]:disabled :is([part="container"], [part="dot"]), :host([disabled]) :is([part="container"], [part="dot"]) {
      border-color: GrayText !important;
    }
  }
`;

// designs/compact/values/area-radio.ts
var d9 = area_radio_default.sizes.default;
var { unselected: unselected4, selected: selected4, error: error4 } = area_radio_default.variants;
var c5 = area_radio_default.colors;
var areaRadio = {
  styles: [areaRadioFrame(d9), i`
    :host { font-family: ${font}; }
    /* The radio buttons are in an area like the field of the other areas, the label above it. */
    [part="area"] {
      --line: ${color(c5.areaOutline)}; --width: ${px(d9.areaOutline)};
      padding: ${px(d9.areaPaddingBlock)} ${px(d9.areaPadding)}; border-radius: ${px(d9.areaRadius)};
      background: ${color(c5.container)}; box-shadow: inset 0 0 0 var(--width) var(--line);
    }
    [part="area"]:hover { --line: ${color(c5.hover)}; }
    [part="area"]:focus-within { --line: ${color(c5.focus)}; --width: ${px(d9.areaOutlineFocus)}; }
    .error [part="area"] { --line: ${color(error4.outline)}; }
    [part="label"] { margin-bottom: ${px(d9.labelGap)}; font-weight: 500; color: ${color(c5.label)}; }

    [part="option"] { color: ${color(c5.text)}; }
    [part="state"] { display: none; }
    [part="container"] { border: ${px(d9.outline)} solid ${color(unselected4.outline)}; background: ${color(unselected4.container)}; }
    /* Drawn as a border: backgrounds are not shown in forced colors mode. */
    [part="dot"] { border: ${px(d9.dot / 2)} solid ${color(selected4.dot)}; }
    [aria-checked="true"] [part="container"] { background: ${color(selected4.container)}; border-color: ${color(selected4.container)}; }
    .error [part="container"] { border-color: ${color(error4.outline)}; }
    .error [aria-checked="true"] [part="container"] { background: ${color(error4.container)}; }
    .error [part="dot"] { border-color: ${color(error4.dot)}; }
    [part="option"]:hover [part="container"] { filter: brightness(.94); }
    [part="option"]:active [part="container"] { filter: brightness(.88); }
    [part="option"]:focus-visible [part="container"] { ${focusRing} }

    [part="support"] { padding-top: ${px(d9.supportGap)}; color: ${color(c5.supporting)}; }
    [part="support"].error { color: ${color(error4.outline)}; }
    [part="option"]:disabled { opacity: .45; }
    [part="option"]:disabled [part="container"] { filter: none; }
    :host([disabled]) { opacity: .45; }
    :host([disabled]) [part="option"] { opacity: 1; }
    ${areaRadioForced('[part="area"]')}
  `]
};
// designs/compact/values/slider.json
var slider_default = {
  sizes: { default: { height: 24, track: 4, handle: 16, handleWidth: 16, gap: 0, valueHeight: 24, valuePadding: 8, valueGap: 4, fontSize: 12 } },
  variants: {
    slider: { active: "accent", inactive: "track", handle: "accent", value: "on-surface", valueText: "surface" }
  },
  minTouchTarget: 24,
  anatomy: [
    { name: "Active track", part: "active", side: "bottom", at: 0.3 },
    { name: "Handle", part: "handle", side: "top", variants: ["slider"] },
    { name: "Inactive track", part: "track", side: "bottom", at: 0.6 },
    { name: "Value", part: "value", side: "top", variants: ["with value"] }
  ],
  measurements: [
    { name: "Track height", size: "track", from: "track.top", to: "track.bottom", side: "right" },
    { name: "Handle height", size: "handle", from: "handle.top", to: "handle.bottom", side: "left" },
    { name: "Handle width", size: "handleWidth", from: "handle.left", to: "handle.right", side: "bottom" },
    { name: "Target height", size: "height", from: "slider.top", to: "slider.bottom", side: "left" },
    { name: "Value, height", size: "valueHeight", from: "value.top", to: "value.bottom", side: "right", variants: ["with value"] },
    { name: "Gap to value", size: "valueGap", from: "value.bottom", to: "handle.top", side: "right", zone: true, across: "value", variants: ["with value"] },
    { name: "Value, font size", size: "fontSize", part: "value", style: "font-size", variants: ["with value"] }
  ],
  states: {
    enabled: "Default appearance",
    focused: "Focus ring of 2 px in accent on the handle, for keyboard focus only, and the value above it",
    pressed: "The value appears above the handle",
    disabled: "The whole component at 45 % opacity"
  }
};

// components/values/slider/frame.ts
var sliderFrame = (d) => i`
  :host { display: inline-block; width: 260px; max-width: 100%; vertical-align: middle; }
  [part="slider"] { --x: calc(var(--at) * (100% - ${px(d.handleWidth)})); position: relative; height: ${px(d.height)}; }
  [part="active"], [part="track"], [part="handle"] { position: absolute; top: 50%; transform: translateY(-50%); }
  [part="active"], [part="track"] { height: ${px(d.track)}; border-radius: ${px(d.track / 2)}; }
  [part="active"] { left: 0; width: max(0px, var(--x) - ${px(d.gap)}); }
  [part="track"] { left: calc(var(--x) + ${px(d.handleWidth + d.gap)}); right: 0; }
  [part="handle"] { left: var(--x); width: ${px(d.handleWidth)}; height: ${px(d.handle)}; border-radius: ${px(d.handleWidth / 2)}; }
  [part="value"] {
    display: none; position: absolute; z-index: 1; left: calc(var(--x) + ${px(d.handleWidth / 2)}); bottom: calc(50% + ${px(d.handle / 2 + d.valueGap)}); transform: translateX(-50%);
    box-sizing: border-box; height: ${px(d.valueHeight)}; padding: 0 ${px(d.valuePadding)}; border-radius: ${px(d.valueHeight / 2)};
    font-size: ${px(d.fontSize)}; line-height: ${px(d.valueHeight)}; font-weight: 500; font-variant-numeric: tabular-nums; white-space: pre; pointer-events: none;
  }
  :is([part="input"]:active, [part="input"]:focus-visible) ~ [part="value"] { display: block; }

  /*
   * Above everything else, invisible. Its handle is as wide as the drawn one, so that both are
   * always in the same place.
   */
  [part="input"] { appearance: none; position: absolute; z-index: 1; inset: 0; width: 100%; height: 100%; margin: 0; opacity: 0; cursor: pointer; }
  ${r(["-webkit-slider-thumb", "-moz-range-thumb"].map((thumb) => `[part="input"]::${thumb} { appearance: none; box-sizing: border-box; width: ${d.handleWidth}px; height: ${d.height}px; border: 0; border-radius: 0; }`).join(`
`))}
  :host([disabled]) [part="input"] { cursor: default; }
  @media (forced-colors: active) {
    [part="active"] { background: Highlight !important; }
    [part="track"] { box-sizing: border-box; border: 1px solid CanvasText; }
    [part="handle"] { background: CanvasText !important; }
    [part="value"] { outline: 1px solid CanvasText; }
    /* Disabled: the system color for it, as the colors of the design are replaced there. */
    :host([disabled]) :is([part="active"], [part="handle"]) { background: GrayText !important; }
    :host([disabled]) [part="track"] { border-color: GrayText; }
  }
`;
var headlessSliderSize = { height: 24, track: 4, handle: 20, handleWidth: 4, gap: 4, valueHeight: 24, valuePadding: 8, valueGap: 4, fontSize: 12 };
var sliderColorsHeadless = i`
  [part~="active"], [part~="handle"] { background: currentColor; }
  [part~="track"] { box-sizing: border-box; border: 1px solid currentColor; }
  [part~="value"] { background: Canvas; color: CanvasText; outline: 1px solid CanvasText; font-family: inherit; }
  [part="input"]:focus-visible ~ [part="handle"],
  [part~="input"][part~="start"]:focus-visible ~ [part~="handle"][part~="start"],
  [part~="input"][part~="end"]:focus-visible ~ [part~="handle"][part~="end"] { outline: 2px solid Highlight; outline-offset: 2px; }
  :host([disabled]) { color: GrayText; }
`;
var sliderHeadless = [sliderFrame(headlessSliderSize), sliderColorsHeadless];

// designs/compact/values/slider.ts
var d10 = slider_default.sizes.default;
var { slider: look2 } = slider_default.variants;
var slider = {
  styles: [sliderFrame(d10), i`
    :host { width: 220px; font-family: ${font}; }
    [part="active"] { background: ${color(look2.active)}; border-top-right-radius: 0; border-bottom-right-radius: 0; }
    [part="track"] { background: ${color(look2.inactive)}; border-top-left-radius: 0; border-bottom-left-radius: 0; }
    [part="handle"] { background: ${color(look2.handle)}; }
    [part="input"]:focus-visible ~ [part="handle"] { ${focusRing} }
    [part="value"] { border-radius: ${px(6)}; background: ${color(look2.value)}; color: ${color(look2.valueText)}; }
    :host([disabled]) { opacity: .45; }
  `]
};
// designs/compact/values/range-slider.json
var range_slider_default = {
  sizes: { default: { height: 24, track: 4, handle: 16, handleWidth: 16, gap: 0, valueHeight: 24, valuePadding: 8, valueGap: 4, fontSize: 12 } },
  variants: {
    slider: { active: "accent", inactive: "track", handle: "accent", value: "on-surface", valueText: "surface" }
  },
  minTouchTarget: 24,
  anatomy: [
    { name: "Inactive track", part: "track", side: "bottom", at: 0.5 },
    { name: "Handle", part: "handle", side: "top", variants: ["slider"] },
    { name: "Active track", part: "active", side: "bottom", at: 0.5 },
    { name: "Value", part: "value", side: "top", variants: ["with value"] }
  ],
  measurements: [
    { name: "Track height", size: "track", from: "active.top", to: "active.bottom", side: "right" },
    { name: "Handle height", size: "handle", from: "handle.top", to: "handle.bottom", side: "left" },
    { name: "Handle width", size: "handleWidth", from: "handle.left", to: "handle.right", side: "bottom" },
    { name: "Target height", size: "height", from: "slider.top", to: "slider.bottom", side: "left" },
    { name: "Value, height", size: "valueHeight", from: "value.top", to: "value.bottom", side: "right", variants: ["with value"] },
    { name: "Gap to value", size: "valueGap", from: "value.bottom", to: "handle.top", side: "right", zone: true, across: "value", variants: ["with value"] },
    { name: "Value, font size", size: "fontSize", part: "value", style: "font-size", variants: ["with value"] }
  ],
  states: {
    enabled: "Default appearance",
    focused: "Focus ring of 2 px in accent on the handle, for keyboard focus only, and its value above it",
    pressed: "The value appears above the handle",
    disabled: "The whole component at 45 % opacity"
  }
};

// components/values/range-slider/frame.ts
var rangeSliderFrame = (d) => i`
  :host { display: inline-block; width: 260px; max-width: 100%; vertical-align: middle; }
  [part="slider"] {
    --a: calc(var(--from) * (100% - ${px(d.handleWidth)})); --b: calc(var(--to) * (100% - ${px(d.handleWidth)}));
    position: relative; height: ${px(d.height)}; cursor: pointer;
  }
  [part~="track"], [part="active"], [part~="handle"] { position: absolute; top: 50%; transform: translateY(-50%); }
  [part~="track"], [part="active"] { height: ${px(d.track)}; border-radius: ${px(d.track / 2)}; }
  [part~="track"][part~="start"] { left: 0; width: max(0px, var(--a) - ${px(d.gap)}); }
  [part="active"] { left: calc(var(--a) + ${px(d.handleWidth + d.gap)}); width: max(0px, var(--b) - var(--a) - ${px(d.handleWidth + 2 * d.gap)}); }
  [part~="track"][part~="end"] { left: calc(var(--b) + ${px(d.handleWidth + d.gap)}); right: 0; }
  [part~="handle"] { width: ${px(d.handleWidth)}; height: ${px(d.handle)}; border-radius: ${px(d.handleWidth / 2)}; }
  [part~="handle"][part~="start"] { left: var(--a); }
  [part~="handle"][part~="end"] { left: var(--b); }
  [part~="value"] {
    display: none; position: absolute; z-index: 2; bottom: calc(50% + ${px(d.handle / 2 + d.valueGap)}); transform: translateX(-50%);
    box-sizing: border-box; height: ${px(d.valueHeight)}; padding: 0 ${px(d.valuePadding)}; border-radius: ${px(d.valueHeight / 2)};
    font-size: ${px(d.fontSize)}; line-height: ${px(d.valueHeight)}; font-weight: 500; font-variant-numeric: tabular-nums; white-space: pre; pointer-events: none;
  }
  [part~="value"][part~="start"] { left: calc(var(--a) + ${px(d.handleWidth / 2)}); }
  [part~="value"][part~="end"] { left: calc(var(--b) + ${px(d.handleWidth / 2)}); }
  [part~="input"][part~="start"]:is(:active, :focus-visible) ~ [part~="value"][part~="start"],
  [part~="input"][part~="end"]:is(:active, :focus-visible) ~ [part~="value"][part~="end"] { display: block; }

  /*
   * Above everything else, invisible, one above the other. Only their handles take the pointer, a
   * press beside them goes to the track. Each handle is as wide as the drawn one, so that both are
   * always in the same place.
   */
  [part~="input"] { appearance: none; position: absolute; z-index: 1; inset: 0; width: 100%; height: 100%; margin: 0; opacity: 0; pointer-events: none; }
  [part~="input"].top { z-index: 2; }
  ${r(["-webkit-slider-thumb", "-moz-range-thumb"].map((thumb) => `[part~="input"]::${thumb} { appearance: none; box-sizing: border-box; width: ${d.handleWidth}px; height: ${d.height}px; border: 0; border-radius: 0; pointer-events: auto; cursor: pointer; }`).join(`
`))}
  :host([disabled]) [part="slider"] { cursor: default; pointer-events: none; }
  @media (forced-colors: active) {
    [part="active"] { background: Highlight !important; }
    [part~="track"] { box-sizing: border-box; border: 1px solid CanvasText; }
    [part~="handle"] { background: CanvasText !important; }
    [part~="value"] { outline: 1px solid CanvasText; }
    /* Disabled: the system color for it, as the colors of the design are replaced there. */
    :host([disabled]) :is([part="active"], [part~="handle"]) { background: GrayText !important; }
    :host([disabled]) [part~="track"] { border-color: GrayText; }
  }
`;
var rangeSliderHeadless = [rangeSliderFrame(headlessSliderSize), sliderColorsHeadless];

// designs/compact/values/range-slider.ts
var d11 = range_slider_default.sizes.default;
var { slider: slider2 } = range_slider_default.variants;
var rangeSlider = {
  styles: [rangeSliderFrame(d11), i`
    :host { width: 220px; font-family: ${font}; }
    [part="active"] { background: ${color(slider2.active)}; border-radius: 0; }
    [part~="track"] { background: ${color(slider2.inactive)}; }
    [part~="track"][part~="start"] { border-top-right-radius: 0; border-bottom-right-radius: 0; }
    [part~="track"][part~="end"] { border-top-left-radius: 0; border-bottom-left-radius: 0; }
    [part~="handle"] { background: ${color(slider2.handle)}; }
    [part~="input"][part~="start"]:focus-visible ~ [part~="handle"][part~="start"],
    [part~="input"][part~="end"]:focus-visible ~ [part~="handle"][part~="end"] { ${focusRing} }
    [part~="value"] { border-radius: ${px(6)}; background: ${color(slider2.value)}; color: ${color(slider2.valueText)}; }
    :host([disabled]) { opacity: .45; }
  `]
};
// designs/compact/values/progress.json
var progress_default = {
  sizes: { default: { thickness: 4, gap: 0, diameter: 20, circleThickness: 2 } },
  variants: {
    linear: { active: "accent", track: "fill" },
    circular: { active: "accent", track: "fill" }
  },
  anatomy: [
    { name: "Active indicator", part: "active", side: "left", ring: true, variants: ["linear"] },
    { name: "Track", part: "track", side: "right", ring: true, variants: ["linear"] },
    { name: "Circle: active indicator and track", part: "circle", side: "left", ring: true, variants: ["circular"] }
  ],
  measurements: [
    { name: "Thickness", size: "thickness", from: "active.top", to: "active.bottom", side: "left", variants: ["linear"] },
    { name: "Diameter", size: "diameter", from: "circle.left", to: "circle.right", side: "top", variants: ["circular"] },
    { name: "Thickness of the circle", size: "circleThickness", part: "active", style: "stroke-width", variants: ["circular"] }
  ],
  states: {
    enabled: "Default appearance. Without a value, the active indicator moves. With reduced motion it fades in and out instead"
  }
};

// components/values/progress/frame.ts
var progressFrame = (d) => i`
  :host {
    display: block; min-width: 40px;
    --h5-progress-diameter: ${d.diameter}; --h5-progress-circle-thickness: ${d.circleThickness}; --h5-progress-gap: ${d.gap};
  }
  :host([variant="circular"]) { display: inline-block; min-width: 0; vertical-align: middle; }
  [part="bar"] { position: relative; display: flex; gap: ${px(d.gap)}; height: ${px(d.thickness)}; border-radius: ${px(d.thickness / 2)}; overflow: hidden; }
  [part="active"], [part="track"] { flex: 0 1 0; min-width: 0; border-radius: ${px(d.thickness / 2)}; }
  .empty [part="active"], .complete [part="track"] { display: none; }
  [part="circle"] {
    display: block; width: calc(var(--h5-progress-diameter) * 1px); height: calc(var(--h5-progress-diameter) * 1px); transform: rotate(-90deg);
  }
  @media (prefers-reduced-motion: no-preference) {
    [part="bar"]:not(.indeterminate) > * { transition: flex-grow .2s; }
    circle { transition: stroke-dasharray .2s, stroke-dashoffset .2s; }
  }

  /* Without a value: a part of the line moves over the whole track. */
  .indeterminate [part="track"] { position: absolute; inset: 0; }
  .indeterminate > div[part="active"] { position: relative; z-index: 1; flex: none; width: 40%; animation: slide 1.6s ease-in-out infinite; }
  svg.indeterminate { animation: turn 1.2s linear infinite; }
  @keyframes slide { from { translate: -100%; } to { translate: 250%; } }
  @keyframes turn { to { transform: rotate(270deg); } }
  @keyframes fade { 50% { opacity: .3; } }
  @media (prefers-reduced-motion: reduce) {
    .indeterminate > div[part="active"] { width: 100%; animation: fade 2s ease-in-out infinite; }
    svg.indeterminate { animation: none; }
    svg.indeterminate [part="active"] { animation: fade 2s ease-in-out infinite; }
  }
  @media (forced-colors: active) {
    [part="bar"] { outline: 1px solid CanvasText; outline-offset: -1px; }
    div[part="active"] { background: Highlight !important; }
    circle[part="active"] { stroke: Highlight !important; }
  }
`;
var headlessProgressSize = { thickness: 4, gap: 4, diameter: 40, circleThickness: 4 };
var progressHeadless = [progressFrame(headlessProgressSize), i`
  div[part="active"] { background: currentColor; }
  div[part="track"] { box-sizing: border-box; border: 1px solid currentColor; }
  circle[part="active"] { stroke: currentColor; }
  circle[part="track"] { stroke: currentColor; stroke-opacity: .3; }
`];

// designs/compact/values/progress.ts
var d12 = progress_default.sizes.default;
var { linear, circular } = progress_default.variants;
var progress = {
  styles: [progressFrame(d12), i`
    /* Without a gap, the track goes on below the round end of the active indicator. */
    [part="bar"] { background: ${color(linear.track)}; }
    div[part="active"] { background: ${color(linear.active)}; }
    circle[part="active"] { stroke: ${color(circular.active)}; }
    circle[part="track"] { stroke: ${color(circular.track)}; }
  `]
};
// designs/compact/values/field-text.json
var field_text_default = {
  sizes: { default: { height: 32, padding: 10, radius: 8, outline: 1, outlineFocus: 2, fontSize: 14, lineHeight: 20, labelSize: 12, labelLineHeight: 16, labelGap: 4, supportSize: 12, supportLineHeight: 16, supportGap: 4, icon: 16, iconGap: 8, affixGap: 2, iconTarget: 24 } },
  variants: {
    outlined: { container: "surface", outline: "outline-strong" }
  },
  colors: { input: "on-surface", label: "on-surface", supporting: "on-surface-muted", icon: "on-surface-muted", affix: "on-surface-muted", hover: "on-surface-muted", focus: "accent", error: "error" },
  anatomy: [
    { name: "Container", part: "field", side: "left", ring: true },
    { name: "Label text", part: "label", side: "top" },
    { name: "Input text", part: "input", side: "bottom", at: 0.62 },
    { name: "Supporting text", part: "support", side: "right", variants: ["outlined", "with icons"] },
    { name: "Leading icon (optional)", part: "leading", side: "bottom" },
    { name: "Clear button, with a value and not required", part: "clear", side: "top" },
    { name: "Prefix (optional)", part: "prefix", side: "bottom" },
    { name: "Suffix (optional)", part: "suffix", side: "top" },
    { name: "Character counter (optional)", part: "counter", side: "right" }
  ],
  measurements: [
    { name: "Left padding", size: "padding", from: "field.left", to: "leading|prefix|input.content.left", side: "top", zone: true },
    { name: "Leading icon", size: "icon", from: "leading.left", to: "leading.right", side: "top" },
    { name: "Gap to leading icon", size: "iconGap", from: "leading.right", to: "prefix|input.content.left", side: "top", zone: true },
    { name: "Gap to prefix", size: "affixGap", from: "prefix.content.right", to: "input.content.left", side: "top", zone: true },
    { name: "Gap to suffix", size: "affixGap", from: "input.content.right", to: "suffix.content.left", side: "top", zone: true },
    { name: "Gap to trailing icon", size: "iconGap", from: "suffix|input.content.right", to: "trailing.left", side: "top", zone: true },
    { name: "Trailing icon", size: "icon", from: "trailing.left", to: "trailing.right", side: "top" },
    { name: "Right padding", size: "padding", from: "trailing|suffix|input.content.right", to: "field.right", side: "top", zone: true },
    { name: "Height", size: "height", from: "field.top", to: "field.bottom", side: "left" },
    { name: "Label line height", size: "labelLineHeight", from: "label.top", to: "label.bottom", side: "left" },
    { name: "Gap to label", size: "labelGap", from: "label.bottom", to: "field.top", side: "right", zone: true },
    { name: "Supporting text line height", size: "supportLineHeight", from: "support.content.top", to: "support.content.bottom", side: "left" },
    { name: "Gap to supporting text", size: "supportGap", from: "field.bottom", to: "support.content.top", side: "right", zone: true, across: "support" },
    { name: "Corner radius", size: "radius", part: "field", style: "border-top-left-radius" },
    { name: "Input font size", size: "fontSize", part: "input", style: "font-size" },
    { name: "Input line height", size: "lineHeight", part: "input", style: "line-height" },
    { name: "Label font size", size: "labelSize", part: "label", style: "font-size" },
    { name: "Prefix font size", size: "fontSize", part: "prefix", style: "font-size" },
    { name: "Suffix font size", size: "fontSize", part: "suffix", style: "font-size" },
    { name: "Supporting text font size", size: "supportSize", part: "support", style: "font-size" },
    { name: "Character counter font size", size: "supportSize", part: "counter", style: "font-size" }
  ],
  states: {
    enabled: "Default appearance. The label always stands above the field",
    hovered: "Stronger outline",
    focused: "Outline of 2 px in accent",
    error: "Outline, message and character counter in the error color",
    disabled: "The whole component at 45 % opacity"
  }
};

// components/shared/pickers/option-list/frame.ts
var optionListFrame = (d, fieldHeight) => i`
  [part="menu"] { min-width: anchor-size(width); max-height: min(${px(d.maxHeight)}, 50dvh - ${px(fieldHeight / 2 + 4)}); }
  [part="text"] { flex: 1 1 auto; min-width: 0; overflow: hidden; text-overflow: ellipsis; }
`;
var completionListHeadless = i`
  [part="menu"].completions [part="option"][aria-selected="true"]::after { visibility: hidden; }
`;
var optionListForced = i`
  @media (forced-colors: active) {
    [part="option"][aria-selected="true"] { outline: 2px solid Highlight; outline-offset: -2px; }
    [part="option"].active { outline: 2px solid CanvasText; outline-offset: -2px; }
    [part="option"][aria-disabled="true"] { color: GrayText !important; opacity: 1 !important; }
    [part="option"].active[aria-selected="true"] { outline: 6px double Highlight; outline-offset: -6px; }
    [part="menu"].completions [part="option"].active { outline: 2px solid CanvasText; outline-offset: -2px; }
  }
`;
var optionListHeadless = i`
  [part="field"] { anchor-name: --field; }
  [part="menu"] {
    ${dropdown} min-width: anchor-size(width); max-height: min(320px, 50dvh - 24px); padding: 4px 0;
    border: 1px solid CanvasText; background: Canvas; color: CanvasText;
  }
  [part="option"], [part="group"] { display: flex; align-items: center; gap: 8px; box-sizing: border-box; min-height: 24px; padding: 2px 8px; }
  [part="option"] { cursor: pointer; }
  [part="group"] { font-weight: bold; }
  [part="text"] { flex: 1 1 auto; min-width: 0; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  [part="option"]::after {
    content: ""; flex: none; box-sizing: border-box; width: 6px; height: 11px; margin: -3px 3px 0 0;
    border: solid; border-width: 0 2px 2px 0; transform: rotate(45deg); visibility: hidden;
  }
  [part="option"][aria-selected="true"]::after { visibility: visible; }
  [part="option"].active { outline: 2px solid Highlight; outline-offset: -2px; }
  [part="option"][aria-disabled="true"] { color: GrayText; cursor: default; }
`;

// components/values/field-text/frame.ts
var fieldTextFrame = (d) => i`
  [part="field"] { anchor-name: --field; }
  .affix { flex: none; white-space: pre; cursor: text; font-size: ${px(d.fontSize)}; line-height: ${px(d.lineHeight)}; }
  .below { display: flex; }
  [part="support"] { flex: 1; min-width: 0; }
  [part="counter"] { flex: none; }
`;
var fieldTextHeadless = [tooltipHeadless, fieldHeadless, optionListHeadless, completionListHeadless];

// designs/compact/icons.ts
var icon = (path) => w`<path d=${path}></path>`;
var icons = {
  arrowDown: icon("M7 10l5 5 5-5z"),
  arrowUp: icon("M7 14l5-5 5 5z"),
  previous: icon("M15.4 7.4 14 6l-6 6 6 6 1.4-1.4-4.6-4.6z"),
  next: icon("M8.6 16.6 10 18l6-6-6-6-1.4 1.4 4.6 4.6z"),
  more: icon("M6 10a2 2 0 1 0 0 4 2 2 0 0 0 0-4zm12 0a2 2 0 1 0 0 4 2 2 0 0 0 0-4zm-6 0a2 2 0 1 0 0 4 2 2 0 0 0 0-4z"),
  chevronDown: icon("M16.6 8.6 12 13.2 7.4 8.6 6 10l6 6 6-6z"),
  check: icon("M9 16.2 4.8 12l-1.4 1.4L9 19 21 7l-1.4-1.4z"),
  close: icon("M19 6.4 17.6 5 12 10.6 6.4 5 5 6.4l5.6 5.6L5 17.6 6.4 19l5.6-5.6 5.6 5.6 1.4-1.4-5.6-5.6z"),
  calendar: icon("M19 4h-1V2h-2v2H8V2H6v2H5a2 2 0 0 0-2 2v14a2 2 0 0 0 2 2h14a2 2 0 0 0 2-2V6a2 2 0 0 0-2-2zm0 16H5V10h14v10zm0-12H5V6h14v2z"),
  clock: icon("M12 2a10 10 0 1 0 0 20 10 10 0 0 0 0-20zm0 18a8 8 0 1 1 0-16 8 8 0 0 1 0 16zm.5-13H11v6l5.2 3.2.8-1.3-4.5-2.7V7z"),
  keyboard: icon("M20 5H4a2 2 0 0 0-2 2v10a2 2 0 0 0 2 2h16a2 2 0 0 0 2-2V7a2 2 0 0 0-2-2zm0 12H4V7h16v10zm-9-9h2v2h-2zm0 3h2v2h-2zM8 8h2v2H8zm0 3h2v2H8zm-3 0h2v2H5zm0-3h2v2H5zm3 6h8v2H8zm6-3h2v2h-2zm0-3h2v2h-2zm3 3h2v2h-2zm0-3h2v2h-2z"),
  upload: icon("M11 16V7.85l-2.6 2.6L7 9l5-5 5 5-1.4 1.45-2.6-2.6V16zm-7 4v-5h2v3h12v-3h2v5z"),
  file: icon("M14 2H6a2 2 0 0 0-2 2v16a2 2 0 0 0 2 2h12a2 2 0 0 0 2-2V8zM6 20V4h7v5h5v11z"),
  attach: icon("M16.5 6v11.5a4 4 0 0 1-8 0V5a2.5 2.5 0 0 1 5 0v10.5a1 1 0 0 1-2 0V6H10v9.5a2.5 2.5 0 0 0 5 0V5a4 4 0 0 0-8 0v12.5a5.5 5.5 0 0 0 11 0V6z"),
  image: icon("M5 21q-.825 0-1.412-.587T3 19V5q0-.825.588-1.412T5 3h14q.825 0 1.413.588T21 5v14q0 .825-.587 1.413T19 21zm0-2h14V5H5zm1-2h12l-3.75-5-3 4L9 13z"),
  reset: icon("M7 19v-2h7.1c1.05 0 1.96-.33 2.74-1S18 14.5 18 13.5s-.39-1.83-1.16-2.5S15.15 10 14.1 10H7.8l2.6 2.6L9 14 4 9l5-5 1.4 1.4L7.8 8h6.3c1.62 0 3 .53 4.16 1.58S20 11.93 20 13.5s-.58 2.87-1.74 3.93S15.72 19 14.1 19z"),
  arrowUpward: icon("M4 12l1.4 1.4L11 7.8V20h2V7.8l5.6 5.6L20 12l-8-8z"),
  arrowDownward: icon("M20 12l-1.4-1.4-5.6 5.6V4h-2v12.2l-5.6-5.6L4 12l8 8z")
};

// designs/compact/icon-roles.ts
var roles = {
  clear: icons.close,
  check: icons.check,
  remove: icons.close,
  expand: icons.arrowDown,
  collapse: icons.arrowUp,
  file: icons.file
};
var iconRoles = (...names) => Object.fromEntries(names.map((name) => [name, roles[name]]));

// designs/compact/field.ts
var compactFieldStyles = (d, c) => i`
  :host { display: inline-block; width: 220px; font-family: ${font}; }
  [part="field"] {
    --line: ${color(c.outline)}; --width: ${px(d.outline)};
    position: relative; display: flex; align-items: center; height: ${px(d.height)}; margin-top: ${px(d.labelLineHeight + d.labelGap)};
    border-radius: ${px(d.radius)}; background: ${color(c.container)}; box-shadow: inset 0 0 0 var(--width) var(--line);
  }
  [part="field"]:has([part="label"]:empty) { margin-top: 0; }
  [part="field"]:hover { --line: ${color(c.hover)}; }
  [part="field"]:focus-within { --line: ${color(c.focus)}; --width: ${px(d.outlineFocus)}; }
  [part="field"].error { --line: ${color(c.error)}; }

  .control {
    flex: 1; width: 0; min-width: 0; box-sizing: border-box; height: 100%; padding: 0 ${px(d.padding)}; border: 0; outline: 0; border-radius: inherit;
    background: transparent; font: inherit; font-size: ${px(d.fontSize)}; line-height: ${px(d.lineHeight)}; color: ${color(c.input)};
  }
  [part="label"] {
    position: absolute; left: 0; bottom: calc(100% + ${px(d.labelGap)}); max-width: 100%;
    font-size: ${px(d.labelSize)}; line-height: ${px(d.labelLineHeight)}; font-weight: 500; color: ${color(c.label)};
  }
  [part="label"], .control span { overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }

  [part="support"], [part="counter"] {
    padding-top: ${px(d.supportGap)}; font-size: ${px(d.supportSize)}; line-height: ${px(d.supportLineHeight)}; color: ${color(c.supporting)};
  }
  [part="support"] { min-height: ${px(d.supportLineHeight)}; }
  [part="support"].empty { min-height: 0; padding: 0; }
  :is([part="support"], [part="counter"]).error { color: ${color(c.error)}; }
  :host([disabled]) { opacity: .45; }
  :host([disabled]) [part="field"] { pointer-events: none; }
  /*
   * Read-only (CMP-read-only-and-hints): the text as it is, without container, in the fine line;
   * the focus stays visible.
   */
  :host([readonly]) [part="field"] { background: transparent; }
  :host([readonly]) [part="field"]:not(:focus-within) { --line: ${color("outline")}; }
  /* Backgrounds and shadows are not shown there. */
  ${fieldForced}
`;
var compactSideStyles = (d, c) => {
  const inset = (d.iconTarget - d.icon) / 2;
  return [tooltipLook, i`
  [part="field"] { --leading: 0px; --end: ${px(d.padding)}; }
  [part="field"].with-leading { --leading: ${px(d.icon + d.iconGap)}; }
  [part="field"].with-trailing { --end: calc(var(--buttons) * ${px(d.iconTarget)} + ${px(d.padding + d.iconGap - 2 * inset)}); }
  .with-leading > .control { padding-left: ${px(d.iconGap)}; }
  .with-trailing > .control { padding-right: ${px(d.iconGap - inset)}; }
  [part="leading"] { flex: none; display: flex; width: ${px(d.icon)}; height: ${px(d.icon)}; margin-left: ${px(d.padding)}; color: ${color(c.icon)}; }
  [part="leading"][hidden] { display: none; }
  ::slotted([slot="leading-icon"]) { width: 100%; height: 100%; fill: currentColor; }
  .trailing { flex: none; display: flex; align-items: center; margin-right: ${px(d.padding - inset)}; }
  .trailing > * {
    flex: none; box-sizing: border-box; width: ${px(d.iconTarget)}; height: ${px(d.iconTarget)}; margin: 0; padding: ${px(inset)};
    border: 0; border-radius: 4px; background: transparent; color: ${color(c.icon)}; cursor: pointer;
  }
  .trailing > :hover { background: ${tint("transparent", 10)}; }
  .trailing > :active { background: ${tint("transparent", 18)}; }
  .trailing > :focus-visible { ${focusRing} outline-offset: 0; }
  :is([part="clear-icon"], [part="icon"]) { display: block; width: ${px(d.icon)}; height: ${px(d.icon)}; fill: currentColor; }
`];
};

// components/others/menu/frame.ts
var menuFrame = (d) => i`
  [part="option"] { gap: ${px(d.gap)}; }
  [part="option"].two-line { height: auto; min-height: ${px(d.itemHeight)}; padding-block: 4px; box-sizing: border-box; }
  [part="check"], [part="icon"], [part="arrow"] { display: flex; flex: none; width: ${px(d.iconSize)}; height: ${px(d.iconSize)}; }
  [part="check"] svg, [part="arrow"] svg, [part="icon"] > * { width: 100%; height: 100%; fill: currentColor; }
  [part="text"] { display: flex; flex-direction: column; flex: 1; min-width: 0; }
  [part="label"], [part="supporting"] { overflow: hidden; text-overflow: ellipsis; }
  [part="supporting"] { font-size: ${px(d.supportingSize)}; font-weight: 400; }
  [part="arrow"] { margin-inline-start: auto; }
  /* The end text and the shortcut keep their width at the end of the line, the label is cut. */
  [part="end"], [part="shortcut"] { flex: none; white-space: nowrap; }
  /*
   * On the first line of an item of two: an empty second line, as high as the supporting one,
   * centers them as the label (CMP-menu-end-text §1).
   */
  .two-line :is([part="end"], [part="shortcut"]) { display: flex; flex-direction: column; }
  .two-line :is([part="end"], [part="shortcut"])::after { content: ""; height: 1lh; font-size: ${px(d.supportingSize)}; font-weight: 400; }
  /* A line of text and a separator (CMP-menu-lines), no item. */
  [part="line"] {
    display: flex; align-items: center; box-sizing: border-box; min-height: ${px(d.itemHeight)}; white-space: nowrap; cursor: default;
  }
  [part="line"] > span { min-width: 0; overflow: hidden; text-overflow: ellipsis; }
  [part="separator"] { height: 1px; }
  /* Its background would be forced to that of the menu. */
  @media (forced-colors: active) { [part="separator"] { forced-color-adjust: none; background: CanvasText; } }
  /* Focused only while it holds lines alone: ringed then, from the keyboard. */
  [part~="menu"]:focus:not(:focus-visible) { outline: none; }
  [part~="menu"]:focus-visible { outline: 2px solid Highlight; outline-offset: -2px; }
  /* Says a changed line, and only that (CMP-menu-lines §4). */
  .status { position: absolute; width: 1px; height: 1px; overflow: hidden; clip-path: inset(50%); white-space: nowrap; }
  [part="arrow"]:dir(rtl) { scale: -1 1; }
  /*
   * Beside its item, with its first item at the height of it, or on the other side, or upward,
   * where the window ends.
   */
  [part~="submenu"] {
    position-area: self-inline-end span-self-block-end; margin: calc(-1 * ${px(d.menuPadding)}) 0;
    position-try-fallbacks: flip-inline, flip-block, flip-block flip-inline;
  }
`;
var menuForced = i`@media (forced-colors: active) { [part~="menu"] { border: 1px solid CanvasText; } }`;
var menuItemForced = i`
  @media (forced-colors: active) {
    [part="option"]:focus-visible { outline: 2px solid Highlight; outline-offset: -2px; }
    [part="option"][aria-disabled="true"] { color: GrayText !important; opacity: 1 !important; }
    [part="option"][aria-disabled="true"] * { color: GrayText !important; }
  }
`;
var menuHeadless = [i`
  :host { display: inline-block; vertical-align: middle; }
  [part="trigger"] { display: inline-flex; anchor-name: --field; }
  [part~="menu"] {
    ${dropdown} min-width: 112px; max-height: min(320px, 50dvh - 24px); padding: 4px 0;
    border: 1px solid CanvasText; background: Canvas; color: CanvasText;
  }
  [part="option"], [part="group"], [part="line"] { display: flex; align-items: center; box-sizing: border-box; min-height: 24px; padding: 2px 8px; white-space: nowrap; }
  [part="separator"] { margin: 4px 0; background: CanvasText; }
  [part="option"] { cursor: pointer; outline: none; }
  [part="option"]:focus-visible { outline: 2px solid Highlight; outline-offset: -2px; }
  [part="option"][aria-expanded="true"]:not(:focus-visible) { outline: 1px dashed currentColor; outline-offset: -2px; }
  [part="option"][aria-disabled="true"] { color: GrayText; cursor: default; }
  [part="group"] { font-weight: bold; }
  :is([part="check"], [part="arrow"]) { align-items: center; justify-content: center; }
  :is([part="check"], [part="arrow"]) svg { display: none; }
  [part="option"][aria-checked="true"] [part="check"]::before { content: "✓"; }
  [part="arrow"]::before { content: "▸"; }
`, menuFrame({ itemHeight: 24, iconSize: 24, gap: 8, supportingSize: 12, menuPadding: 4 })];

// designs/compact/menu.ts
var compactMenuStyles = (d, c) => i`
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
  ${menuForced}
`;
// designs/compact/pickers/option-list.json
var option_list_default = {
  sizes: { default: { radius: 8, padding: 4, maxHeight: 280, itemHeight: 28, itemPadding: 6, itemFontSize: 14, itemRadius: 4, groupSize: 12, checkGap: 8 } },
  variants: {
    list: { container: "container", outline: "outline", text: "on-surface", group: "on-surface-muted", active: "fill" }
  },
  anatomy: [
    { name: "List", part: "menu", side: "left", ring: true, at: 0.75 },
    { name: "Option", part: "option", side: "right" },
    { name: "Text of the option, shortened with … where it is too long", part: "text", side: "bottom" }
  ],
  measurements: [
    { name: "Padding, top", size: "padding", from: "menu.top", to: "group|option.top", side: "left", zone: true, across: "menu" },
    { name: "Padding, left", size: "padding", from: "menu.left", to: "option.left", side: "top", zone: true, across: "menu" },
    { name: "Option height", size: "itemHeight", from: "option.top", to: "option.bottom", side: "left" },
    { name: "Option, left padding", size: "itemPadding", from: "option.left", to: "text.left", side: "bottom", zone: true, across: "menu" },
    { name: "Option corner radius", size: "itemRadius", part: "option", style: "border-top-left-radius" },
    { name: "Option font size", size: "itemFontSize", part: "option", style: "font-size" }
  ],
  states: {
    enabled: "Default appearance. A check mark after the text shows the chosen options, the others keep its place free",
    hovered: "Option: 6 % of the text color",
    focused: "The focus stays in the field. The active option: container in fill",
    disabled: "Options that cannot be chosen at 45 % opacity"
  }
};

// designs/compact/option-list.ts
var d13 = option_list_default.sizes.default;
var c6 = option_list_default.variants.list;
var compactOptionListStyles = (fieldHeight) => [compactMenuStyles({ ...d13, menuPadding: d13.padding, labelSize: d13.groupSize }, c6), optionListFrame(d13, fieldHeight), i`
  /* Check mark of a chosen option. The others keep its place free. */
  [part="option"]::after {
    content: ""; box-sizing: border-box; flex: none; width: 6px; height: 11px; margin: -3px 3px 0 ${px(d13.checkGap)}; border: solid; border-width: 0 2px 2px 0;
    transform: rotate(45deg); visibility: hidden;
  }
  [part="option"][aria-selected="true"]::after { visibility: visible; }
  /* The option marked in a list of completions is no value chosen (CMP-text-completions). */
  [part="menu"].completions [part="option"]::after { visibility: hidden; }
  [part="option"].active { background: ${color(c6.active)}; }
  ${optionListForced}
`];

// designs/compact/values/field-text.ts
var d14 = field_text_default.sizes.default;
var fieldText = {
  icons: iconRoles("clear"),
  styles: [compactFieldStyles(d14, { ...field_text_default.colors, ...field_text_default.variants.outlined }), compactSideStyles(d14, field_text_default.colors), fieldTextFrame(d14), i`

    .affix { color: ${color(field_text_default.colors.affix)}; }
    [part="prefix"] { padding-left: ${px(d14.padding)}; }
    .with-leading > [part="prefix"] { padding-left: ${px(d14.iconGap)}; }
    [part="prefix"] ~ .control { padding-left: ${px(d14.affixGap)}; }
    [part="suffix"] { padding-right: ${px(d14.padding)}; }
    .with-trailing > [part="suffix"] { padding-right: ${px(d14.iconGap - (d14.iconTarget - d14.icon) / 2)}; }
    .control:has(~ [part="suffix"]) { padding-right: ${px(d14.affixGap)}; }

    .below { gap: ${px(d14.iconGap)}; }
    /* The suggestion in the color of the supporting text (CMP-text-suggestion). */
    .control::placeholder { color: ${color(field_text_default.colors.supporting)}; opacity: 1; }
  `, compactOptionListStyles(d14.height)]
};
// designs/compact/values/area-text.json
var area_text_default = {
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

// components/values/area-text/frame.ts
var areaTextFrame = (d) => i`
  [part="field"] { height: auto; cursor: text; anchor-name: --field; }
  .control {
    display: block; height: auto; margin: 0; padding: 0 ${px(d.padding)}; border-radius: 0; resize: none; overflow-y: auto;
    /* Where it is not supported, the attribute rows decides. */
    field-sizing: content; min-height: calc(var(--rows) * ${px(d.lineHeight)}); max-height: calc(max(var(--rows), var(--max-rows)) * ${px(d.lineHeight)});
  }
  .below { display: flex; }
  [part="support"] { flex: 1; min-width: 0; }
`;
var areaTextHeadless = [tooltipHeadless, fieldHeadless, optionListHeadless, completionListHeadless, i`
  [part="field"] { align-items: start; cursor: text; }
  .control {
    display: block; resize: none; overflow-y: auto; line-height: 1.25;
    /* Where it is not supported, the attribute rows decides. */
    field-sizing: content; min-height: calc(var(--rows) * 1.25em + 8px); max-height: calc(max(var(--rows), var(--max-rows)) * 1.25em + 8px);
  }
  .trailing { margin-top: 2px; }
`];

// designs/compact/values/area-text.ts
var d15 = area_text_default.sizes.default;
var areaText = {
  icons: iconRoles("clear"),
  styles: [compactFieldStyles(d15, { ...area_text_default.colors, ...area_text_default.variants.outlined }), areaTextFrame(d15), compactSideStyles(d15, area_text_default.colors), i`
    /* The clear button stands beside the first line. */
    [part="field"] { align-items: flex-start; }
    .trailing { margin-top: ${px((d15.lineHeight - d15.iconTarget) / 2)}; }
    [part="field"] { padding: ${px(d15.paddingBlock)} 0; }
    .below { gap: ${px(d15.counterGap)}; }
    [part="counter"] { flex: none; }
    /* The suggestion in the color of the supporting text (CMP-text-suggestion). */
    .control::placeholder { color: ${color(area_text_default.colors.supporting)}; opacity: 1; }
  `, compactOptionListStyles(d15.height)]
};
// designs/compact/values/field-number.json
var field_number_default = {
  sizes: { default: { height: 32, padding: 10, radius: 8, outline: 1, outlineFocus: 2, fontSize: 14, lineHeight: 20, labelSize: 12, labelLineHeight: 16, labelGap: 4, supportSize: 12, supportLineHeight: 16, supportGap: 4, icon: 16, iconTarget: 24, iconGap: 8 } },
  variants: {
    outlined: { container: "surface", outline: "outline-strong" }
  },
  colors: { input: "on-surface", label: "on-surface", supporting: "on-surface-muted", hover: "on-surface-muted", focus: "accent", error: "error", icon: "on-surface-muted" },
  anatomy: [
    { name: "Container", part: "field", side: "left", ring: true },
    { name: "Label text", part: "label", side: "top" },
    { name: "Input text", part: "input", side: "bottom", at: 0.62 },
    { name: "Supporting text", part: "support", side: "right" }
  ],
  measurements: [
    { name: "Left padding", size: "padding", from: "field.left", to: "input.content.left", side: "top", zone: true },
    { name: "Height", size: "height", from: "field.top", to: "field.bottom", side: "left" },
    { name: "Label line height", size: "labelLineHeight", from: "label.top", to: "label.bottom", side: "left" },
    { name: "Gap to label", size: "labelGap", from: "label.bottom", to: "field.top", side: "right", zone: true },
    { name: "Supporting text line height", size: "supportLineHeight", from: "support.content.top", to: "support.content.bottom", side: "left" },
    { name: "Gap to supporting text", size: "supportGap", from: "field.bottom", to: "support.content.top", side: "right", zone: true, across: "support" },
    { name: "Corner radius", size: "radius", part: "field", style: "border-top-left-radius" },
    { name: "Input font size", size: "fontSize", part: "input", style: "font-size" },
    { name: "Input line height", size: "lineHeight", part: "input", style: "line-height" },
    { name: "Label font size", size: "labelSize", part: "label", style: "font-size" },
    { name: "Supporting text font size", size: "supportSize", part: "support", style: "font-size" }
  ],
  states: {
    enabled: "Default appearance. The label always stands above the field. Digits have the same width",
    hovered: "Stronger outline",
    focused: "Outline of 2 px in accent",
    error: "Outline and message in the error color",
    disabled: "The whole component at 45 % opacity"
  }
};

// components/values/field-number/frame.ts
var fieldNumberFrame = i`
  .control { font-variant-numeric: tabular-nums; }
`;
var fieldNumberHeadless = [tooltipHeadless, fieldHeadless];

// designs/compact/values/field-number.ts
var d16 = field_number_default.sizes.default;
var fieldNumber = {
  icons: iconRoles("clear"),
  styles: [compactFieldStyles(d16, { ...field_number_default.colors, ...field_number_default.variants.outlined }), compactSideStyles(d16, field_number_default.colors), fieldNumberFrame]
};
// designs/compact/values/field-file.json
var field_file_default = {
  sizes: {
    default: { height: 32, padding: 10, radius: 8, outline: 1, outlineFocus: 2, fontSize: 14, lineHeight: 20, labelSize: 12, labelLineHeight: 16, labelGap: 4, supportSize: 12, supportLineHeight: 16, supportGap: 4, icon: 16, iconTarget: 24, iconGap: 8, chipHeight: 20, chipRadius: 4, chipGap: 4, chipIcon: 14 }
  },
  variants: {
    outlined: { container: "surface", outline: "outline-strong" }
  },
  colors: { input: "on-surface", label: "on-surface", supporting: "on-surface-muted", hover: "on-surface-muted", focus: "accent", error: "error", icon: "on-surface-muted", chip: "fill", chipText: "on-surface" },
  anatomy: [
    { name: "Container", part: "field", side: "left", ring: true },
    { name: "Label text", part: "label", side: "top" },
    { name: "File chip", part: "chip", side: "bottom" },
    { name: "Clear button, with a file and not required", part: "clear", side: "top" },
    { name: "Button that chooses the file", part: "button", side: "right" },
    { name: "Supporting text", part: "support", side: "right" }
  ],
  measurements: [
    { name: "Left padding", size: "padding", from: "field.left", to: "chip.left", side: "top", zone: true },
    { name: "Height", size: "height", from: "field.top", to: "field.bottom", side: "left" },
    { name: "Label line height", size: "labelLineHeight", from: "label.top", to: "label.bottom", side: "left" },
    { name: "Gap to label", size: "labelGap", from: "label.bottom", to: "field.top", side: "right", zone: true },
    { name: "Supporting text line height", size: "supportLineHeight", from: "support.content.top", to: "support.content.bottom", side: "left" },
    { name: "Gap to supporting text", size: "supportGap", from: "field.bottom", to: "support.content.top", side: "right", zone: true, across: "support" },
    { name: "Corner radius", size: "radius", part: "field", style: "border-top-left-radius" },
    { name: "Label font size", size: "labelSize", part: "label", style: "font-size" },
    { name: "Supporting text font size", size: "supportSize", part: "support", style: "font-size" },
    { name: "Chip height", size: "chipHeight", from: "chip.top", to: "chip.bottom", side: "right" },
    { name: "Chip, corner radius", size: "chipRadius", part: "chip", style: "border-top-left-radius" }
  ],
  states: {
    enabled: "Default appearance. The label always stands above the field. The file is a chip with its icon and name, its size as its title",
    hovered: "Stronger outline. Buttons: tint. While a file is dragged over the field: outline as when focused",
    focused: "On the button: outline of 2 px in accent",
    error: "Outline and message in the error color",
    disabled: "The whole component at 45 % opacity"
  }
};

// components/values/field-file/frame.ts
var fieldFileFrame = (d) => i`
  .control { display: flex; align-items: center; cursor: pointer; }
  [part="chip"] { display: inline-flex; align-items: center; box-sizing: border-box; max-width: 100%; height: ${px(d.chipHeight)}; border-radius: ${px(d.chipRadius)}; }
  [part="file-icon"] { flex: none; width: ${px(d.chipIcon)}; height: ${px(d.chipIcon)}; fill: currentColor; }
  [part="chip-label"] { overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
`;
var fieldFileHeadless = [tooltipHeadless, fieldHeadless, i`
  .control { display: flex; align-items: center; cursor: pointer; }
  [part="chip"] { display: inline-flex; align-items: center; box-sizing: border-box; max-width: 100%; padding: 0 4px; border: 1px solid currentColor; border-radius: 2px; }
  [part="chip-label"] { overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  [part="button"]::before { content: "…"; }
  [part="field"].dragging::before { outline: 2px dashed Highlight; outline-offset: 1px; }
`];

// designs/compact/values/field-file.ts
var d17 = field_file_default.sizes.default;
var c7 = field_file_default.colors;
var fieldFile = {
  icons: { choose: icons.attach, ...iconRoles("file", "clear") },
  styles: [compactFieldStyles(d17, { ...c7, ...field_file_default.variants.outlined }), compactSideStyles(d17, c7), fieldFileFrame(d17), i`
    [part="chip"] {
      gap: ${px(d17.chipGap)}; padding: 0 6px 0 ${px(d17.chipGap)}; background: ${color(c7.chip)}; color: ${color(c7.chipText)};
      font-size: 12px; line-height: 16px;
    }
    [part="field"].dragging { --line: ${color(c7.focus)}; --width: ${px(d17.outlineFocus)}; }
    ${valueChipForced}
  `]
};
// designs/compact/values/area-file.json
var area_file_default = {
  sizes: {
    default: { padding: 16, radius: 8, outline: 1, outlineDrag: 2, icon: 20, iconGap: 8, buttonHeight: 28, buttonPadding: 10, buttonFontSize: 14, buttonRadius: 6, hintGap: 4, hintSize: 12, hintLineHeight: 16, labelSize: 12, labelLineHeight: 16, labelGap: 4, supportSize: 12, supportLineHeight: 16, supportGap: 4, chipGap: 4, filesGap: 8, chooseGap: 8 }
  },
  variants: {
    zone: { container: "surface", outline: "outline-strong", icon: "on-surface-muted", hint: "on-surface-muted", button: "on-surface", buttonOutline: "outline" },
    dragging: { outline: "accent", container: "fill" },
    file: { icon: "on-surface-muted", name: "on-surface", size: "on-surface-muted" }
  },
  colors: { label: "on-surface", supporting: "on-surface-muted", hover: "on-surface-muted", focus: "accent", error: "error" },
  minTouchTarget: 24,
  anatomy: [
    { name: "Label text", part: "label", side: "top", variants: ["zone"] },
    { name: "Drop area", part: "zone", side: "left", ring: true, variants: ["zone"] },
    { name: "Icon", part: "icon", side: "right", variants: ["zone"] },
    { name: "Button", part: "button", side: "right", variants: ["zone"] },
    { name: "Hint", part: "hint", side: "left", variants: ["zone"] },
    { name: "Supporting text", part: "support", side: "bottom", variants: ["zone"] },
    { name: "File: a removable chip with its icon, see Chip", part: "file", side: "left", ring: true, variants: ["file"] },
    { name: "File name", part: "name", side: "top", variants: ["file"] },
    { name: "Size", part: "size", side: "bottom", variants: ["file"] },
    { name: "Button", part: "button", side: "right", variants: ["file"] },
    { name: "Hint", part: "hint", side: "bottom", variants: ["file"] }
  ],
  measurements: [
    { name: "Top padding", size: "padding", from: "zone.top", to: "icon.top", side: "left", zone: true, variants: ["zone"] },
    { name: "Icon", size: "icon", from: "icon.top", to: "icon.bottom", side: "right", variants: ["zone"] },
    { name: "Gap to button", size: "iconGap", from: "icon.bottom", to: "button.top", side: "left", zone: true, variants: ["zone"] },
    { name: "Button height", size: "buttonHeight", from: "button.top", to: "button.bottom", side: "right", variants: ["zone"] },
    { name: "Button, left padding", size: "buttonPadding", from: "button.left", to: "button.content.left", side: "top", zone: true, variants: ["zone"] },
    { name: "Gap to hint", size: "hintGap", from: "button.bottom", to: "hint.top", side: "left", zone: true, variants: ["zone"] },
    { name: "Bottom padding", size: "padding", from: "hint.bottom", to: "zone.bottom", side: "left", zone: true, variants: ["zone"] },
    { name: "Gap to label", size: "labelGap", from: "label.bottom", to: "zone.top", side: "right", zone: true, variants: ["zone"] },
    { name: "Label line height", size: "labelLineHeight", from: "label.top", to: "label.bottom", side: "left", variants: ["zone"] },
    { name: "Gap to supporting text", size: "supportGap", from: "zone.bottom", to: "support.top", side: "right", zone: true, variants: ["zone"] },
    { name: "Corner radius", size: "radius", part: "zone", style: "border-top-left-radius", variants: ["zone"] },
    { name: "Button font size", size: "buttonFontSize", part: "button", style: "font-size", variants: ["zone"] },
    { name: "Label font size", size: "labelSize", part: "label", style: "font-size", variants: ["zone"] },
    { name: "Hint font size", size: "hintSize", part: "hint", style: "font-size", variants: ["zone"] },
    { name: "Top padding", size: "padding", from: "zone.top", to: "file.top", side: "left", zone: true, variants: ["file"] },
    { name: "Gap between files", size: "chipGap", from: "file.right", to: "file.left", side: "top", zone: true, variants: ["file"] },
    { name: "Gap to button", size: "filesGap", from: "file.bottom", to: "button.top", side: "left", zone: true, variants: ["file"] },
    { name: "Gap to hint", size: "chooseGap", from: "button.right", to: "hint.left", side: "bottom", zone: true, variants: ["file"] }
  ],
  states: {
    enabled: "Dashed outline around the drop area. Without files: icon, button and hint in its middle. With files: a chip for every file at the top, button and hint in a row below them",
    hovered: "Drop area: stronger outline. While files are dragged over it: solid outline of 2 px in accent on the fill color",
    focused: "Focus ring of 2 px in accent on the button or the remove button of a chip, for keyboard focus only",
    error: "Outline and message in the error color",
    disabled: "The whole component at 45 % opacity"
  }
};

// components/values/area-file/frame.ts
var areaFileFrame = (d) => i`
  :host { display: inline-block; max-width: 100%; vertical-align: top; }
  [part="field"] { display: flex; flex-direction: column; }
  [part="label"] { margin-bottom: ${px(d.labelGap)}; font-size: ${px(d.labelSize)}; line-height: ${px(d.labelLineHeight)}; }
  [part="label"]:empty { display: none; }
  [part="zone"] {
    display: flex; flex-direction: column; align-items: center; padding: ${px(d.padding)}; border-radius: ${px(d.radius)};
    outline: ${px(d.outline)} dashed var(--line); outline-offset: ${px(-d.outline)}; cursor: pointer; text-align: center;
  }
  .dragging [part="zone"] { outline: ${px(d.outlineDrag)} solid var(--line); outline-offset: ${px(-d.outlineDrag)}; }
  [part="icon"] { width: ${px(d.icon)}; height: ${px(d.icon)}; margin-bottom: ${px(d.iconGap)}; }
  [part="button"] {
    box-sizing: border-box; height: ${px(d.buttonHeight)}; padding: 0 ${px(d.buttonPadding)}; border: 0; cursor: pointer;
    font: inherit; font-size: ${px(d.buttonFontSize)}; line-height: 20px; outline: none;
  }
  [part="hint"] { margin-top: ${px(d.hintGap)}; font-size: ${px(d.hintSize)}; line-height: ${px(d.hintLineHeight)}; }
  [part="icon"][hidden], [part="files"][hidden] { display: none; }
  [part="choose"] { display: flex; flex-direction: column; align-items: center; }
  .with-files [part="zone"] { align-items: stretch; text-align: left; }
  .with-files [part="choose"] { flex-direction: row; flex-wrap: wrap; gap: 0 ${px(d.chooseGap)}; }
  .with-files [part="hint"] { margin-top: 0; }
  [part="files"] { display: flex; flex-wrap: wrap; gap: ${px(d.chipGap)}; margin-bottom: ${px(d.filesGap)}; }
  [part="file"] { max-width: 100%; }
  [part="size"] { font-variant-numeric: tabular-nums; }
  [part="support"] { font-size: ${px(d.supportSize)}; line-height: ${px(d.supportLineHeight)}; }
  [part="support"].empty { display: none; }
  :host([disabled]) [part="zone"] { pointer-events: none; }
`;
var areaFileHeadless = [labelSupportHeadless, i`
  :host { display: inline-block; vertical-align: top; }
  [part="field"] { display: flex; flex-direction: column; }
  [part="zone"] { display: flex; flex-direction: column; align-items: flex-start; gap: 4px; padding: 8px; border: 1px dashed currentColor; border-radius: 2px; cursor: pointer; }
  .error [part="zone"] { border-style: double; border-width: 3px; }
  .dragging [part="zone"] { border-style: solid; outline: 2px solid Highlight; outline-offset: 1px; }
  [part="icon"] { display: none; }
  [part="files"] { display: flex; flex-wrap: wrap; gap: 4px; }
  [part="files"][hidden] { display: none; }
  [part="choose"] { display: flex; flex-wrap: wrap; align-items: center; gap: 4px 8px; }
  [part="button"] { min-height: 24px; font: inherit; }
  [part="hint"] { font-size: .875em; }
  :host([disabled]) { color: GrayText; }
  :host([disabled]) [part="zone"] { pointer-events: none; }
`];
var areaFileForced = i`
  @media (forced-colors: active) {
    [part="zone"] { outline-color: CanvasText; }
    .dragging [part="zone"] { outline-color: Highlight; }
    [part="button"] { border: 1px solid ButtonText; }
    :is([part="icon"], [part="file-icon"]) { fill: CanvasText; }
    ${disabledForced()}
  }
`;

// designs/compact/values/area-file.ts
var d18 = area_file_default.sizes.default;
var { zone, dragging, file } = area_file_default.variants;
var c8 = area_file_default.colors;
var areaFile = {
  icons: { upload: icons.upload, ...iconRoles("file") },
  styles: [areaFileFrame(d18), i`
    :host { width: 320px; font-family: ${font}; }
    [part="label"] { font-weight: 500; color: ${color(c8.label)}; }

    [part="zone"] { --line: ${color(zone.outline)}; background: ${color(zone.container)}; }
    [part="zone"]:hover { --line: ${color(c8.hover)}; }
    .error [part="zone"] { --line: ${color(c8.error)}; }
    .dragging [part="zone"] { --line: ${color(dragging.outline)}; background: ${color(dragging.container)}; }
    [part="icon"] { fill: ${color(zone.icon)}; }

    [part="button"] {
      border-radius: ${px(d18.buttonRadius)};
      --container: ${color(zone.container)}; background: var(--container); box-shadow: inset 0 0 0 ${px(d18.outline)} ${color(zone.buttonOutline)}; color: ${color(zone.button)};
    }
    [part="button"]:hover { background: ${tint("var(--container)", 6)}; }
    [part="button"]:active { background: ${tint("var(--container)", 12)}; }
    [part="button"]:focus-visible { ${focusRing} }
    [part="hint"] { color: ${color(zone.hint)}; }

    [part="file-icon"] { fill: ${color(file.icon)}; }
    [part="name"] { color: ${color(file.name)}; }
    [part="size"] { color: ${color(file.size)}; }

    [part="support"] { padding-top: ${px(d18.supportGap)}; color: ${color(c8.supporting)}; }
    [part="support"].error { color: ${color(c8.error)}; }
    :host([disabled]) { opacity: .45; }
    ${areaFileForced}
  `]
};
// designs/compact/others/chip.json
var chip_default = {
  sizes: { default: { height: 24, padding: 8, iconPadding: 6, gap: 4, icon: 14, radius: 6, outline: 1, fontSize: 13 } },
  variants: {
    outlined: { outline: "outline-strong" }
  },
  colors: { label: "on-surface", icon: "on-surface-muted", selected: "fill", selectedLabel: "on-surface" },
  minTouchTarget: 24,
  anatomy: [
    { name: "Container", part: "container", side: "left", ring: true },
    { name: "Icon or check mark (optional)", part: "icon", side: "bottom" },
    { name: "Label text", part: "label", side: "top" },
    { name: "Remove button (optional)", part: "remove", side: "right" }
  ],
  measurements: [
    { name: "Height", size: "height", from: "container.top", to: "container.bottom", side: "left" },
    { name: "Left padding", size: "padding", from: "container.left", to: "label.left", side: "top", zone: true, variants: ["plain"] },
    { name: "Right padding", size: "padding", from: "label.right", to: "container.right", side: "top", zone: true, variants: ["plain"] },
    { name: "Left padding with an icon", size: "iconPadding", from: "container.left", to: "icon.left", side: "top", zone: true, variants: ["with icon and remove button"] },
    { name: "Icon", size: "icon", from: "icon.left", to: "icon.right", side: "top", variants: ["with icon and remove button"] },
    { name: "Gap to icon", size: "gap", from: "icon.right", to: "label.left", side: "top", zone: true, variants: ["with icon and remove button"] },
    { name: "Gap to remove button", size: "gap", from: "label.right", to: "remove.content.left", side: "top", zone: true, variants: ["with icon and remove button"] },
    { name: "Right padding with a remove button", size: "iconPadding", from: "remove.content.right", to: "container.right", side: "top", zone: true, variants: ["with icon and remove button"] },
    { name: "Corner radius", size: "radius", part: "container", style: "border-top-left-radius" },
    { name: "Font size", size: "fontSize", part: "label", style: "font-size" }
  ],
  states: {
    enabled: "Default appearance. Selected: filled, with a check mark",
    hovered: "6 % of the label color",
    focused: "Focus ring of 2 px in accent, for keyboard focus only",
    pressed: "12 % of the label color",
    disabled: "The whole component at 45 % opacity"
  }
};

// components/others/chip/frame.ts
var chipFrame = (d) => i`
  :host { display: inline-flex; max-width: 100%; vertical-align: middle; -webkit-tap-highlight-color: transparent; }
  [part="container"] { position: relative; display: flex; box-sizing: border-box; min-width: 0; height: ${px(d.height)}; border-radius: ${px(d.radius)}; }
  button { margin: 0; border: 0; background: transparent; color: inherit; font: inherit; cursor: pointer; }
  button:disabled { cursor: default; }
  [part="action"] {
    position: relative; display: flex; align-items: center; gap: ${px(d.gap)}; box-sizing: border-box; min-width: 0; padding: 0 ${px(d.padding)}; border-radius: inherit;
    font-size: ${px(d.fontSize)}; font-weight: 500;
  }
  .with-icon [part="action"] { padding-left: ${px(d.iconPadding)}; }
  .removable [part="action"] { padding-right: 0; }
  [part="icon"] { flex: none; display: flex; width: ${px(d.icon)}; height: ${px(d.icon)}; fill: currentColor; }
  [part="icon"][hidden] { display: none; }
  ::slotted(svg) { width: 100%; height: 100%; fill: currentColor; }
  [part="label"] { overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  [part="remove"] {
    position: relative; flex: none; display: flex; align-items: center; box-sizing: content-box; width: ${px(d.icon)}; padding: 0 ${px(d.iconPadding)} 0 ${px(d.gap)};
    border-radius: inherit; font-size: ${px(d.fontSize)};
  }
  [part="remove"] svg { width: 100%; fill: currentColor; }
  @media (forced-colors: active) {
    [part="container"] { outline: 1px solid ButtonText; outline-offset: -1px; }
    .selected { outline: 2px solid Highlight; outline-offset: -2px; }
  }
`;
var chipHeadless = [tooltipHeadless, chipFrame({ height: 28, padding: 8, iconPadding: 4, gap: 4, icon: 18, radius: 4, outline: 1, fontSize: 14 }), i`
  /* As high as its text, in the font size of the page. */
  [part="container"] { height: auto; min-height: 28px; border: 1px solid currentColor; }
  [part="container"].selected { border-width: 2px; }
  [part="action"], [part="remove"] { font-size: inherit; }
  svg[part="icon"], [part="remove"] svg { display: none; }
  /* A check drawn by its shape, not as text, which would join the name of the button. */
  .selected [part="action"]::before { content: ""; flex: none; width: 4px; height: 9px; margin: 0 3px 3px; border: solid currentColor; border-width: 0 2px 2px 0; transform: rotate(45deg); }
  [part="remove"]::before { content: "×"; font-size: 1.25em; line-height: 1; }
  button:focus-visible { outline: 2px solid Highlight; outline-offset: 1px; }
  :host([disabled]) { color: GrayText; }
`];

// designs/compact/others/chip.ts
var d19 = chip_default.sizes.default;
var { colors: c9, variants: { outlined: outlined2 } } = chip_default;
var chip = {
  icons: { selected: icons.check, ...iconRoles("remove") },
  styles: [tooltipLook, chipFrame(d19), i`
    :host { font-family: ${font}; }
    [part="container"] { color: ${color(c9.label)}; box-shadow: inset 0 0 0 ${px(d19.outline)} ${color(outlined2.outline)}; }
    [part="container"].selected { background: ${color(c9.selected)}; color: ${color(c9.selectedLabel)}; }
    [part="container"]:not(.selected) [part="icon"], [part="remove"] { color: ${color(c9.icon)}; }
    button:not(:disabled):hover { background: ${tint("transparent", 6)}; }
    button:not(:disabled):active { background: ${tint("transparent", 12)}; }
    button:focus-visible { z-index: 1; ${focusRing} }
    [part="remove"]:focus-visible { outline-offset: -2px; }
    :host([disabled]) { opacity: .45; }
  `]
};
// designs/compact/values/field-date.json
var field_date_default = {
  sizes: { default: { height: 32, padding: 10, radius: 8, outline: 1, outlineFocus: 2, fontSize: 14, lineHeight: 20, labelSize: 12, labelLineHeight: 16, labelGap: 4, supportSize: 12, supportLineHeight: 16, supportGap: 4, icon: 16, iconTarget: 24, iconGap: 8 } },
  variants: {
    outlined: { container: "surface", outline: "outline-strong" }
  },
  colors: { input: "on-surface", label: "on-surface", supporting: "on-surface-muted", hover: "on-surface-muted", focus: "accent", error: "error", icon: "on-surface-muted" },
  picker: "calendar",
  anatomy: [
    { name: "Container", part: "field", side: "left", ring: true, variants: ["outlined"] },
    { name: "Label text", part: "label", side: "top", variants: ["outlined"] },
    { name: "Input text", part: "input", side: "bottom", at: 0.8, variants: ["outlined"] },
    { name: "Supporting text", part: "support", side: "right", variants: ["outlined"] },
    { name: "Button", part: "icon", side: "top", variants: ["outlined"] }
  ],
  measurements: [
    { name: "Left padding", size: "padding", from: "field.left", to: "input.content.left", side: "top", zone: true, variants: ["outlined"] },
    { name: "Gap to icon", size: "iconGap", from: "input.content.right", to: "icon.left", side: "top", zone: true, variants: ["outlined"] },
    { name: "Right padding", size: "padding", from: "icon.right", to: "field.right", side: "top", zone: true, variants: ["outlined"] },
    { name: "Icon", size: "icon", from: "icon.left", to: "icon.right", side: "top", variants: ["outlined"] },
    { name: "Height", size: "height", from: "field.top", to: "field.bottom", side: "left", variants: ["outlined"] },
    { name: "Label line height", size: "labelLineHeight", from: "label.top", to: "label.bottom", side: "left", variants: ["outlined"] },
    { name: "Gap to label", size: "labelGap", from: "label.bottom", to: "field.top", side: "right", zone: true, variants: ["outlined"] },
    { name: "Supporting text line height", size: "supportLineHeight", from: "support.content.top", to: "support.content.bottom", side: "left", variants: ["outlined"] },
    { name: "Gap to supporting text", size: "supportGap", from: "field.bottom", to: "support.content.top", side: "right", zone: true, across: "support", variants: ["outlined"] },
    { name: "Corner radius", size: "radius", part: "field", style: "border-top-left-radius", variants: ["outlined"] },
    { name: "Input font size", size: "fontSize", part: "input", style: "font-size", variants: ["outlined"] },
    { name: "Input line height", size: "lineHeight", part: "input", style: "line-height", variants: ["outlined"] },
    { name: "Label font size", size: "labelSize", part: "label", style: "font-size", variants: ["outlined"] },
    { name: "Supporting text font size", size: "supportSize", part: "support", style: "font-size", variants: ["outlined"] }
  ],
  states: {
    enabled: "Default appearance. The label always stands above the field",
    hovered: "Stronger outline",
    focused: "Outline of 2 px in accent. Focus ring of 2 px on the button, for keyboard focus only",
    error: "Outline and message in the error color",
    disabled: "The whole component at 45 % opacity"
  }
};

// designs/compact/picker-field.ts
var compactPickerFieldStyles = (c) => i`
  [part="field"] { anchor-name: --field; }
  [part="input"]::placeholder { color: ${color(c.supporting)}; opacity: 1; }
`;

// components/shared/pickers/calendar/frame.ts
var calendarFrame = (d) => i`
  [part="picker"] { box-sizing: border-box; }
  [part="picker"] button { position: relative; display: block; box-sizing: border-box; margin: 0; padding: 0; border: 0; background: transparent; color: inherit; font: inherit; cursor: pointer; }
  .name { position: absolute; width: 1px; height: 1px; overflow: hidden; clip-path: inset(50%); }
  [part="header"] { display: flex; align-items: center; justify-content: space-between; height: ${px(d.header)}; }
  [part="month"] svg { display: block; width: ${px(d.icon)}; height: ${px(d.icon)}; margin: auto; fill: currentColor; }
  [part="calendar"] { border-collapse: collapse; }
  [part="calendar"] :is(th, td) { box-sizing: border-box; width: ${px(d.cell)}; height: ${px(d.cell)}; padding: 0; text-align: center; }
  [part="weekday"] { font-size: ${px(d.weekdaySize)}; font-weight: 400; }
  [part="picker"] [part~="day"] { width: ${px(d.day)}; height: ${px(d.day)}; margin: auto; border-radius: ${px(d.dayRadius)}; font-size: ${px(d.daySize)}; font-variant-numeric: tabular-nums; }
`;
var calendarHeadless = i`
  [part="header"] { display: flex; align-items: center; justify-content: space-between; gap: 4px; margin-bottom: 4px; }
  [part="header"] .group { display: flex; align-items: center; }
  [part="title"] { font-weight: bold; }
  [part="picker"] button { min-width: 24px; min-height: 24px; margin: 0; padding: 0 2px; border: 0; background: transparent; color: inherit; font: inherit; cursor: pointer; }
  [part="picker"] button svg { width: 24px; height: 24px; vertical-align: middle; fill: currentColor; }
  [part="menu-button"] { display: inline-flex; align-items: center; }
  [part="calendar"] { border-collapse: collapse; }
  [part="weekday"] { font-weight: normal; font-size: .875em; }
  [part~="day"] { width: 32px; height: 32px; border-radius: 50%; }
  [part~="day"][part~="today"] { text-decoration: underline; }
  [part~="day"][part~="selected"] { font-weight: bold; outline: 2px solid currentColor; outline-offset: -2px; }
  [part~="day"]:is([part~="outside"], [aria-disabled="true"]) { color: GrayText; }
  /* Borders, which forced colors keep, not shadows. */
  [part~="cell"]:is([part~="start"], [part~="between"], [part~="end"]) { border-block: 1px solid currentColor; }
  [part="choices"] { display: grid; grid-template-columns: repeat(3, 1fr); gap: 2px; max-height: 240px; overflow-y: auto; }
  [part~="choice"] { display: flex; align-items: center; gap: 4px; }
  [part~="choice"]:not([part~="chosen"]) [part="check"] { visibility: hidden; }
  [part~="choice"][part~="chosen"] { font-weight: bold; }
  [part="top"] { margin-bottom: 8px; }
  [part="headline"] { font-size: 1.5em; }
`;
var calendarForced = i`
  @media (forced-colors: active) {
    :is([part~="selected"], [part~="chosen"]) { outline: 2px solid Highlight; outline-offset: -2px; }
    /* What is disabled in GrayText at full opacity, not dimmed further by the design. */
    [part="picker"] button:is(:disabled, [aria-disabled="true"]) { color: GrayText !important; opacity: 1 !important; }
  }
`;
var dateRangeForced = (inset) => i`
  @media (forced-colors: active) { [part~="between"] { outline: 1px solid Highlight; outline-offset: ${px(-inset)}; } }
`;

// designs/compact/panel.ts
var compactPanelStyles = (radius, c) => i`
  [part="panel"] {
    ${dropdown} padding: 0; border-radius: ${px(radius)}; max-height: calc(100dvh - 16px);
    /* Where there is no room below or above: in the middle of the window. */
    position-try-fallbacks: flip-block, flip-inline, flip-block flip-inline, --middle;
    background: ${color(c.container)}; box-shadow: inset 0 0 0 1px ${color(c.outline)}, 0 4px 16px rgb(0 0 0 / .16);
  }
  @position-try --middle { position-area: none; inset: 8px; align-self: center; justify-self: center; margin: 0; }
  ${panelForced}
`;
var compactPickerButtons = { cancel: { variant: "outlined" }, ok: { variant: "filled" } };
// designs/compact/pickers/calendar.json
var calendar_default = {
  sizes: { default: { padding: 8, header: 28, title: 14, cell: 28, day: 28, dayRadius: 6, daySize: 13, weekdaySize: 12, icon: 16, panelRadius: 8 } },
  variants: {
    calendar: { container: "container", text: "on-surface", weekday: "on-surface-muted", selected: "accent-strong", selectedText: "on-accent", today: "outline-strong", outline: "outline" }
  },
  anatomy: [
    { name: "Panel beside the field", part: "panel", side: "left", ring: true, at: 0.9 },
    { name: "Container", part: "picker", side: "left", ring: true },
    { name: "Month and year", part: "title", side: "top" },
    { name: "Weekday", part: "weekday", side: "right" },
    { name: "Selected day", part: "selected", side: "bottom" }
  ],
  measurements: [
    { name: "Padding, left", size: "padding", from: "picker.left", to: "calendar.left", side: "bottom", zone: true, across: "picker" },
    { name: "Padding, right", size: "padding", from: "calendar.right", to: "picker.right", side: "bottom", zone: true, across: "picker" },
    { name: "Padding, top", size: "padding", from: "picker.top", to: "header.top", side: "left", zone: true, across: "picker" },
    { name: "Header", size: "header", from: "header.top", to: "header.bottom", side: "left" },
    { name: "Weekdays", size: "cell", from: "weekday.top", to: "weekday.bottom", side: "left" },
    { name: "Day, width", size: "day", from: "selected.left", to: "selected.right", side: "top" },
    { name: "Day, height", size: "day", from: "selected.top", to: "selected.bottom", side: "right" },
    { name: "Day corner radius", size: "dayRadius", part: "selected", style: "border-top-left-radius" },
    { name: "Day font size", size: "daySize", part: "day", style: "font-size" },
    { name: "Weekday font size", size: "weekdaySize", part: "weekday", style: "font-size" },
    { name: "Month and year font size", size: "title", part: "title", style: "font-size" },
    { name: "Panel, corner radius", size: "panelRadius", part: "panel", style: "border-top-left-radius" }
  ],
  states: {
    enabled: "Default appearance",
    hovered: "Shade of 6 % on buttons and days",
    focused: "Focus ring of 2 px on the buttons and on a day, for keyboard focus only",
    pressed: "Shade of 12 %",
    disabled: "Days beyond the limits at 38 % opacity"
  }
};

// designs/compact/calendar.ts
var d20 = calendar_default.sizes.default;
var c10 = calendar_default.variants.calendar;
var baseCompactCalendarStyles = (d, c) => i`
  ${calendarFrame(d)}
  [part="picker"] { padding: ${px(d.padding)}; color: ${color(c.text)}; }
  [part="title"] { font-size: ${px(d.title)}; font-weight: 500; }
  [part="picker"] button[aria-disabled="true"] { cursor: default; opacity: .38; }
  [part="picker"] button:not([aria-disabled="true"]):hover { background: ${tint("transparent", 6)}; }
  [part="picker"] button:not([aria-disabled="true"]):active { background: ${tint("transparent", 12)}; }
  [part="picker"] button:focus-visible { z-index: 1; ${focusRing} outline-offset: 1px; }
  [part="month"] { width: ${px(d.cell)}; height: ${px(d.cell)}; border-radius: ${px(d.dayRadius)}; }
  [part="weekday"] { color: ${color(c.weekday)}; }
  [part="picker"] [part~="today"] { box-shadow: inset 0 0 0 1px ${color(c.today)}; }
  [part="picker"] button[part~="selected"]:not(._) { background: ${color(c.selected)}; color: ${color(c.selectedText)}; }
  ${calendarForced}
`;
var compactCalendarStyles = [compactPanelStyles(d20.panelRadius, c10), baseCompactCalendarStyles(d20, c10)];
var compactCalendarIcons = { previous: icons.previous, next: icons.next, menu: icons.arrowDown, chosen: icons.check };

// designs/compact/values/field-date.ts
var d21 = field_date_default.sizes.default;
var fieldDate = {
  icons: { open: icons.calendar, ...iconRoles("clear"), ...compactCalendarIcons },
  styles: [compactFieldStyles(d21, { ...field_date_default.colors, ...field_date_default.variants.outlined }), compactSideStyles(d21, field_date_default.colors), compactPickerFieldStyles(field_date_default.colors), ...compactCalendarStyles]
};
// designs/compact/values/field-time.json
var field_time_default = {
  sizes: { default: { height: 32, padding: 10, radius: 8, outline: 1, outlineFocus: 2, fontSize: 14, lineHeight: 20, labelSize: 12, labelLineHeight: 16, labelGap: 4, supportSize: 12, supportLineHeight: 16, supportGap: 4, icon: 16, iconTarget: 24, iconGap: 8 } },
  variants: {
    outlined: { container: "surface", outline: "outline-strong" }
  },
  colors: { input: "on-surface", label: "on-surface", supporting: "on-surface-muted", hover: "on-surface-muted", focus: "accent", error: "error", icon: "on-surface-muted" },
  picker: "time-picker",
  anatomy: [
    { name: "Container", part: "field", side: "left", ring: true, variants: ["outlined"] },
    { name: "Label text", part: "label", side: "top", variants: ["outlined"] },
    { name: "Input text", part: "input", side: "bottom", at: 0.8, variants: ["outlined"] },
    { name: "Supporting text", part: "support", side: "right", variants: ["outlined"] },
    { name: "Button", part: "icon", side: "top", variants: ["outlined"] }
  ],
  measurements: [
    { name: "Left padding", size: "padding", from: "field.left", to: "input.content.left", side: "top", zone: true, variants: ["outlined"] },
    { name: "Gap to icon", size: "iconGap", from: "input.content.right", to: "icon.left", side: "top", zone: true, variants: ["outlined"] },
    { name: "Right padding", size: "padding", from: "icon.right", to: "field.right", side: "top", zone: true, variants: ["outlined"] },
    { name: "Icon", size: "icon", from: "icon.left", to: "icon.right", side: "top", variants: ["outlined"] },
    { name: "Height", size: "height", from: "field.top", to: "field.bottom", side: "left", variants: ["outlined"] },
    { name: "Label line height", size: "labelLineHeight", from: "label.top", to: "label.bottom", side: "left", variants: ["outlined"] },
    { name: "Gap to label", size: "labelGap", from: "label.bottom", to: "field.top", side: "right", zone: true, variants: ["outlined"] },
    { name: "Supporting text line height", size: "supportLineHeight", from: "support.content.top", to: "support.content.bottom", side: "left", variants: ["outlined"] },
    { name: "Gap to supporting text", size: "supportGap", from: "field.bottom", to: "support.content.top", side: "right", zone: true, across: "support", variants: ["outlined"] },
    { name: "Corner radius", size: "radius", part: "field", style: "border-top-left-radius", variants: ["outlined"] },
    { name: "Input font size", size: "fontSize", part: "input", style: "font-size", variants: ["outlined"] },
    { name: "Input line height", size: "lineHeight", part: "input", style: "line-height", variants: ["outlined"] },
    { name: "Label font size", size: "labelSize", part: "label", style: "font-size", variants: ["outlined"] },
    { name: "Supporting text font size", size: "supportSize", part: "support", style: "font-size", variants: ["outlined"] }
  ],
  states: {
    enabled: "Default appearance. The label always stands above the field",
    hovered: "Stronger outline",
    focused: "Outline of 2 px in accent. Focus ring of 2 px on the button, for keyboard focus only",
    error: "Outline and message in the error color",
    disabled: "The whole component at 45 % opacity"
  }
};

// components/shared/pickers/time-picker/frame.ts
var timePickerFrame = (d) => i`
  [part="picker"] { box-sizing: border-box; padding: ${px(d.padding)}; }
  [part="headline"] { margin-bottom: ${px(d.headlineGap)}; font-size: ${px(d.headlineSize)}; line-height: ${px(d.headlineLineHeight)}; }
  [part="clock"] { display: flex; gap: ${px(d.periodGap)}; direction: ltr; justify-content: center; }
  .units { display: flex; }
  [part="picker"] [part~="unit"] {
    box-sizing: border-box; width: ${px(d.unitWidth)}; height: ${px(d.unitHeight)}; border-radius: ${px(d.unitRadius)};
    font-size: ${px(d.unitSize)}; text-align: center; font-variant-numeric: tabular-nums;
  }
  [part="separator"] { width: ${px(d.separator)}; font-size: ${px(d.unitSize)}; text-align: center; }
  [part="periods"] { box-sizing: border-box; display: flex; flex-direction: column; width: ${px(d.periodWidth)}; border-radius: ${px(d.unitRadius)}; }
  [part="picker"] [part~="period"] { flex: 1; min-height: 0; font-size: ${px(d.periodSize)}; }
  [part="dial"] {
    position: relative; width: ${px(d.dial)}; height: ${px(d.dial)}; margin: ${px(d.dialGap)} auto 0; border-radius: 50%;
    touch-action: none; user-select: none; cursor: pointer; direction: ltr;
  }
  [part="dial"][aria-disabled="true"] { cursor: default; }
  [part="number"] { position: absolute; translate: -50% -50%; font-size: ${px(d.numberSize)}; pointer-events: none; }
  [part="center"], [part="handle"] { position: absolute; translate: -50% -50%; border-radius: 50%; pointer-events: none; }
  [part="center"] { left: 50%; top: 50%; width: ${px(d.center)}; height: ${px(d.center)}; }
  [part="handle"] { left: var(--x); top: var(--y); width: ${px(d.handle)}; height: ${px(d.handle)}; }
  [part="track"] {
    position: absolute; left: calc(50% - ${px(d.track / 2)}); bottom: 50%; width: ${px(d.track)}; height: var(--length);
    transform-origin: bottom; rotate: var(--angle); pointer-events: none;
  }
  /* The numbers again, in the color for the handle, but only as far as it covers them. */
  [part="covered"] { position: absolute; inset: 0; clip-path: circle(${px(d.handle / 2)} at var(--x) var(--y)); pointer-events: none; }
  .typed { width: ${px(d.unitWidth)}; }
  [part="picker"].input [part~="unit"] { display: block; margin: 0; padding: 0; border: 0; outline: 0; font-family: inherit; }
  [part="caption"] { display: block; margin-top: ${px(d.captionGap)}; font-size: ${px(d.captionSize)}; line-height: 16px; }
  [part="note"] { margin-top: 8px; font-size: ${px(d.captionSize)}; line-height: 16px; }
  [part="note"]:empty { display: none; }
  [part="actions"] { margin-top: ${px(d.actionsGap)}; }
`;
var timePickerHeadless = i`
  [part="picker"] { display: flex; flex-direction: column; gap: 8px; }
  [part="headline"] { font-size: .875em; }
  [part="clock"] { display: flex; align-items: center; gap: 8px; }
  .units { display: flex; align-items: flex-start; gap: 4px; }
  [part~="unit"] { box-sizing: border-box; width: 64px; min-height: 48px; margin: 0; border: 1px solid currentColor; background: transparent; color: inherit; font: inherit; font-size: 1.5em; text-align: center; }
  button[part~="unit"][part~="current"] { font-weight: bold; text-decoration: underline; border-width: 3px; border-style: double; }
  input[part~="unit"].invalid { border-style: double; border-width: 3px; }
  [part="separator"] { align-self: center; font-size: 1.5em; }
  [part="caption"] { display: block; font-size: .75em; }
  [part="periods"] { display: flex; flex-direction: column; border: 1px solid currentColor; }
  [part~="period"] { flex: 1; min-width: 24px; min-height: 24px; margin: 0; border: 0; background: transparent; color: inherit; font: inherit; }
  [part~="period"][part~="current"] { font-weight: bold; text-decoration: underline; }
  [part="dial"] { position: relative; width: 216px; height: 216px; margin: 0 auto; border: 1px solid currentColor; border-radius: 50%; touch-action: none; user-select: none; cursor: pointer; direction: ltr; }
  [part="dial"]:focus-visible { outline: 2px solid Highlight; outline-offset: 2px; }
  [part="dial"][aria-disabled="true"] { cursor: default; color: GrayText; }
  [part="number"] { position: absolute; translate: -50% -50%; line-height: 20px; pointer-events: none; }
  [part="number"].disabled { color: GrayText; }
  [part="center"], [part="handle"] { position: absolute; translate: -50% -50%; border-radius: 50%; background: Highlight; pointer-events: none; }
  [part="center"] { left: 50%; top: 50%; width: 8px; height: 8px; }
  [part="handle"] { left: var(--x); top: var(--y); width: 32px; height: 32px; }
  [part="track"] { position: absolute; left: calc(50% - 1px); bottom: 50%; width: 2px; height: var(--length); background: Highlight; transform-origin: bottom; rotate: var(--angle); pointer-events: none; }
  /* The numbers again in the color on Highlight, but only as far as the handle covers them. */
  [part="covered"] { position: absolute; inset: 0; clip-path: circle(16px at var(--x) var(--y)); color: HighlightText; pointer-events: none; }
  /* The number the hand covers stays legible on it, out of range or not. */
  [part="covered"] [part="number"].disabled { color: HighlightText; }
  /* A disabled picker draws its hand in GrayText, and the number it covers in Canvas on it. */
  [part="picker"].disabled :is([part="track"], [part="center"], [part="handle"]) { background: GrayText; }
  [part="picker"].disabled [part="covered"] [part="number"] { color: Canvas; }
  [part="note"] { font-size: .875em; }
  [part="note"]:empty { display: none; }
  [part="mode"] { margin-right: auto; }
`;
var timePickerForced = i`
  @media (forced-colors: active) {
    [part="dial"], [part~="unit"] { border: 1px solid CanvasText; }
    [part="picker"] [part~="current"] { outline: 2px solid Highlight; outline-offset: -2px; }
    [part="track"], [part="center"], [part="handle"] { forced-color-adjust: none; background: Highlight; }
    [part="covered"] { forced-color-adjust: none; color: HighlightText; }
    /* What is disabled in GrayText at full opacity, not dimmed further by the design. */
    :is([part="picker"] button:disabled, [part="dial"][aria-disabled="true"], [part="number"].disabled) { color: GrayText !important; opacity: 1 !important; }
    /* A disabled picker in GrayText throughout, its frames, rings and hand too; its buttons keep
       their own colors, Cancel being enabled. */
    [part="picker"].disabled *:not(h5-button) { color: GrayText !important; border-color: GrayText !important; outline-color: GrayText !important; }
    [part="picker"].disabled :is([part="track"], [part="center"], [part="handle"]) { background: GrayText !important; }
    /* The number the hand covers stays legible on it, out of range or not. */
    [part="covered"] [part="number"].disabled { color: HighlightText !important; }
    [part="picker"].disabled [part="covered"] [part="number"] { color: Canvas !important; }
  }
`;
// designs/compact/pickers/time-picker.json
var time_picker_default = {
  sizes: { default: { padding: 12, headlineSize: 12, headlineLineHeight: 16, headlineGap: 8, unitWidth: 56, unitHeight: 40, unitRadius: 6, unitSize: 24, separator: 16, periodWidth: 40, periodHeight: 52, periodGap: 8, periodSize: 12, dialGap: 12, dial: 200, numberSize: 13, handle: 28, center: 6, track: 2, actionsGap: 12, captionGap: 4, captionSize: 12, panelRadius: 8 } },
  variants: {
    dial: { container: "container", panelOutline: "outline", headline: "on-surface-muted", unit: "fill", unitText: "on-surface", current: "accent-strong", currentText: "on-accent", outline: "outline", period: "on-surface", periodCurrent: "accent-strong", periodCurrentText: "on-accent", dial: "fill", number: "on-surface", hand: "accent-strong", handText: "on-accent" },
    input: { container: "surface", text: "on-surface", outline: "outline-strong", focus: "accent", caption: "on-surface-muted" }
  },
  colors: { error: "error" },
  anatomy: [
    { name: "Panel beside the field", part: "panel", side: "left", ring: true, at: 0.9, variants: ["dial", "input"] },
    { name: "Container", part: "picker", side: "left", ring: true, variants: ["dial", "input"] },
    { name: "Hour and minute", part: "unit", side: "left", variants: ["dial", "input"] },
    { name: "Half of the day", part: "periods", side: "right", variants: ["dial", "input"] },
    { name: "Clock dial", part: "dial", side: "left", ring: true, variants: ["dial"] },
    { name: "Handle", part: "handle", side: "right", variants: ["dial"] },
    { name: "Name of the input", part: "caption", side: "left", variants: ["input"] },
    { name: "Switch between dial and input", part: "mode", side: "bottom", variants: ["dial", "input"] },
    { name: "Cancel and OK", part: "actions", side: "right", ring: true, variants: ["dial", "input"] }
  ],
  measurements: [
    { name: "Padding, top", size: "padding", from: "picker.top", to: "headline.top", side: "left", zone: true, across: "picker", variants: ["dial", "input"] },
    { name: "Padding, left", size: "padding", from: "picker.left", to: "clock.left", side: "bottom", zone: true, across: "picker", variants: ["dial", "input"] },
    { name: "Hour, width", size: "unitWidth", from: "unit.left", to: "unit.right", side: "top", variants: ["dial", "input"] },
    { name: "Hour, height", size: "unitHeight", from: "unit.top", to: "unit.bottom", side: "left", variants: ["dial", "input"] },
    { name: "Half of the day, width", size: "periodWidth", from: "periods.left", to: "periods.right", side: "top", variants: ["dial", "input"] },
    { name: "Gap above the dial", size: "dialGap", from: "clock.bottom", to: "dial.top", side: "left", zone: true, variants: ["dial"] },
    { name: "Dial", size: "dial", from: "dial.top", to: "dial.bottom", side: "left", variants: ["dial"] },
    { name: "Handle", size: "handle", from: "handle.top", to: "handle.bottom", side: "right", variants: ["dial"] },
    { name: "Gap above the actions", size: "actionsGap", from: "dial.bottom", to: "actions.top", side: "left", zone: true, variants: ["dial"] },
    { name: "Hour, corner radius", size: "unitRadius", part: "unit", style: "border-top-left-radius", variants: ["dial", "input"] },
    { name: "Hour font size", size: "unitSize", part: "unit", style: "font-size", variants: ["dial", "input"] },
    { name: "Number font size", size: "numberSize", part: "number", style: "font-size", variants: ["dial"] },
    { name: "Panel, corner radius", size: "panelRadius", part: "panel", style: "border-top-left-radius", variants: ["dial", "input"] }
  ],
  states: {
    enabled: "Default appearance",
    hovered: "Shade of 6 % on the buttons",
    focused: "Focus ring of 2 px on the buttons and the dial, for keyboard focus only. An input: outline of 2 px in accent",
    pressed: "Shade of 12 %",
    disabled: "Numbers and buttons beyond the limits at 45 % opacity"
  }
};

// designs/compact/time-picker.ts
var d22 = time_picker_default.sizes.default;
var { dial, input } = time_picker_default.variants;
var compactTimePickerStyles = [compactPanelStyles(d22.panelRadius, { container: dial.container, outline: dial.panelOutline }), timePickerFrame(d22), i`
  [part="picker"] { background: ${color(dial.container)}; color: ${color(dial.unitText)}; font-family: ${font}; text-align: start; }
  [part="picker"] button { box-sizing: border-box; margin: 0; padding: 0; border: 0; background: transparent; color: inherit; font: inherit; cursor: pointer; }
  [part="picker"] :is(button, [part="dial"]):focus-visible { ${focusRing} }
  [part="picker"] button:disabled { cursor: default; opacity: .45; }
  [part="headline"] { font-weight: 600; color: ${color(dial.headline)}; }

  [part="clock"] { align-items: center; }
  .units { align-items: center; }
  [part="picker"] [part~="unit"] { background: ${color(dial.unit)}; color: ${color(dial.unitText)}; line-height: ${px(d22.unitHeight)}; }
  [part="picker"] button[part~="unit"]:not(:disabled):hover { background: ${tint(color(dial.unit).toString(), 6)}; }
  [part="picker"] [part~="current"][part~="unit"] { background: ${color(dial.current)}; color: ${color(dial.currentText)}; }
  /*
   * Two targets of at least 24 px above each other (WCAG 2.5.8), so the periods are higher than the
   * units.
   */
  [part="periods"] { height: ${px(d22.periodHeight)}; border: 1px solid ${color(dial.outline)}; overflow: hidden; }
  [part="picker"] [part~="period"] { color: ${color(dial.period)}; }
  [part="picker"] [part~="period"] + [part~="period"] { border-top: 1px solid ${color(dial.outline)}; }
  [part="picker"] [part~="period"]:not(:disabled):hover { background: ${tint("transparent", 6)}; }
  [part="picker"] [part~="period"][part~="current"] { background: ${color(dial.periodCurrent)}; color: ${color(dial.periodCurrentText)}; }

  [part="dial"] { background: ${color(dial.dial)}; color: ${color(dial.number)}; }
  [part="dial"][aria-disabled="true"] { opacity: .45; }
  [part="number"] { line-height: 20px; }
  [part="number"].disabled { opacity: .45; }
  [part="center"], [part="handle"] { background: ${color(dial.hand)}; }
  [part="track"] { background: ${color(dial.hand)}; }
  [part="covered"] { color: ${color(dial.handText)}; }

  [part="picker"].input [part~="unit"] { background: ${color(input.container)}; color: ${color(input.text)}; box-shadow: inset 0 0 0 1px ${color(input.outline)}; }
  [part="picker"].input [part~="unit"]:focus { box-shadow: inset 0 0 0 2px ${color(input.focus)}; }
  [part="picker"].input [part~="unit"].invalid { box-shadow: inset 0 0 0 2px ${color(time_picker_default.colors.error)}; }
  [part="caption"] { color: ${color(input.caption)}; }
  [part="note"] { color: ${color(time_picker_default.colors.error)}; }

  [part="actions"] { display: flex; align-items: center; justify-content: flex-end; gap: 8px; }
  [part="mode"] { margin-inline-end: auto; }
  ${timePickerForced}
`];
var compactTimePickerIcons = { clock: icons.clock, keyboard: icons.keyboard };

// designs/compact/values/field-time.ts
var d23 = field_time_default.sizes.default;
var fieldTime = {
  icons: { open: icons.clock, ...iconRoles("clear"), ...compactTimePickerIcons },
  options: { buttons: compactPickerButtons },
  styles: [compactFieldStyles(d23, { ...field_time_default.colors, ...field_time_default.variants.outlined }), compactSideStyles(d23, field_time_default.colors), compactPickerFieldStyles(field_time_default.colors), ...compactTimePickerStyles]
};
// designs/compact/values/field-color.json
var field_color_default = {
  sizes: { default: { height: 32, padding: 10, radius: 8, outline: 1, outlineFocus: 2, fontSize: 14, lineHeight: 20, labelSize: 12, labelLineHeight: 16, labelGap: 4, supportSize: 12, supportLineHeight: 16, supportGap: 4, swatch: 16, swatchTarget: 24, swatchGap: 8, swatchRadius: 4, icon: 16, iconTarget: 24, iconGap: 8 } },
  variants: {
    outlined: { container: "surface", outline: "outline-strong" }
  },
  colors: { input: "on-surface", label: "on-surface", supporting: "on-surface-muted", swatch: "outline-strong", hover: "on-surface-muted", focus: "accent", error: "error", icon: "on-surface-muted" },
  picker: "color-picker",
  anatomy: [
    { name: "Container", part: "field", side: "left", ring: true, variants: ["outlined"] },
    { name: "Label text", part: "label", side: "top", variants: ["outlined"] },
    { name: "Input text", part: "input", side: "bottom", at: 0.8, variants: ["outlined"] },
    { name: "Supporting text", part: "support", side: "right", variants: ["outlined"] },
    { name: "Color button", part: "swatch", side: "top", variants: ["outlined"] }
  ],
  measurements: [
    { name: "Left padding", size: "padding", from: "field.left", to: "input.content.left", side: "top", zone: true, variants: ["outlined"] },
    { name: "Gap to color", size: "swatchGap", from: "input.content.right", to: "swatch.left", side: "top", zone: true, variants: ["outlined"] },
    { name: "Right padding", size: "padding", from: "swatch.right", to: "field.right", side: "top", zone: true, variants: ["outlined"] },
    { name: "Color", size: "swatch", from: "swatch.left", to: "swatch.right", side: "top", variants: ["outlined"] },
    { name: "Height", size: "height", from: "field.top", to: "field.bottom", side: "left", variants: ["outlined"] },
    { name: "Label line height", size: "labelLineHeight", from: "label.top", to: "label.bottom", side: "left", variants: ["outlined"] },
    { name: "Gap to label", size: "labelGap", from: "label.bottom", to: "field.top", side: "right", zone: true, variants: ["outlined"] },
    { name: "Supporting text line height", size: "supportLineHeight", from: "support.content.top", to: "support.content.bottom", side: "left", variants: ["outlined"] },
    { name: "Gap to supporting text", size: "supportGap", from: "field.bottom", to: "support.content.top", side: "right", zone: true, across: "support", variants: ["outlined"] },
    { name: "Corner radius", size: "radius", part: "field", style: "border-top-left-radius", variants: ["outlined"] },
    { name: "Color corner radius", size: "swatchRadius", part: "swatch", style: "border-top-left-radius", variants: ["outlined"] },
    { name: "Input font size", size: "fontSize", part: "input", style: "font-size", variants: ["outlined"] },
    { name: "Input line height", size: "lineHeight", part: "input", style: "line-height", variants: ["outlined"] },
    { name: "Label font size", size: "labelSize", part: "label", style: "font-size", variants: ["outlined"] },
    { name: "Supporting text font size", size: "supportSize", part: "support", style: "font-size", variants: ["outlined"] }
  ],
  states: {
    enabled: "Default appearance. The label always stands above the field",
    hovered: "Stronger outline",
    focused: "Outline of 2 px in accent. Focus ring of 2 px on the color button, for keyboard focus only",
    error: "Outline and message in the error color",
    disabled: "The whole component at 45 % opacity"
  }
};

// components/shared/pickers/color-picker/frame.ts
var colorPickerFrame = (d, fieldHeight) => i`
  [part="panel"] {
    ${dropdown} padding: 0;
    width: ${px(d.panelWidth)}; max-height: calc(50dvh - ${px(fieldHeight / 2 + 4)}); border-radius: ${px(d.panelRadius)};
  }
  [part="picker"] { box-sizing: border-box; padding: ${px(d.padding)}; }
  [part="models"] { display: flex; margin-bottom: ${px(d.modelGap)}; }
  [part~="model"] {
    flex: 1; box-sizing: border-box; margin: 0; padding: 0; background: transparent; font: inherit; font-size: ${px(d.modelSize)}; font-weight: 500;
    cursor: pointer;
  }
  .slider { display: flex; flex-wrap: wrap; align-items: center; justify-content: space-between; }
  .number { display: flex; align-items: center; gap: 4px; }
  [part="number"] {
    box-sizing: border-box; width: ${px(d.numberWidth)}; height: ${px(d.numberHeight)}; margin: 0; background: transparent; font: inherit;
    text-align: end; outline: none; -moz-appearance: textfield;
  }
  [part="number"]::-webkit-inner-spin-button { margin: 0; }
  [part="footer"] { display: flex; align-items: center; gap: ${px(d.footerGap)}; margin-top: ${px(d.footerGap)}; }
  [part="preview"] { flex: none; box-sizing: border-box; width: ${px(d.preview)}; height: ${px(d.preview)}; }
  [part="hex"] { font-variant-numeric: tabular-nums; }
  [part="actions"] { display: flex; align-items: center; gap: 8px; margin-left: auto; }
  [part="slider"] { appearance: none; width: 100%; margin: 0; cursor: pointer; outline: none; }
`;
var colorPickerHeadless = i`
  [part="picker"] { display: flex; flex-direction: column; gap: 4px; width: 280px; }
  [part="picker"].disabled { color: GrayText; }
  [part="models"] { display: flex; }
  [part~="model"] { flex: 1; min-height: 24px; margin: 0; font: inherit; }
  [part~="model"][part~="current"] { font-weight: bold; text-decoration: underline; }
  .slider { display: flex; flex-wrap: wrap; align-items: center; justify-content: space-between; }
  .number { display: flex; align-items: center; gap: 4px; }
  [part="number"] { box-sizing: border-box; width: 4em; min-height: 24px; font: inherit; }
  [part="slider"] { width: 100%; min-height: 24px; margin: 0; }
  [part="footer"] { display: flex; align-items: center; gap: 8px; }
  [part="preview"] { flex: none; box-sizing: border-box; width: 24px; height: 24px; border: 1px solid currentColor; forced-color-adjust: none; }
  [part="preview"].empty { background: linear-gradient(to top right, transparent calc(50% - 1px), currentColor 50%, transparent calc(50% + 1px)); }
  [part="footer"] [part="actions"] { margin: 0 0 0 auto; }
`;
var colorPickerForced = i`
  @media (forced-colors: active) {
    [part~="model"][part~="current"] { outline: 2px solid Highlight; outline-offset: -2px; }
    /* The ring of a track in the color of the text: the slider keeps its own colors. */
    [part="slider"] { --track-ring: CanvasText; }
    /* A disabled picker in GrayText at full opacity, not dimmed further by the design. */
    [part="picker"].disabled { color: GrayText !important; opacity: 1 !important; }
    /* Its buttons keep their own colors, Cancel being enabled. */
    [part="picker"].disabled *:not(h5-button) { color: GrayText !important; border-color: GrayText !important; outline-color: GrayText !important; }
    /* Its handles, which each design draws where forced colors do not reach, in GrayText set off
       by Canvas: one rule per engine, as one unknown name makes a whole rule invalid. */
    [part="picker"].disabled [part="slider"]::-webkit-slider-thumb { background: GrayText !important; border-color: Canvas !important; }
    [part="picker"].disabled [part="slider"]::-moz-range-thumb { background: GrayText !important; border-color: Canvas !important; }
    /* Its tracks in GrayText, not in the colors they pick from: each design draws them from the
       --track the slider sets inline, which only an important rule overrides. */
    [part="picker"].disabled [part="slider"] { --track: linear-gradient(GrayText, GrayText) !important; --track-ring: GrayText; }
  }
`;

// components/values/field-color/frame.ts
var fieldColorFrame = (d) => i`
  [part="field"] { anchor-name: --field; }
  [part="button"] { padding: ${px((d.iconTarget - d.swatch) / 2)}; }
  [part="button"]:focus-visible { outline: none; }
  [part="swatch"] { display: block; box-sizing: border-box; width: ${px(d.swatch)}; height: ${px(d.swatch)}; }
`;
var fieldColorHeadless = [tooltipHeadless, fieldHeadless, panelHeadless, colorPickerHeadless, i`
  [part="swatch"] { display: block; box-sizing: border-box; width: 18px; height: 18px; border: 1px solid currentColor; forced-color-adjust: none; }
  [part="swatch"].empty { background: linear-gradient(to top right, transparent calc(50% - 1px), currentColor 50%, transparent calc(50% + 1px)); }
`];
// designs/compact/pickers/color-picker.json
var color_picker_default = {
  sizes: { default: { padding: 12, labelSize: 12, labelLineHeight: 16, sliderHeight: 24, sliderGap: 4, track: 8, handle: 16, panelWidth: 240, panelRadius: 8, modelHeight: 24, modelInset: 2, modelRadius: 6, modelSize: 12, modelGap: 8, numberWidth: 48, numberHeight: 24, numberRadius: 4, preview: 16, previewRadius: 4, footerGap: 8 } },
  variants: {
    picker: { container: "container", outline: "outline", label: "on-surface", handle: "surface", handleOutline: "on-surface", models: "fill", modelCurrent: "raised", number: "on-surface", numberOutline: "outline-strong", numberFocus: "accent" }
  },
  anatomy: [
    { name: "Panel beside the field", part: "panel", side: "left", ring: true },
    { name: "Container", part: "picker", side: "left", ring: true },
    { name: "Switch between the color models", part: "models", side: "top" },
    { name: "Slider", part: "slider", side: "right" },
    { name: "Value as a number", part: "number", side: "right" },
    { name: "Chosen color", part: "preview", side: "bottom" },
    { name: "Cancel and OK", part: "actions", side: "right", ring: true }
  ],
  measurements: [
    { name: "Padding, left", size: "padding", from: "picker.left", to: "slider.left", side: "bottom", zone: true, across: "picker" },
    { name: "Padding, right", size: "padding", from: "slider.right", to: "picker.right", side: "bottom", zone: true, across: "picker" },
    { name: "Slider height", size: "sliderHeight", from: "slider.top", to: "slider.bottom", side: "left" },
    { name: "Label font size", size: "labelSize", part: "picker", style: "font-size" },
    { name: "Label line height", size: "labelLineHeight", part: "picker", style: "line-height" },
    { name: "Model switch, height", size: "modelHeight", from: "models.top", to: "models.bottom", side: "left" },
    { name: "Number, width", size: "numberWidth", from: "number.left", to: "number.right", side: "top" },
    { name: "Number, height", size: "numberHeight", from: "number.top", to: "number.bottom", side: "right" },
    { name: "Chosen color", size: "preview", from: "preview.left", to: "preview.right", side: "bottom" },
    { name: "Panel, width", size: "panelWidth", from: "panel.left", to: "panel.right", side: "bottom" },
    { name: "Panel, corner radius", size: "panelRadius", part: "panel", style: "border-top-left-radius" }
  ],
  states: {
    enabled: "Default appearance",
    focused: "Focus ring of 2 px on the handle of the slider or on the model that has the keyboard focus, for keyboard focus only. A number: outline of 2 px in accent",
    disabled: "The whole component at 45 % opacity"
  }
};

// designs/compact/color-picker.ts
var d24 = color_picker_default.sizes.default;
var c11 = color_picker_default.variants.picker;
var track = `box-sizing: border-box; height: ${px(d24.track)}; border-radius: ${px(d24.track / 2)}; background: var(--track);
  box-shadow: inset 0 0 0 1px var(--track-ring, ${color(c11.outline)});`;
var thumb = `appearance: none; box-sizing: border-box; width: ${px(d24.handle)}; height: ${px(d24.handle)}; border: 2px solid ${color(c11.handleOutline)};
  border-radius: 50%; background: ${color(c11.handle)};`;
var parts = [["-webkit-slider-runnable-track", "-webkit-slider-thumb"], ["-moz-range-track", "-moz-range-thumb"]].map(([line, handle]) => `
  [part="slider"]::${line} { ${track} }
  [part="slider"]::${handle} { ${thumb} }
  [part="slider"]:focus-visible::${handle} { ${focusRing} }`).join("");
var compactColorPickerStyles = (fieldHeight) => [i`
  ${colorPickerFrame(d24, fieldHeight)}
  [part="panel"] {
    background: ${color(c11.container)}; color: ${color(c11.label)};
    box-shadow: inset 0 0 0 1px ${color(c11.outline)}, 0 4px 16px rgb(0 0 0 / .16);
    font-size: ${px(d24.labelSize)}; line-height: ${px(d24.labelLineHeight)};
  }
  ${panelForced}
  [part="picker"] { color: ${color(c11.label)}; font-size: ${px(d24.labelSize)}; line-height: ${px(d24.labelLineHeight)}; }
  [part="picker"].disabled { opacity: .45; }
  [part="models"] { padding: ${px(d24.modelInset)}; border-radius: ${px(d24.modelRadius)}; background: ${color(c11.models)}; }
  [part~="model"] {
    height: ${px(d24.modelHeight - 2 * d24.modelInset)}; border: 0; border-radius: ${px(d24.modelRadius - d24.modelInset)}; color: inherit;
  }
  [part~="model"]:not(:disabled, [part~="current"]):hover { background: ${tint("transparent", 6)}; }
  [part~="model"][part~="current"] { background: ${color(c11.modelCurrent)}; box-shadow: 0 1px 2px rgb(0 0 0 / .16); }
  [part~="model"]:focus-visible { ${focusRing} }
  [part="number"] {
    padding: 0 4px; border: 0; border-radius: ${px(d24.numberRadius)}; box-shadow: inset 0 0 0 1px ${color(c11.numberOutline)}; color: ${color(c11.number)};
  }
  [part="number"]:focus { box-shadow: inset 0 0 0 2px ${color(c11.numberFocus)}; }
  [part="preview"] { border-radius: ${px(d24.previewRadius)}; border: 1px solid ${color(c11.outline)}; forced-color-adjust: none; }
  [part="preview"].empty { background: linear-gradient(to top right, transparent calc(50% - 1px), ${color(c11.outline)} 50%, transparent calc(50% + 1px)); }
  ${colorPickerForced}
  .slider + .slider { margin-top: ${px(d24.sliderGap)}; }
  [part="slider"] {
    height: ${px(d24.sliderHeight)}; background: none; forced-color-adjust: none;
  }
  [part="slider"]::-webkit-slider-thumb { margin-top: ${px((d24.track - d24.handle) / 2)}; }
`, r(parts)];

// designs/compact/values/field-color.ts
var d25 = field_color_default.sizes.default;
var fieldColor = {
  icons: iconRoles("clear"),
  options: { buttons: compactPickerButtons },
  styles: [compactFieldStyles(d25, { ...field_color_default.colors, ...field_color_default.variants.outlined }), compactSideStyles(d25, field_color_default.colors), fieldColorFrame(d25), i`
    /* The corners of button and swatch, the focus ring around the swatch. */
    [part="button"] { border-radius: ${px(d25.swatchRadius)}; }
    [part="button"]:focus-visible [part="swatch"] { ${focusRing} }
    [part="swatch"] {
      border-radius: ${px(d25.swatchRadius)}; border: 1px solid ${color(field_color_default.colors.swatch)}; forced-color-adjust: none;
    }
    /* No color: empty, struck through. */
    [part="swatch"].empty { background: linear-gradient(to top right, transparent calc(50% - 1px), ${color(field_color_default.colors.swatch)} 50%, transparent calc(50% + 1px)); }
  `, ...compactColorPickerStyles(d25.height)]
};
// designs/compact/values/field-date-range.json
var field_date_range_default = {
  sizes: { default: { height: 32, padding: 10, radius: 8, outline: 1, outlineFocus: 2, fontSize: 14, lineHeight: 20, labelSize: 12, labelLineHeight: 16, labelGap: 4, supportSize: 12, supportLineHeight: 16, supportGap: 4, icon: 16, iconTarget: 24, iconGap: 8, separatorGap: 6 } },
  variants: {
    outlined: { container: "surface", outline: "outline-strong" }
  },
  colors: { input: "on-surface", label: "on-surface", supporting: "on-surface-muted", hover: "on-surface-muted", focus: "accent", error: "error", icon: "on-surface-muted" },
  minTouchTarget: 24,
  picker: "date-range",
  anatomy: [
    { name: "Container", part: "field", side: "left", ring: true, variants: ["outlined"] },
    { name: "Label text", part: "label", side: "top", variants: ["outlined"] },
    { name: "Start date", part: "start", side: "bottom", at: 0.5, variants: ["outlined"] },
    { name: "End date", part: "end", side: "bottom", at: 0.5, variants: ["outlined"] },
    { name: "Supporting text", part: "support", side: "right", variants: ["outlined"] },
    { name: "Button", part: "icon", side: "top", variants: ["outlined"] }
  ],
  measurements: [
    { name: "Left padding", size: "padding", from: "field.left", to: "input.content.left", side: "top", zone: true, variants: ["outlined"] },
    { name: "Right padding", size: "padding", from: "icon.right", to: "field.right", side: "top", zone: true, variants: ["outlined"] },
    { name: "Icon", size: "icon", from: "icon.left", to: "icon.right", side: "top", variants: ["outlined"] },
    { name: "Height", size: "height", from: "field.top", to: "field.bottom", side: "left", variants: ["outlined"] },
    { name: "Label line height", size: "labelLineHeight", from: "label.top", to: "label.bottom", side: "left", variants: ["outlined"] },
    { name: "Gap to label", size: "labelGap", from: "label.bottom", to: "field.top", side: "right", zone: true, variants: ["outlined"] },
    { name: "Supporting text line height", size: "supportLineHeight", from: "support.content.top", to: "support.content.bottom", side: "left", variants: ["outlined"] },
    { name: "Corner radius", size: "radius", part: "field", style: "border-top-left-radius", variants: ["outlined"] },
    { name: "Input font size", size: "fontSize", part: "input", style: "font-size", variants: ["outlined"] },
    { name: "Label font size", size: "labelSize", part: "label", style: "font-size", variants: ["outlined"] }
  ],
  states: {
    enabled: "Default appearance. The label always stands above the field",
    hovered: "Stronger outline",
    focused: "Outline of 2 px in accent. Focus ring of 2 px on the button, for keyboard focus only",
    error: "Outline and message in the error color",
    disabled: "The whole component at 45 % opacity"
  }
};

// components/values/field-date-range/frame.ts
var fieldDateRangeFrame = (d) => i`
  .control { display: flex; }
  .control input {
    flex: 1; width: 0; min-width: 0; margin: 0; padding: 0; border: 0; outline: 0; background: transparent;
    font: inherit; line-height: inherit; color: inherit;
  }
  [part="separator"] { flex: none; padding: 0 ${px(d.separatorGap)}; }
`;
var fieldDateRangeHeadless = [tooltipHeadless, fieldHeadless, pickerButtonHeadless, panelHeadless, calendarHeadless, i`
  .control { display: flex; align-items: center; gap: 4px; }
  .control input { flex: 1; width: 0; min-width: 0; margin: 0; padding: 0; border: 0; outline: 0; background: transparent; font: inherit; color: inherit; }
`];
// designs/compact/pickers/date-range.json
var date_range_default = {
  sizes: { default: { padding: 8, header: 28, title: 14, cell: 28, day: 28, dayRadius: 6, daySize: 13, weekdaySize: 12, icon: 16, panelRadius: 8 } },
  variants: {
    range: { container: "container", outline: "outline", text: "on-surface", weekday: "on-surface-muted", selected: "accent-strong", selectedText: "on-accent", today: "outline-strong", range: "accent" }
  },
  anatomy: [
    { name: "Panel beside the field", part: "panel", side: "left", ring: true, at: 0.9 },
    { name: "Container", part: "picker", side: "left", ring: true },
    { name: "Month and year, with previous and next month", part: "title", side: "top" },
    { name: "Weekday", part: "weekday", side: "right" },
    { name: "Start and end", part: "selected", side: "bottom" },
    { name: "Days in the range", part: "between", side: "right" }
  ],
  measurements: [
    { name: "Padding, left", size: "padding", from: "picker.left", to: "calendar.left", side: "bottom", zone: true, across: "picker" },
    { name: "Padding, right", size: "padding", from: "calendar.right", to: "picker.right", side: "bottom", zone: true, across: "picker" },
    { name: "Padding, top", size: "padding", from: "picker.top", to: "header.top", side: "left", zone: true, across: "picker" },
    { name: "Header", size: "header", from: "header.top", to: "header.bottom", side: "left" },
    { name: "Weekdays", size: "cell", from: "weekday.top", to: "weekday.bottom", side: "left" },
    { name: "Day, width", size: "day", from: "selected.left", to: "selected.right", side: "top" },
    { name: "Day, height", size: "day", from: "selected.top", to: "selected.bottom", side: "right" },
    { name: "Day corner radius", size: "dayRadius", part: "selected", style: "border-top-left-radius" },
    { name: "Day font size", size: "daySize", part: "day", style: "font-size" },
    { name: "Weekday font size", size: "weekdaySize", part: "weekday", style: "font-size" },
    { name: "Month and year font size", size: "title", part: "title", style: "font-size" },
    { name: "Panel, corner radius", size: "panelRadius", part: "panel", style: "border-top-left-radius" }
  ],
  states: {
    enabled: "Default appearance. The days from start to end in a light shade of the color of the range (16 %)",
    hovered: "Shade of 6 % on buttons and days. Until the end is chosen: the range up to the day under the pointer",
    focused: "Focus ring of 2 px on the buttons and on a day, for keyboard focus only. Until the end is chosen: the range up to the active day",
    pressed: "Shade of 12 %",
    disabled: "Days beyond the limits at 38 % opacity"
  }
};

// designs/compact/date-range.ts
var d26 = date_range_default.sizes.default;
var c12 = date_range_default.variants.range;
var compactDateRangeStyles = [compactPanelStyles(d26.panelRadius, c12), baseCompactCalendarStyles(d26, c12), i`
  /* The range: a light shade of its color. */
  [part~="cell"]:is([part~="start"], [part~="between"], [part~="end"]) { background: color-mix(in srgb, ${color(c12.range)} 16%, ${color(c12.container)}); }
  [part~="cell"][part~="start"] { border-radius: ${px(d26.dayRadius)} 0 0 ${px(d26.dayRadius)}; }
  [part~="cell"][part~="end"] { border-radius: 0 ${px(d26.dayRadius)} ${px(d26.dayRadius)} 0; }
  ${dateRangeForced(3)}
`];

// designs/compact/values/field-date-range.ts
var d27 = field_date_range_default.sizes.default;
var fieldDateRange = {
  icons: { open: icons.calendar, ...iconRoles("clear"), ...compactCalendarIcons },
  styles: [compactFieldStyles(d27, { ...field_date_range_default.colors, ...field_date_range_default.variants.outlined }), compactSideStyles(d27, field_date_range_default.colors), compactPickerFieldStyles(field_date_range_default.colors), fieldDateRangeFrame(d27), i`
    :host { width: 260px; }
    .control { align-items: center; }
    .control input::placeholder { color: ${color(field_date_range_default.colors.supporting)}; opacity: 1; }
    [part="separator"] { color: ${color(field_date_range_default.colors.supporting)}; }
  `, ...compactDateRangeStyles]
};
// designs/compact/values/select.json
var select_default = {
  sizes: { default: { height: 32, padding: 10, radius: 8, outline: 1, outlineFocus: 2, fontSize: 14, lineHeight: 20, labelSize: 12, labelLineHeight: 16, labelGap: 4, supportSize: 12, supportLineHeight: 16, supportGap: 4, icon: 20, iconGap: 8 } },
  variants: {
    outlined: { container: "surface", outline: "outline-strong" }
  },
  colors: { input: "on-surface", label: "on-surface", supporting: "on-surface-muted", icon: "on-surface-muted", hover: "on-surface-muted", focus: "accent", error: "error" },
  picker: "option-list",
  anatomy: [
    { name: "Container", part: "field", side: "left", ring: true, variants: ["outlined"] },
    { name: "Label text", part: "label", side: "top", variants: ["outlined"] },
    { name: "Input text", part: "control", side: "bottom", at: 0.8, variants: ["outlined"] },
    { name: "Supporting text", part: "support", side: "right", variants: ["outlined"] },
    { name: "Trailing icon", part: "icon", side: "top", variants: ["outlined"] }
  ],
  measurements: [
    { name: "Left padding", size: "padding", from: "field.left", to: "control.content.left", side: "top", zone: true, variants: ["outlined"] },
    { name: "Gap to icon", size: "iconGap", from: "control.content.right", to: "icon.left", side: "top", zone: true, variants: ["outlined"] },
    { name: "Right padding", size: "padding", from: "icon.right", to: "field.right", side: "top", zone: true, variants: ["outlined"] },
    { name: "Icon", size: "icon", from: "icon.left", to: "icon.right", side: "top", variants: ["outlined"] },
    { name: "Height", size: "height", from: "field.top", to: "field.bottom", side: "left", variants: ["outlined"] },
    { name: "Label line height", size: "labelLineHeight", from: "label.top", to: "label.bottom", side: "left", variants: ["outlined"] },
    { name: "Gap to label", size: "labelGap", from: "label.bottom", to: "field.top", side: "right", zone: true, variants: ["outlined"] },
    { name: "Supporting text line height", size: "supportLineHeight", from: "support.content.top", to: "support.content.bottom", side: "left", variants: ["outlined"] },
    { name: "Gap to supporting text", size: "supportGap", from: "field.bottom", to: "support.content.top", side: "right", zone: true, across: "support", variants: ["outlined"] },
    { name: "Corner radius", size: "radius", part: "field", style: "border-top-left-radius", variants: ["outlined"] },
    { name: "Input font size", size: "fontSize", part: "control", style: "font-size", variants: ["outlined"] },
    { name: "Input line height", size: "lineHeight", part: "control", style: "line-height", variants: ["outlined"] },
    { name: "Label font size", size: "labelSize", part: "label", style: "font-size", variants: ["outlined"] },
    { name: "Supporting text font size", size: "supportSize", part: "support", style: "font-size", variants: ["outlined"] }
  ],
  states: {
    enabled: "Default appearance. The label always stands above the field",
    hovered: "Stronger outline",
    focused: "Outline of 2 px in accent",
    error: "Outline and message in the error color",
    disabled: "The whole component at 45 % opacity"
  }
};

// components/values/select/frame.ts
var selectFrame = (d) => i`
  [part="field"] { anchor-name: --field; cursor: pointer; }
  .control { display: flex; align-items: center; user-select: none; }
  [part="icon"] { width: ${px(d.icon)}; height: ${px(d.icon)}; pointer-events: none; }
`;
var selectHeadless = [fieldHeadless, optionListHeadless, i`
  [part="field"] { cursor: pointer; }
  .control { display: flex; align-items: center; user-select: none; }
  .control span { overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  [part="field"]::after { content: "▾"; grid-row: 2; grid-column: 5; width: 24px; text-align: center; pointer-events: none; }
`];

// designs/compact/values/select.ts
var d28 = select_default.sizes.default;
var select = {
  icons: iconRoles("expand", "collapse"),
  styles: [compactFieldStyles(d28, { ...select_default.colors, ...select_default.variants.outlined }), selectFrame(d28), i`
    .control { padding-right: ${px(d28.iconGap)}; }
    /* A press on the label only moves the focus, as with a native select. */
    [part="label"] { pointer-events: none; }
    [part="icon"] { flex: none; margin-right: ${px(d28.padding)}; fill: ${color(select_default.colors.icon)}; }
  `, compactOptionListStyles(d28.height)]
};
// designs/compact/values/field-option.json
var field_option_default = {
  sizes: { default: { height: 32, padding: 10, radius: 8, outline: 1, outlineFocus: 2, fontSize: 14, lineHeight: 20, labelSize: 12, labelLineHeight: 16, labelGap: 4, supportSize: 12, supportLineHeight: 16, supportGap: 4, icon: 20, iconGap: 8, chipHeight: 20, chipRadius: 4, chipGap: 4, chipIcon: 16, iconTarget: 24 } },
  variants: {
    outlined: { container: "surface", outline: "outline-strong" }
  },
  colors: { input: "on-surface", label: "on-surface", supporting: "on-surface-muted", icon: "on-surface-muted", hover: "on-surface-muted", focus: "accent", error: "error", chip: "fill", chipText: "on-surface" },
  picker: "option-list",
  anatomy: [
    { name: "Container", part: "field", side: "left", ring: true, variants: ["outlined"] },
    { name: "Label text", part: "label", side: "top", variants: ["outlined"] },
    { name: "Input text", part: "input", side: "bottom", at: 0.8, variants: ["outlined"] },
    { name: "Supporting text", part: "support", side: "right", variants: ["outlined"] },
    { name: "Trailing icon", part: "button", side: "top", variants: ["outlined"] },
    { name: "Chosen value", part: "chip", side: "top", variants: ["multiple"] }
  ],
  measurements: [
    { name: "Left padding", size: "padding", from: "field.left", to: "input.content.left", side: "top", zone: true, variants: ["outlined"] },
    { name: "Gap to icon", size: "iconGap", from: "input.content.right", to: "button.left", side: "top", zone: true, variants: ["outlined"] },
    { name: "Right padding", size: "padding", from: "button.right", to: "field.right", side: "top", zone: true, variants: ["outlined"] },
    { name: "Icon", size: "icon", from: "button.left", to: "button.right", side: "top", variants: ["outlined"] },
    { name: "Height", size: "height", from: "field.top", to: "field.bottom", side: "left", variants: ["outlined"] },
    { name: "Label line height", size: "labelLineHeight", from: "label.top", to: "label.bottom", side: "left", variants: ["outlined"] },
    { name: "Gap to label", size: "labelGap", from: "label.bottom", to: "field.top", side: "right", zone: true, variants: ["outlined"] },
    { name: "Supporting text line height", size: "supportLineHeight", from: "support.content.top", to: "support.content.bottom", side: "left", variants: ["outlined"] },
    { name: "Gap to supporting text", size: "supportGap", from: "field.bottom", to: "support.content.top", side: "right", zone: true, across: "support", variants: ["outlined"] },
    { name: "Corner radius", size: "radius", part: "field", style: "border-top-left-radius", variants: ["outlined"] },
    { name: "Input font size", size: "fontSize", part: "input", style: "font-size", variants: ["outlined"] },
    { name: "Input line height", size: "lineHeight", part: "input", style: "line-height", variants: ["outlined"] },
    { name: "Label font size", size: "labelSize", part: "label", style: "font-size", variants: ["outlined"] },
    { name: "Supporting text font size", size: "supportSize", part: "support", style: "font-size", variants: ["outlined"] },
    { name: "Chosen value, height", size: "chipHeight", from: "chip.top", to: "chip.bottom", side: "left", variants: ["multiple"] },
    { name: "Chosen value, corner radius", size: "chipRadius", part: "chip", style: "border-top-left-radius", variants: ["multiple"] }
  ],
  states: {
    enabled: "Default appearance. The label always stands above the field",
    hovered: "Stronger outline",
    focused: "Outline of 2 px in accent",
    error: "Outline and message in the error color",
    disabled: "The whole component at 45 % opacity"
  }
};

// components/values/field-option/frame.ts
var fieldOptionFrame = (d) => i`
  [part="field"] { anchor-name: --field; }
  .control { text-overflow: ellipsis; }
  :host([multiple]) [part="field"] { flex-wrap: wrap; gap: ${px(d.chipGap)}; box-sizing: border-box; height: auto; min-height: ${px(d.height)}; }
  :host([multiple]) :is([part="leading"], .trailing) { position: absolute; top: 50%; transform: translateY(-50%); margin: 0; }
  :host([multiple]) [part="leading"] { left: ${px(d.padding)}; }
  :host([multiple]) .trailing { right: ${px(d.padding - (d.iconTarget - d.icon) / 2)}; }
  :host([multiple]) .control { flex: 1 1 64px; width: auto; min-width: 64px; }
  [part="chips"] { display: contents; }
  [part="chip"] {
    display: inline-flex; align-items: center; gap: 2px; box-sizing: border-box; max-width: 100%; height: ${px(d.chipHeight)};
    border-radius: ${px(d.chipRadius)}; cursor: pointer;
  }
  [part="chip-label"] { overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  [part="remove"] { flex: none; width: ${px(d.chipIcon)}; height: ${px(d.chipIcon)}; fill: currentColor; }
`;
var optionFieldHeadless = [tooltipHeadless, fieldHeadless, optionListHeadless, i`
  .trailing > [part="button"] { display: flex; align-items: center; justify-content: center; width: 24px; height: 24px; cursor: pointer; }
  .trailing > [part="button"]::before { content: "▾"; }
  :host([multiple]) [part="field"]::before { grid-row: 2 / 4; }
  :host([multiple]) :is([part="leading"], .trailing) { grid-row: 2 / 4; }
  :host([multiple]) [part="field"] > .control { grid-row: 3; }
  [part="chips"] { grid-row: 2; grid-column: 2 / 5; display: flex; flex-wrap: wrap; gap: 4px; min-width: 0; padding: 4px 4px 0; }
  [part="chips"]:empty, [part="chips"][hidden] { display: none; }
`];
var fieldOptionHeadless = [optionFieldHeadless, i`
  [part="chip"] {
    display: inline-flex; align-items: center; gap: 4px; box-sizing: border-box; max-width: 100%; min-height: 24px; padding: 0 4px;
    border: 1px solid currentColor; border-radius: 2px; cursor: pointer;
  }
  [part="chip-label"] { overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  [part="remove"] { display: none; }
  [part="chip"]::after { content: "×"; }
`];

// designs/compact/values/field-option.ts
var d29 = field_option_default.sizes.default;
var fieldOption = {
  icons: iconRoles("expand", "collapse", "remove", "clear"),
  styles: [compactFieldStyles(d29, { ...field_option_default.colors, ...field_option_default.variants.outlined }), compactSideStyles(d29, field_option_default.colors), fieldOptionFrame(d29), i`
    /* With multiple: the spaces of the field and the input. */
    :host([multiple]) [part="field"] {
      padding: ${px((d29.height - d29.chipHeight) / 2)} var(--end) ${px((d29.height - d29.chipHeight) / 2)} calc(${px((d29.height - d29.chipHeight) / 2)} + var(--leading));
    }
    :host([multiple]) .control { height: ${px(d29.chipHeight)}; padding: 0 0 0 ${px(d29.padding - (d29.height - d29.chipHeight) / 2)}; }
    [part="chip"] {
      padding: 0 2px 0 6px; background: ${color(field_option_default.colors.chip)}; color: ${color(field_option_default.colors.chipText)}; font-size: 12px; line-height: 16px;
    }
    [part="chip"]:hover { background: color-mix(in srgb, ${color(field_option_default.colors.chipText)} 10%, ${color(field_option_default.colors.chip)}); }
    ${valueChipForced}
  `, compactOptionListStyles(d29.height)]
};
// designs/compact/values/area-chip.json
var area_chip_default = {
  sizes: {
    default: { height: 32, padding: 10, radius: 8, outline: 1, outlineFocus: 2, fontSize: 14, lineHeight: 20, labelSize: 12, labelLineHeight: 16, labelGap: 4, supportSize: 12, supportLineHeight: 16, supportGap: 4, icon: 20, iconGap: 8, chipGap: 4, iconTarget: 24 }
  },
  variants: {
    outlined: { container: "surface", outline: "outline-strong" }
  },
  colors: { input: "on-surface", label: "on-surface", supporting: "on-surface-muted", icon: "on-surface-muted", hover: "on-surface-muted", focus: "accent", error: "error" },
  picker: "option-list",
  anatomy: [
    { name: "Container", part: "field", side: "left", ring: true },
    { name: "Label text", part: "label", side: "top" },
    { name: "Input text", part: "input", side: "bottom", at: 0.8 },
    { name: "Supporting text", part: "support", side: "right" },
    { name: "Button that opens the list", part: "button", side: "top" },
    { name: "Chosen value: a removable chip in the field, see Chip", part: "chip", side: "bottom" }
  ],
  measurements: [
    { name: "Left padding", size: "padding", from: "field.left", to: "input.content.left", side: "top", zone: true },
    { name: "Gap to icon", size: "iconGap", from: "input.content.right", to: "button.left", side: "top", zone: true },
    { name: "Right padding", size: "padding", from: "button.right", to: "field.right", side: "top", zone: true },
    { name: "Icon", size: "icon", from: "button.left", to: "button.right", side: "top" },
    { name: "Height", size: "height", from: "field.top", to: "field.bottom", side: "left" },
    { name: "Label line height", size: "labelLineHeight", from: "label.top", to: "label.bottom", side: "left" },
    { name: "Gap to label", size: "labelGap", from: "label.bottom", to: "field.top", side: "right", zone: true },
    { name: "Supporting text line height", size: "supportLineHeight", from: "support.content.top", to: "support.content.bottom", side: "left" },
    { name: "Gap to supporting text", size: "supportGap", from: "field.bottom", to: "support.content.top", side: "right", zone: true, across: "support" },
    { name: "Corner radius", size: "radius", part: "field", style: "border-top-left-radius" },
    { name: "Input font size", size: "fontSize", part: "input", style: "font-size" },
    { name: "Label font size", size: "labelSize", part: "label", style: "font-size" },
    { name: "Supporting text font size", size: "supportSize", part: "support", style: "font-size" },
    { name: "Gap between chips, and to the input", size: "chipGap", from: "chip.right", to: "chip.left", side: "bottom", zone: true }
  ],
  states: {
    enabled: "Default appearance. The label always stands above the field. A chip for every chosen value in the field, in the order of the options, the input after them. Chips and input wrap into lines, the field grows with them; icon and buttons stay beside the first line",
    hovered: "Stronger outline",
    focused: "Outline of 2 px in accent",
    error: "Outline and message in the error color",
    disabled: "The whole component at 45 % opacity"
  }
};

// components/values/area-chip/frame.ts
var areaChipFrame = (d) => i`
  :host { width: 360px; max-width: 100%; vertical-align: top; }
  .control { text-overflow: ellipsis; }
  [part="field"] {
    anchor-name: --field; flex-wrap: wrap; align-content: flex-start; gap: ${px(d.chipGap)}; box-sizing: border-box; height: auto;
    min-height: ${px(d.top + d.chip + d.bottom)};
  }
  [part="field"].with-leading { padding-left: calc(${px(d.padding)} + var(--leading)); }
  :is([part="leading"], .trailing) { position: absolute; top: ${px(d.top + d.chip / 2)}; transform: translateY(-50%); margin: 0; }
  [part="leading"] { left: ${px(d.padding)}; }
  .trailing { right: ${px(d.padding - (d.iconTarget - d.icon) / 2)}; }
  :host [part="field"] > .control { flex: 1 1 64px; width: auto; min-width: 64px; height: ${px(d.chip)}; }
  [part="chips"] { display: contents; }
  [part="chip"] { max-width: 100%; }
`;
var areaChipHeadless = [optionFieldHeadless, i`
  [part="chip"] { max-width: 100%; }
`];

// designs/compact/values/area-chip.ts
var d30 = area_chip_default.sizes.default;
var chip2 = chip_default.sizes.default.height;
var top = (d30.height - chip2) / 2;
var bottom = (d30.height - chip2) / 2;
var areaChip = {
  icons: iconRoles("expand", "collapse", "remove", "clear"),
  styles: [compactFieldStyles(d30, { ...area_chip_default.colors, ...area_chip_default.variants.outlined }), compactSideStyles(d30, area_chip_default.colors), areaChipFrame({ ...d30, chip: chip2, top, bottom }), i`
    [part="field"] { padding: ${px(top)} var(--end) ${px(bottom)} calc(${px((d30.height - chip2) / 2)} + var(--leading)); }
    :host [part="field"] > .control { padding: 0 0 0 ${px(d30.padding - (d30.height - chip2) / 2)}; }
  `, compactOptionListStyles(d30.height)]
};
// designs/compact/others/menu.json
var menu_default = {
  sizes: { default: { height: 28, padding: 6, radius: 8, menuPadding: 4, menuMaxHeight: 280, minWidth: 96, itemHeight: 28, itemPadding: 6, itemFontSize: 14, itemRadius: 4, labelSize: 12, iconSize: 16, gap: 8, supportingSize: 12, dividerGap: 4 } },
  variants: {
    menu: { container: "container", outline: "outline", text: "on-surface", group: "on-surface-muted", active: "fill", supporting: "on-surface-muted", error: "error", divider: "outline" }
  },
  anatomy: [
    { name: "Container", part: "menu", side: "left", ring: true, at: 0.75 },
    { name: "Menu item", part: "option", side: "right" },
    { name: "Group label (optional)", part: "group", side: "top" },
    { name: "Leading icon (optional)", part: "icon", side: "left" },
    { name: "Supporting text (optional)", part: "supporting", side: "bottom" },
    { name: "Check mark of a checkable item", part: "check", side: "left" },
    { name: "Arrow of an item with a submenu", part: "arrow", side: "right" },
    { name: "End text (optional)", part: "end", side: "right" },
    { name: "Shortcut (optional)", part: "shortcut", side: "right" },
    { name: "Line of text (optional)", part: "line", side: "left" },
    { name: "Separator (optional)", part: "separator", side: "left" }
  ],
  measurements: [
    { name: "Top padding", size: "menuPadding", from: "menu.top", to: "group|option.top", side: "left", zone: true, across: "menu" },
    { name: "Left padding", size: "menuPadding", from: "menu.left", to: "option.left", side: "top", zone: true, across: "menu" },
    { name: "Item height", size: "itemHeight", from: "option.top", to: "option.bottom", side: "left" },
    { name: "Item, left padding", size: "itemPadding", from: "option.left", to: "option.content.left", side: "bottom", zone: true, across: "menu" },
    { name: "Item, right padding", size: "itemPadding", from: "option.content.right", to: "option.right", side: "bottom", zone: true, across: "menu" },
    { name: "Corner radius", size: "radius", part: "menu", style: "border-top-left-radius" },
    { name: "Item corner radius", size: "itemRadius", part: "option", style: "border-top-left-radius" },
    { name: "Icon", size: "iconSize", from: "icon.left", to: "icon.right", side: "top" },
    { name: "Icon to text", size: "gap", from: "icon.right", to: "text.left", side: "top", zone: true },
    { name: "Supporting text font size", size: "supportingSize", part: "supporting", style: "font-size" },
    { name: "Item font size", size: "itemFontSize", part: "option", style: "font-size" },
    { name: "Group label font size", size: "labelSize", part: "group", style: "font-size" },
    { name: "Separator, top margin", size: "dividerGap", part: "separator", style: "margin-top" }
  ],
  states: {
    enabled: "Default appearance. Same look as the list of a select. A disabled item at 45 % opacity. A checked item shows a check mark, an item with a submenu an arrow at the end",
    hovered: "6 % of the text color",
    focused: "Container in fill, for keyboard focus only. An item whose submenu is open keeps this look"
  }
};

// designs/compact/others/menu.ts
var d31 = menu_default.sizes.default;
var { menu: m2 } = menu_default.variants;
var menu = {
  icons: { submenu: icons.next, ...iconRoles("check") },
  styles: [compactMenuStyles(d31, m2), menuFrame(d31), i`
    :host { display: inline-block; vertical-align: middle; font-family: ${font}; }
    [part="trigger"] { display: inline-flex; anchor-name: --field; }
    /* The height limit leaves enough room either below or above the trigger. */
    [part~="menu"] { min-width: ${px(d31.minWidth)}; max-height: min(${px(d31.menuMaxHeight)}, 50dvh - 24px); }
    [part="option"] { outline: none; }
    [part="option"]:focus-visible, [part="option"][aria-expanded="true"] { background: ${color(m2.active)}; }
    [part="supporting"], [part="end"], [part="shortcut"], [part="line"] { color: ${color(m2.supporting)}; }
    /* A line of text and a separator (CMP-menu-lines). */
    [part="line"] { padding: 0 ${px(d31.itemPadding)}; font-weight: 400; }
    [part="separator"] { margin: ${px(d31.dividerGap)} 0; background: ${color(m2.divider)}; }
    /* An action that destroys (DSGN-tones-by-meaning): its label and icon. */
    [part="option"][data-tone="error"] { color: ${color(m2.error)}; }
    ${menuItemForced}
  `]
};
// designs/compact/views/list.json
var list_default = {
  sizes: { default: { height: 28, twoLineHeight: 44, padding: 6, listPadding: 4, gap: 8, radius: 8, itemRadius: 4, fontSize: 14, lineHeight: 20, supportingSize: 12, supportingLineHeight: 16, groupHeight: 28, groupSize: 12, labelSize: 12, labelLineHeight: 16, labelGap: 4, supportSize: 12, supportLineHeight: 16, supportGap: 4, icon: 16 } },
  variants: {
    list: { container: "surface", outline: "outline-strong", text: "on-surface", supporting: "on-surface-muted", active: "fill", check: "accent" }
  },
  colors: { label: "on-surface", group: "on-surface-muted", focus: "accent", supporting: "on-surface-muted", error: "error" },
  minTouchTarget: 28,
  anatomy: [
    { name: "Label (optional)", part: "label", side: "top" },
    { name: "Container", part: "list", side: "left", ring: true },
    { name: "Group label", part: "group", side: "right" },
    { name: "Headline", part: "headline", side: "right" },
    { name: "Supporting text of an item (optional)", part: "supporting", side: "right" },
    { name: "Check mark", part: "mark", side: "right" },
    { name: "Supporting text (optional)", part: "support", side: "bottom" }
  ],
  measurements: [
    { name: "Item height, one line", size: "height", from: "option.top", to: "option.bottom", side: "left" },
    { name: "List, top padding", size: "listPadding", from: "list.top", to: "group.top", side: "left", zone: true, across: "list" },
    { name: "Item, left padding", size: "padding", from: "option.left", to: "headline.left", side: "top", zone: true, across: "option" },
    { name: "Item, right padding", size: "padding", from: "mark.right", to: "option.right", side: "top", zone: true, across: "option" },
    { name: "Check mark", size: "icon", from: "mark.left", to: "mark.right", side: "top" },
    { name: "Gap to label", size: "labelGap", from: "label.bottom", to: "list.top", side: "right", zone: true },
    { name: "Corner radius", size: "radius", part: "list", style: "border-top-left-radius" },
    { name: "Item corner radius", size: "itemRadius", part: "option", style: "border-top-left-radius" },
    { name: "Headline font size", size: "fontSize", part: "headline", style: "font-size" },
    { name: "Supporting text font size", size: "supportingSize", part: "supporting", style: "font-size" }
  ],
  states: {
    enabled: "Default appearance. A check mark shows the selected items",
    hovered: "Item: 6 % of the text color",
    focused: "Outline of 2 px in accent around the list. Active item: container in fill",
    error: "Outline and message in the error color",
    disabled: "The whole component at 45 % opacity"
  }
};

// components/views/list/frame.ts
var listFrame = (d) => i`
  :host { display: inline-flex; flex-direction: column; vertical-align: top; }
  [part="label"] { margin-bottom: ${px(d.labelGap)}; font-size: ${px(d.labelSize)}; line-height: ${px(d.labelLineHeight)}; cursor: default; }
  [part="label"]:empty { display: none; }
  [part="list"] { flex: 1 1 auto; min-height: 0; overflow-y: auto; border-radius: ${px(d.radius)}; outline: none; }
  [part="group"] { display: flex; align-items: center; height: ${px(d.groupHeight)}; padding: 0 ${px(d.padding)}; font-size: ${px(d.groupSize)}; }
  [part="option"] { display: flex; align-items: center; gap: ${px(d.gap)}; box-sizing: border-box; min-height: ${px(d.height)}; cursor: pointer; }
  [part="option"].two-line { min-height: ${px(d.twoLineHeight)}; }
  [part="option"][aria-disabled="true"] { cursor: default; }
  [part="text"] { display: flex; flex-direction: column; flex: 1; min-width: 0; }
  [part="headline"] { line-height: ${px(d.lineHeight)}; }
  [part="supporting"] { font-size: ${px(d.supportingSize)}; line-height: ${px(d.supportingLineHeight)}; }
  [part="support"] { padding-top: ${px(d.supportGap)}; font-size: ${px(d.supportSize)}; line-height: ${px(d.supportLineHeight)}; }
  [part="support"].empty { display: none; }
  :host([disabled]) [part="option"] { pointer-events: none; }
`;
var listHeadless = [labelSupportHeadless, markHeadless('[aria-selected="true"]', ":host([multiple])"), i`
  :host { display: inline-flex; flex-direction: column; vertical-align: top; }
  [part="list"] { overflow-y: auto; padding: 2px 0; border: 1px solid currentColor; outline: none; }
  [part="list"]:focus-visible { outline: 2px solid Highlight; outline-offset: 2px; }
  [part="list"].error { border-style: double; border-width: 3px; }
  [part="group"] { padding: 4px 8px 0; font-weight: bold; }
  [part="option"] { display: flex; align-items: center; gap: 8px; box-sizing: border-box; min-height: 24px; padding: 2px 8px; cursor: pointer; }
  [part="list"]:focus-visible [part="option"].active { outline: 2px solid Highlight; outline-offset: -2px; }
  [part="option"][aria-disabled="true"] { color: GrayText; cursor: default; }
  [part="text"] { display: flex; flex-direction: column; flex: 1; min-width: 0; }
  [part="supporting"] { font-size: .875em; }
  :host([disabled]) { color: GrayText; }
  :host([disabled]) [part="option"] { pointer-events: none; }
`];
var listForced = i`
  @media (forced-colors: active) {
    [part="list"] { border: 1px solid CanvasText; }
    [part="option"][aria-selected="true"] { outline: 2px solid Highlight; outline-offset: -2px; }
    [part="list"]:focus-visible [part="option"].active { outline: 2px solid CanvasText; outline-offset: -2px; }
    [part="list"]:focus-visible [part="option"].active[aria-selected="true"] { outline: 6px double Highlight; outline-offset: -6px; }
    :host([multiple]) [part="mark"] { outline: 1px solid CanvasText; outline-offset: -1px; }
    [part="check"] { fill: CanvasText !important; }
    ${disabledForced('[part="option"][aria-disabled="true"]')}
  }
`;

// designs/compact/views/list.ts
var d32 = list_default.sizes.default;
var { list: v2 } = list_default.variants;
var c13 = list_default.colors;
var list = {
  icons: iconRoles("check"),
  styles: [listFrame(d32), i`
    :host { width: 240px; font-family: ${font}; }
    [part="label"] { font-weight: 500; color: ${color(c13.label)}; }
    [part="list"] {
      padding: ${px(d32.listPadding)}; background: ${color(v2.container)}; color: ${color(v2.text)}; box-shadow: inset 0 0 0 1px ${color(v2.outline)};
      font-size: ${px(d32.fontSize)};
    }
    [part="list"]:focus-visible { box-shadow: inset 0 0 0 2px ${color(c13.focus)}; }
    [part="list"].error { box-shadow: inset 0 0 0 1px ${color(c13.error)}; }
    [part="list"].error:focus-visible { box-shadow: inset 0 0 0 2px ${color(c13.error)}; }
    [part="group"] { font-weight: 500; color: ${color(c13.group)}; }
    [part="option"] { padding: ${px((d32.height - d32.lineHeight) / 2)} ${px(d32.padding)}; border-radius: ${px(d32.itemRadius)}; }
    [part="option"]:hover { background: ${tint("transparent", 6)}; }
    [part="list"]:focus-visible [part="option"].active { background: ${color(v2.active)}; }
    [part="option"][aria-disabled="true"] { opacity: .45; background: none; }
    [part="supporting"] { color: ${color(v2.supporting)}; }
    /* Check mark of the selected items. The others keep its place free. */
    [part="mark"] { flex: none; width: ${px(d32.icon)}; height: ${px(d32.icon)}; }
    [part="check"] { display: block; width: 100%; height: 100%; fill: ${color(v2.check)}; visibility: hidden; }
    [aria-selected="true"] [part="check"] { visibility: visible; }

    [part="support"] { color: ${color(c13.supporting)}; }
    [part="support"].error { color: ${color(c13.error)}; }
    :host([disabled]) { opacity: .45; }
    ${listForced}
  `]
};
// designs/compact/views/tree.json
var tree_default = {
  sizes: { default: { height: 28, padding: 6, treePadding: 4, indent: 16, gap: 4, radius: 8, itemRadius: 4, toggle: 16, fontSize: 14, lineHeight: 20, labelSize: 12, labelLineHeight: 16, labelGap: 4, supportSize: 12, supportLineHeight: 16, supportGap: 4, icon: 16 } },
  variants: {
    tree: { container: "surface", outline: "outline-strong", text: "on-surface", toggle: "on-surface-muted", active: "fill", check: "accent" }
  },
  colors: { label: "on-surface", focus: "accent", supporting: "on-surface-muted", error: "error" },
  minTouchTarget: 28,
  anatomy: [
    { name: "Label (optional)", part: "label", side: "top" },
    { name: "Container", part: "tree", side: "left", ring: true },
    { name: "Expand icon", part: "toggle", side: "left" },
    { name: "Headline", part: "headline", side: "right" },
    { name: "Children of an expanded node", part: "group", side: "left" },
    { name: "Check mark", part: "mark", side: "right" },
    { name: "Supporting text (optional)", part: "support", side: "bottom" }
  ],
  measurements: [
    { name: "Item height", size: "height", from: "item.top", to: "item.bottom", side: "left" },
    { name: "Tree, top padding", size: "treePadding", from: "tree.top", to: "item.top", side: "left", zone: true, across: "tree" },
    { name: "Item, left padding", size: "padding", from: "item.left", to: "toggle.left", side: "top", zone: true, across: "item" },
    { name: "Indentation per level", size: "indent", from: "toggle.left", to: "group toggle.left", side: "bottom", zone: true },
    { name: "Expand icon", size: "toggle", from: "toggle.left", to: "toggle.right", side: "top" },
    { name: "Check mark", size: "icon", from: "mark.left", to: "mark.right", side: "top" },
    { name: "Corner radius", size: "radius", part: "tree", style: "border-top-left-radius" },
    { name: "Item corner radius", size: "itemRadius", part: "item", style: "border-top-left-radius" },
    { name: "Headline font size", size: "fontSize", part: "headline", style: "font-size" }
  ],
  states: {
    enabled: "Default appearance, like a list. Every level is indented by 16 px. A check mark shows the selected nodes",
    hovered: "Item: 6 % of the text color",
    focused: "Outline of 2 px in accent around the tree. Active item: container in fill",
    error: "Outline and message in the error color",
    disabled: "The whole component at 45 % opacity"
  }
};

// components/views/tree/frame.ts
var treeFrame = (d) => i`
  :host { display: inline-flex; flex-direction: column; vertical-align: top; }
  [part="label"] { margin-bottom: ${px(d.labelGap)}; font-size: ${px(d.labelSize)}; line-height: ${px(d.labelLineHeight)}; cursor: default; }
  [part="label"]:empty { display: none; }
  [part="tree"] { position: relative; flex: 1 1 auto; min-height: 0; overflow-y: auto; border-radius: ${px(d.radius)}; outline: none; }
  [part="item"] { display: flex; align-items: center; gap: ${px(d.gap)}; box-sizing: border-box; min-height: ${px(d.height)}; cursor: pointer; }
  [aria-disabled="true"] > [part="item"] { cursor: default; }
  [part="toggle"] { flex: none; display: flex; width: ${px(d.toggle)}; height: ${px(d.toggle)}; }
  [part="toggle"] svg { width: 100%; height: 100%; }
  [part="headline"] { flex: 1; min-width: 0; line-height: ${px(d.lineHeight)}; }
  [part="support"] { padding-top: ${px(d.supportGap)}; font-size: ${px(d.supportSize)}; line-height: ${px(d.supportLineHeight)}; }
  [part="support"].empty { display: none; }
  :host([disabled]) [part="item"] { pointer-events: none; }
`;
var treeHeadless = [labelSupportHeadless, markHeadless('[aria-selected="true"] > [part="item"]', ":host([multiple])"), i`
  :host { display: inline-flex; flex-direction: column; vertical-align: top; }
  [part="tree"] { overflow-y: auto; padding: 2px 0; border: 1px solid currentColor; outline: none; }
  [part="tree"]:focus-visible { outline: 2px solid Highlight; outline-offset: 2px; }
  [part="tree"].error { border-style: double; border-width: 3px; }
  [part="item"] {
    display: flex; align-items: center; gap: 4px; box-sizing: border-box; min-height: 24px; padding: 0 8px; padding-inline-start: calc(4px + var(--level) * 24px); cursor: pointer;
  }
  [part="tree"]:focus-visible [part="item"].active { outline: 2px solid Highlight; outline-offset: -2px; }
  [aria-disabled="true"] > [part="item"] { color: GrayText; cursor: default; }
  [part="toggle"] { flex: none; display: flex; align-items: center; justify-content: center; width: 24px; height: 24px; }
  [part="toggle"] svg { display: none; }
  [aria-expanded="false"] > [part="item"] [part="toggle"]::before { content: "▸"; }
  [aria-expanded="true"] > [part="item"] [part="toggle"]::before { content: "▾"; }
  [part="toggle"]:dir(rtl) { scale: -1 1; }
  [part="headline"] { flex: 1; min-width: 0; }
  :host([disabled]) { color: GrayText; }
  :host([disabled]) [part="item"] { pointer-events: none; }
`];
var treeForced = i`
  @media (forced-colors: active) {
    [part="tree"] { border: 1px solid CanvasText; }
    [aria-selected="true"] > [part="item"] { outline: 2px solid Highlight; outline-offset: -2px; }
    [part="tree"]:focus-visible [part="item"].active { outline: 2px solid CanvasText; outline-offset: -2px; }
    [part="tree"]:focus-visible [aria-selected="true"] > [part="item"].active { outline: 6px double Highlight; outline-offset: -6px; }
    :host([multiple]) [part="mark"] { outline: 1px solid CanvasText; outline-offset: -1px; }
    [part="toggle"] svg, [part="check"] { fill: CanvasText !important; }
    ${disabledForced('[aria-disabled="true"] > [part="item"]')}
  }
`;

// designs/compact/views/tree.ts
var d33 = tree_default.sizes.default;
var { tree: v3 } = tree_default.variants;
var c14 = tree_default.colors;
var tree = {
  icons: { expand: icons.next, collapse: icons.chevronDown, ...iconRoles("check") },
  styles: [treeFrame(d33), i`
    :host { width: 260px; font-family: ${font}; }
    [part="label"] { font-weight: 500; color: ${color(c14.label)}; }
    [part="tree"] {
      padding: ${px(d33.treePadding)}; background: ${color(v3.container)}; color: ${color(v3.text)}; box-shadow: inset 0 0 0 1px ${color(v3.outline)};
      font-size: ${px(d33.fontSize)};
    }
    [part="tree"]:focus-visible { box-shadow: inset 0 0 0 2px ${color(c14.focus)}; }
    [part="tree"].error { box-shadow: inset 0 0 0 1px ${color(c14.error)}; }
    [part="tree"].error:focus-visible { box-shadow: inset 0 0 0 2px ${color(c14.error)}; }
    [part="item"] {
      padding: ${px((d33.height - d33.lineHeight) / 2)} ${px(d33.padding)}; padding-inline-start: calc(${px(d33.padding)} + var(--level) * ${px(d33.indent)});
      border-radius: ${px(d33.itemRadius)};
    }
    [part="item"]:hover { background: ${tint("transparent", 6)}; }
    [part="tree"]:focus-visible [part="item"].active { background: ${color(v3.active)}; }
    [aria-disabled="true"] > [part="item"] { opacity: .45; background: none; }
    [part="toggle"] svg { fill: ${color(v3.toggle)}; }
    /* Check mark of the selected nodes. The others keep its place free. */
    [part="mark"] { flex: none; width: ${px(d33.icon)}; height: ${px(d33.icon)}; }
    [part="check"] { display: block; width: 100%; height: 100%; fill: ${color(v3.check)}; visibility: hidden; }
    [aria-selected="true"] > [part="item"] [part="check"] { visibility: visible; }

    [part="support"] { color: ${color(c14.supporting)}; }
    [part="support"].error { color: ${color(c14.error)}; }
    :host([disabled]) { opacity: .45; }
    ${treeForced}
  `]
};
// designs/compact/views/data-table.json
var data_table_default = {
  sizes: { default: { headerHeight: 32, height: 32, padding: 8, gap: 4, radius: 8, fontSize: 14, lineHeight: 20, headingSize: 12, sortIcon: 16, box: 16, boxRadius: 4, icon: 16, selectedBar: 3, footerHeight: 36, footerSize: 12, footerGap: 4, labelSize: 12, labelLineHeight: 16, labelGap: 4 } },
  variants: {
    single: { container: "surface", text: "on-surface", heading: "on-surface-muted", divider: "outline", header: "fill", selected: "fill", selectedBar: "accent" },
    multiple: { container: "surface", text: "on-surface", box: "outline-strong", checked: "accent", check: "on-accent" }
  },
  colors: { label: "on-surface", focus: "accent", sort: "on-surface-muted", footer: "on-surface-muted", outline: "outline-strong" },
  minTouchTarget: 28,
  anatomy: [
    { name: "Label (optional)", part: "label", side: "top" },
    { name: "Container", part: "scroll", side: "left", ring: true },
    { name: "Header cell", part: "heading", side: "top", at: 0.7 },
    { name: "Sort icon", part: "sort", side: "top" },
    { name: "Checkbox", part: "mark", side: "left", variants: ["multiple"] },
    { name: "Data cell", part: "cell", side: "right" },
    { name: "Footer with pages (optional)", part: "footer", side: "bottom" }
  ],
  measurements: [
    { name: "Header row height", size: "headerHeight", from: "heading.top", to: "heading.bottom", side: "left" },
    { name: "Row height", size: "height", from: "cell.top", to: "cell.bottom", side: "left" },
    { name: "Cell, left padding", size: "padding", from: "cell.left", to: "cell.content.left", side: "bottom", zone: true, across: "cell" },
    { name: "Sort icon", size: "sortIcon", from: "sort.left", to: "sort.right", side: "top" },
    { name: "Checkbox", size: "box", from: "mark.left", to: "mark.right", side: "top", variants: ["multiple"] },
    { name: "Footer height", size: "footerHeight", from: "footer.top", to: "footer.bottom", side: "right" },
    { name: "Corner radius", size: "radius", part: "scroll", style: "border-top-left-radius" },
    { name: "Cell font size", size: "fontSize", part: "cell", style: "font-size" },
    { name: "Header font size", size: "headingSize", part: "heading", style: "font-size" }
  ],
  states: {
    enabled: "Rows of 32 px between dividers in outline, the header row in fill. single: the selected row in fill with a bar in accent at its start. multiple: a checkbox at the start of every row and in the header",
    hovered: "Row: 6 % of the text color. Sortable header: its sort icon appears",
    focused: "The active cell: outline of 2 px in accent",
    disabled: "The whole component at 45 % opacity"
  }
};

// components/views/data-table/frame.ts
var dataTableFrame = (d) => i`
  :host { display: inline-flex; flex-direction: column; max-width: 100%; vertical-align: top; }
  [part="label"] { margin-bottom: ${px(d.labelGap)}; font-size: ${px(d.labelSize)}; line-height: ${px(d.labelLineHeight)}; }
  [part="label"]:empty { display: none; }
  [part="scroll"] { overflow: auto; border-radius: ${px(d.radius)}; }
  [part="table"] { border-collapse: separate; border-spacing: 0; min-width: 100%; font-size: ${px(d.fontSize)}; line-height: ${px(d.lineHeight)}; }
  [part~="heading"], [part~="cell"], [part="empty"] { box-sizing: border-box; padding: 0 ${px(d.padding)}; text-align: start; white-space: nowrap; outline: none; }
  [part~="heading"] { position: sticky; top: 0; z-index: 1; height: ${px(d.headerHeight)}; font-size: ${px(d.headingSize)}; user-select: none; }
  [part~="heading"].sortable { cursor: pointer; }
  [part~="cell"], [part="empty"] { height: ${px(d.height)}; }
  .end { text-align: end; }
  [part="heading-content"] { display: inline-flex; align-items: center; gap: ${px(d.gap)}; vertical-align: middle; }
  .end [part="heading-content"] { flex-direction: row-reverse; }
  [part="sort"] { flex: none; width: ${px(d.sortIcon)}; height: ${px(d.sortIcon)}; opacity: 0; }
  [part="sort"].on { opacity: 1; }
  [part~="heading"]:is(:hover, :focus-visible) [part="sort"]:not(.on) { opacity: .5; }
  [part="row"] { cursor: default; }
  :host(:not([selectable="none"])) [part="row"] { cursor: pointer; }
  [part~="select"] { width: ${px(d.box)}; }
  [part="mark"] {
    display: inline-block; position: relative; box-sizing: border-box; width: ${px(d.box)}; height: ${px(d.box)}; vertical-align: middle;
    border-radius: ${px(d.boxRadius)}; outline: none;
  }
  [part="check"] { position: absolute; width: ${px(d.icon)}; height: ${px(d.icon)}; visibility: hidden; }
  .selected [part="check"], [aria-checked="true"] [part="check"] { visibility: visible; }
  [part="mark"].mixed::after { content: ""; position: absolute; top: calc(50% - 1px); height: 2px; }
  [part="footer"] {
    display: flex; align-items: center; justify-content: flex-end; gap: ${px(d.footerGap)}; box-sizing: border-box; min-height: ${px(d.footerHeight)};
    padding: 0 ${px(d.footerGap)} 0 ${px(d.padding)}; font-size: ${px(d.footerSize)};
  }
  [part="range"] { margin-inline-end: ${px(d.padding)}; }
  :host([disabled]) [part="table"] { pointer-events: none; }
`;
var dataTableHeadless = [markHeadless(".selected", "", '[aria-checked="true"]'), i`
  :host { display: inline-flex; flex-direction: column; max-width: 100%; vertical-align: top; }
  [part="label"] { margin-bottom: 4px; }
  [part="label"]:empty { display: none; }
  [part="scroll"] { overflow: auto; }
  [part="table"] { border-collapse: collapse; min-width: 100%; }
  [part~="heading"], [part~="cell"], [part="empty"] {
    box-sizing: border-box; height: 24px; padding: 2px 8px; border: 1px solid currentColor; text-align: start; white-space: nowrap; outline: none;
  }
  [part~="heading"] { font-weight: bold; user-select: none; }
  [part~="heading"].sortable { cursor: pointer; }
  .end { text-align: end; }
  [part="heading-content"] { display: inline-flex; align-items: center; gap: 4px; vertical-align: middle; }
  .end [part="heading-content"] { flex-direction: row-reverse; }
  [part="sort"] { display: none; }
  [aria-sort="ascending"] [part="heading-content"]::after,
  [aria-sort="descending"] [part="heading-content"]::after {
    content: ""; border-inline: 5px solid transparent; border-bottom: 6px solid currentColor;
  }
  [aria-sort="descending"] [part="heading-content"]::after { border-bottom: 0; border-top: 6px solid currentColor; }
  :host(:not([selectable="none"])) [part="row"] { cursor: pointer; }
  [part="row"].selected > * { font-weight: bold; }
  :is([part~="heading"], [part~="cell"], [part="empty"]):focus-visible { outline: 2px solid Highlight; outline-offset: -2px; }
  [part~="select"] { width: 24px; }
  [part~="mark"] { outline: none; }
  [part~="mark"].mixed::after { content: ""; position: absolute; left: 2px; right: 2px; top: calc(50% - 1px); height: 2px; background: currentColor; }
  [part~="mark"]:focus-visible { outline: 2px solid Highlight; outline-offset: 2px; }
  [part="footer"] { display: flex; align-items: center; justify-content: flex-end; gap: 8px; min-height: 32px; }
  :host([disabled]) { color: GrayText; }
  :host([disabled]) [part="table"] { pointer-events: none; }
`];
var dataTableForced = i`
  @media (forced-colors: active) {
    [part="scroll"] { border: 1px solid CanvasText; }
    [part="row"].selected > * { outline: 2px solid Highlight; outline-offset: -2px; }
    [part~="heading"]:focus-visible, [part~="cell"]:focus-visible { outline-color: CanvasText; }
    [part="mark"] { outline: 1px solid CanvasText; outline-offset: -1px; }
    [part="check"], [part="sort"] { fill: CanvasText !important; }
    [part="mark"].mixed::after { forced-color-adjust: none; background: currentColor !important; }
    ${disabledForced()}
  }
`;

// designs/compact/views/data-table.ts
var d34 = data_table_default.sizes.default;
var { single, multiple } = data_table_default.variants;
var c15 = data_table_default.colors;
var dataTable = {
  icons: { sortAscending: icons.arrowUpward, sortDescending: icons.arrowDownward, previous: icons.previous, next: icons.next, ...iconRoles("check") },
  styles: [dataTableFrame(d34), i`
    :host { font-family: ${font}; }
    [part="label"] { font-weight: 500; color: ${color(c15.label)}; }
    [part="scroll"] { background: ${color(single.container)}; color: ${color(single.text)}; box-shadow: inset 0 0 0 1px ${color(c15.outline)}; }
    [part~="heading"], [part~="cell"], [part="empty"] { box-shadow: inset 0 -1px 0 ${color(single.divider)}; }
    tbody tr:last-child > * { box-shadow: none; }
    [part~="heading"] { background: ${color(single.header)}; font-weight: 600; color: ${color(single.heading)}; }
    [part~="heading"]:first-child { border-start-start-radius: ${px(d34.radius)}; }
    [part~="heading"]:last-child { border-start-end-radius: ${px(d34.radius)}; }
    [part="sort"] { fill: ${color(c15.sort)}; }
    [part="row"]:hover > [part~="cell"] { background: ${tint("transparent", 6)}; }
    :host([selectable="single"]) [part="row"].selected > * { background: ${color(single.selected)}; }
    :host([selectable="single"]) [part="row"].selected > :first-child { box-shadow: inset ${px(d34.selectedBar)} 0 0 ${color(single.selectedBar)}, inset 0 -1px 0 ${color(single.divider)}; }
    [part~="heading"]:focus-visible, [part~="cell"]:focus-visible, [part="empty"]:focus-visible { outline: 2px solid ${color(c15.focus)}; outline-offset: -2px; }

    /* Checkboxes of multiple. */
    [part="mark"] { box-shadow: inset 0 0 0 1px ${color(multiple.box)}; }
    [part="check"] { inset: 0; fill: ${color(multiple.check)}; }
    .selected [part="mark"], [part="mark"][aria-checked="true"], [part="mark"].mixed { background: ${color(multiple.checked)}; box-shadow: none; }
    [part="mark"].mixed::after { left: 3px; right: 3px; background: ${color(multiple.check)}; }
    [part="mark"]:focus-visible { outline: 2px solid ${color(c15.focus)}; outline-offset: 2px; }

    [part="footer"] { color: ${color(c15.footer)}; }
    :host([disabled]) { opacity: .45; }
    ${dataTableForced}
  `]
};
// designs/compact/containers/dialog.json
var dialog_default = {
  sizes: { default: { padding: 16, radius: 12, minWidth: 240, maxWidth: 480, margin: 16, headlineSize: 16, headlineLineHeight: 24, headlineGap: 8, fontSize: 14, lineHeight: 20, actionsGap: 16, gap: 8 } },
  variants: {
    dialog: { container: "container", outline: "outline", headline: "on-surface", text: "on-surface" }
  },
  anatomy: [
    { name: "Container", part: "container", side: "left", ring: true },
    { name: "Headline", part: "headline", side: "top" },
    { name: "Content", part: "content", side: "right" },
    { name: "Actions", part: "actions", side: "bottom" }
  ],
  measurements: [
    { name: "Left padding", size: "padding", from: "container.left", to: "headline.left", side: "top", zone: true },
    { name: "Right padding", size: "padding", from: "headline.right", to: "container.right", side: "top", zone: true },
    { name: "Top padding", size: "padding", from: "container.top", to: "headline.top", side: "left", zone: true },
    { name: "Headline line height", size: "headlineLineHeight", from: "headline.top", to: "headline.bottom", side: "right" },
    { name: "Gap to content", size: "headlineGap", from: "headline.bottom", to: "content.top", side: "left", zone: true },
    { name: "Gap to actions", size: "actionsGap", from: "content.bottom", to: "actions.top", side: "left", zone: true },
    { name: "Bottom padding", size: "padding", from: "actions.bottom", to: "container.bottom", side: "left", zone: true },
    { name: "Gap between actions", size: "gap", part: "actions", style: "column-gap" },
    { name: "Corner radius", size: "radius", part: "container", style: "border-top-left-radius" },
    { name: "Headline font size", size: "headlineSize", part: "headline", style: "font-size" },
    { name: "Content font size", size: "fontSize", part: "content", style: "font-size" }
  ],
  states: {
    enabled: "Appears in the middle of the window, the page behind it is darkened by 32 %. The states of its actions are those of the compact button"
  }
};

// components/containers/dialog/frame.ts
var dialogFrame = (d) => i`
  :host { display: contents; }
  [part="container"] {
    box-sizing: border-box; width: fit-content; min-width: min(${px(d.minWidth)}, 100vw - ${px(2 * d.margin)}); max-width: min(${px(d.maxWidth)}, 100vw - ${px(2 * d.margin)});
    max-height: calc(100dvh - ${px(2 * d.margin)}); padding: ${px(d.padding)}; border: 0; border-radius: ${px(d.radius)}; flex-direction: column;
    font-size: ${px(d.fontSize)}; line-height: ${px(d.lineHeight)}; text-align: start;
  }
  [part="container"][open] { display: flex; }
  [part="container"]::backdrop { background: rgb(0 0 0 / .32); }
  [part="headline"] { flex: none; margin: 0 0 ${px(d.headlineGap)}; font-size: ${px(d.headlineSize)}; line-height: ${px(d.headlineLineHeight)}; overflow-wrap: anywhere; }
  [part="headline"]:empty { display: none; }
  /*
   * Long content scrolls, headline and actions stay. As wide as the container, so that focus rings
   * are not cut off.
   */
  [part="content"] { flex: 0 1 auto; min-height: 0; margin: 0 ${px(-d.padding)}; padding: 0 ${px(d.padding)}; overflow-y: auto; overscroll-behavior: contain; }
  ::slotted(p:first-of-type) { margin-top: 0; }
  ::slotted(p:last-of-type) { margin-bottom: 0; }
  [part="actions"] { flex: none; display: flex; flex-wrap: wrap; justify-content: flex-end; gap: ${px(d.gap)}; margin-top: ${px(d.actionsGap)}; }
  [part="actions"][hidden] { display: none; }
  @media (prefers-reduced-motion: no-preference) {
    [part="container"][open] { transition: opacity .15s, translate .15s; }
    @starting-style { [part="container"][open] { opacity: 0; translate: 0 -8px; } }
  }
  @media (forced-colors: active) { [part="container"] { border: 1px solid CanvasText; } }
`;
var dialogHeadless = [dialogFrame({
  padding: 16,
  radius: 0,
  minWidth: 280,
  maxWidth: 560,
  margin: 16,
  headlineSize: 20,
  headlineLineHeight: 28,
  headlineGap: 8,
  fontSize: 16,
  lineHeight: 24,
  actionsGap: 16,
  gap: 8
}), i`
  [part="container"] { border: 1px solid CanvasText; background: Canvas; color: CanvasText; }
  [part="headline"] { font-weight: bold; }
`];

// designs/compact/containers/dialog.ts
var { container: container2, outline, headline, text: text2 } = dialog_default.variants.dialog;
var dialog = {
  styles: [dialogFrame(dialog_default.sizes.default), i`
    [part="container"] {
      background: ${color(container2)}; color: ${color(text2)}; font-family: ${font};
      box-shadow: inset 0 0 0 1px ${color(outline)}, 0 8px 32px rgb(0 0 0 / .24);
    }
    [part="headline"] { font-weight: 600; color: ${color(headline)}; }
  `]
};
// designs/compact/containers/tabs.json
var tabs_default = {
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

// components/containers/tabs/frame.ts
var tabsFrame = (d) => i`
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
var tabsHeadless = [tabsFrame({ height: 32, padding: 12, fontSize: 16, lineHeight: 24, divider: 1, panelPadding: 8 }), i`
  [part="list"] { border-bottom: 1px solid currentColor; }
  button { color: inherit; font-weight: normal; }
  button[aria-selected="true"] { font-weight: bold; }
  [part="indicator"] { left: 0; right: 0; height: 3px; background: currentColor; }
  button:disabled { color: GrayText; }
  :is(button, [part="panel"]):focus-visible { outline: 2px solid Highlight; outline-offset: -2px; }
`];

// designs/compact/containers/tabs.ts
var d35 = tabs_default.sizes.default;
var { tabs: v4 } = tabs_default.variants;
var tabs = {
  styles: [tabsFrame(d35), i`
    :host { font-family: ${font}; }
    [part="list"] { box-shadow: inset 0 ${px(-d35.divider)} ${color(v4.divider)}; }
    button { border-radius: ${px(d35.radius)} ${px(d35.radius)} 0 0; color: ${color(v4.inactive)}; }
    button[aria-selected="true"] { color: ${color(v4.active)}; }
    button:hover { background: ${tint("transparent", 6)}; }
    button:active { background: ${tint("transparent", 12)}; }
    button:disabled { opacity: .45; background: none; }
    /* Inside, because the row cuts off what extends beyond it. */
    :is(button, [part="panel"]):focus-visible { outline: 2px solid ${color("accent")}; outline-offset: -2px; }
    [part="indicator"] { left: 0; right: 0; height: ${px(d35.indicator)}; background: ${color(v4.indicator)}; }
  `]
};
// designs/compact/navigation/breadcrumbs.json
var breadcrumbs_default = {
  sizes: { default: { height: 28, padding: 4, gap: 0, separator: 16, fontSize: 13, lineHeight: 18, radius: 4 } },
  variants: {
    breadcrumbs: { part: "on-surface-muted", current: "on-surface", separator: "on-surface-muted", focus: "accent" }
  },
  minTouchTarget: 24,
  anatomy: [
    { name: "Part", part: "part", side: "top" },
    { name: "Separator", part: "separator", side: "bottom" },
    { name: "Folded parts", part: "more", side: "top" },
    { name: "Current part", part: "current", side: "bottom" }
  ],
  measurements: [
    { name: "Height", size: "height", from: "list.top", to: "list.bottom", side: "left" },
    { name: "Separator", size: "separator", from: "separator.left", to: "separator.right", side: "bottom" },
    { name: "Font size", size: "fontSize", part: "part", style: "font-size" }
  ],
  states: {
    enabled: "The parts in the muted text color, the current one in the text color, a chevron between two parts, as the path above an editor",
    hovered: "In the text color, on 6 % of it",
    focused: "Focus ring of 2 px in accent, for keyboard focus only",
    pressed: "12 % of the text color"
  }
};

// components/navigation/breadcrumbs/frame.ts
var breadcrumbsFrame = (d) => i`
  :host { display: block; min-width: 0; }
  :host([hidden]) { display: none; }
  nav { min-width: 0; }
  [part="list"] {
    /* Room for the focus ring of the first and the last part, which the clipped row would cut. */
    display: flex; align-items: center; min-height: ${px(d.height)}; margin: 0 -4px; padding: 0 4px; list-style: none; overflow: hidden;
    font-size: ${px(d.fontSize)}; line-height: ${px(d.lineHeight)};
  }
  [part~="item"] { display: flex; align-items: center; flex: none; min-width: 0; white-space: nowrap; }
  [part~="last"] { flex: 0 1 auto; }
  .measuring [part~="item"] { flex: none; }
  [part~="separator"] { display: inline-flex; align-items: center; justify-content: center; margin: 0 ${px(d.gap)}; }
  [part~="separator"] svg { width: ${px(d.separator)}; height: ${px(d.separator)}; fill: currentColor; }
  [part~="part"] {
    display: inline-block; box-sizing: border-box; max-width: 100%; margin: 0; padding: 0 ${px(d.padding)}; border: 0; border-radius: ${px(d.radius)};
    background: transparent; color: inherit; font: inherit; text-align: start; text-decoration: none; overflow: hidden; text-overflow: ellipsis;
    white-space: nowrap; cursor: pointer;
  }
  [part~="current"] { cursor: default; }
  a[part~="part"], button[part~="part"] { -webkit-tap-highlight-color: transparent; }
  :is(a, button)[part~="part"]:focus { outline: none; }
  @media (forced-colors: active) {
    a[part~="part"] { color: LinkText !important; }
    button[part~="part"] { color: ButtonText !important; }
    [part~="current"] { color: CanvasText !important; }
    [part~="separator"] { color: CanvasText !important; }
    :is(a, button)[part~="part"]:focus-visible { outline: 2px solid Highlight !important; }
  }
`;
var breadcrumbsHeadless = [breadcrumbsFrame({ height: 40, padding: 4, gap: 4, separator: 16, fontSize: 16, lineHeight: 24, radius: 0 }), i`
  :is(a, button)[part~="part"] { text-decoration: underline; }
  :is(a, button)[part~="part"]:focus-visible { outline: 2px solid Highlight; outline-offset: -2px; }
`];

// designs/compact/navigation/breadcrumbs.ts
var { breadcrumbs: b3 } = breadcrumbs_default.variants;
var breadcrumbs = {
  icons: { separator: icons.next, more: icons.more },
  styles: [breadcrumbsFrame(breadcrumbs_default.sizes.default), i`
    :host { font-family: ${font}; }
    [part~="part"] { color: ${color(b3.part)}; }
    [part~="current"] { color: ${color(b3.current)}; }
    [part~="separator"] { color: ${color(b3.separator)}; }
    :is(a, button)[part~="part"]:hover { color: ${color(b3.current)}; background: color-mix(in srgb, currentColor 6%, transparent); }
    :is(a, button)[part~="part"]:active { background: color-mix(in srgb, currentColor 12%, transparent); }
    :is(a, button)[part~="part"]:focus-visible { ${focusRing} }
  `]
};
// designs/compact/navigation/entry-list.json
var entry_list_default = {
  sizes: { default: { paddingInline: 8, paddingBlock: 6, lineGap: 2, tagGap: 6, radius: 6, indicator: 2, actionsGap: 2, indent: 12, chevron: 16, titleSize: 13, titleLine: 18, supportingSize: 12, supportingLine: 16, figuresSize: 11, figuresLine: 16, gap: 2, headingSize: 12, headingLine: 16, headingPadding: 8, icon: 16, iconGap: 8 } },
  variants: {
    entry: { title: "on-surface", icon: "on-surface-muted", supporting: "on-surface-muted", figures: "on-surface-muted", current: "fill", onCurrent: "on-surface", indicator: "accent", focus: "accent", heading: "on-surface-muted" }
  },
  minTouchTarget: 24,
  anatomy: [
    { name: "Entry", part: "entry", side: "left", ring: true },
    { name: "Icon (optional)", part: "icon", side: "left" },
    { name: "Title", part: "title", side: "top" },
    { name: "Tag (optional)", part: "tag", side: "top" },
    { name: "Second line (optional)", part: "supporting", side: "right" },
    { name: "Figures (optional)", part: "figures", side: "bottom" },
    { name: "Actions (optional)", part: "actions", side: "right" },
    { name: "Group heading", part: "heading", side: "left" }
  ],
  measurements: [
    { name: "Left padding", size: "paddingInline", from: "entry.left", to: "icon|title.left", side: "top", zone: true },
    { name: "Top padding", size: "paddingBlock", from: "entry.top", to: "title.top", side: "left", zone: true },
    { name: "Gap to the tag", size: "tagGap", from: "title.right", to: "tag.left", side: "top", zone: true },
    { name: "Icon", size: "icon", from: "icon.left", to: "icon.right", side: "bottom" },
    { name: "Icon to the lines", size: "iconGap", from: "icon.right", to: "title.left", side: "bottom", zone: true },
    { name: "Title font size", size: "titleSize", part: "title", style: "font-size" },
    { name: "Second line font size", size: "supportingSize", part: "supporting", style: "font-size" },
    { name: "Figures font size", size: "figuresSize", part: "figures", style: "font-size" },
    { name: "Corner radius", size: "radius", part: "entry", style: "border-top-left-radius" }
  ],
  states: { enabled: "Title, second line and figures in the text sizes of compact, as the entries of a sidebar. The tag beside the title, the actions at the end", hovered: "8 % of the title color", focused: "Inner focus ring of 2 px in accent, for keyboard focus only", toggled: "The current entry on the fill, with a bar of 2 px in accent at its start" }
};

// components/navigation/entry-list/frame.ts
var entryListFrame = (gap) => i`
  :host { display: flex; flex-direction: column; gap: ${px(gap)}; min-width: 0; }
  :host([hidden]) { display: none; }
`;
var entryGroupFrame = (d) => i`
  :host { display: block; min-width: 0; }
  :host([hidden]) { display: none; }
  [part~="heading"] {
    position: relative; box-sizing: border-box; display: flex; align-items: center; gap: ${px(d.headingPadding / 2)}; width: 100%; min-width: 0;
    margin: 0; padding: ${px(d.headingPadding)}; border: 0; border-radius: ${px(d.radius)}; background: none; text-align: start;
    font: inherit; font-size: ${px(d.headingSize)}; line-height: ${px(d.headingLine)};
  }
  [part="label"] { min-width: 0; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  [part="count"] { flex: none; margin-inline-start: auto; font-variant-numeric: tabular-nums; }
  button[part~="heading"] { cursor: pointer; }
  button[part~="heading"]:focus { outline: none; }
  button[part~="heading"]:focus-visible { outline: 2px solid; outline-offset: -2px; }
  [part="chevron"] { flex: none; width: ${px(d.chevron)}; height: ${px(d.chevron)}; fill: currentColor; transition: transform 120ms; }
  :host(:not([open])) [part="chevron"] { transform: rotate(-90deg); }
  :host(:not([open]):dir(rtl)) [part="chevron"] { transform: rotate(90deg); }
  [part~="current"]::before { content: ""; position: absolute; inset-block: ${px(d.paddingBlock)}; inset-inline-start: 0; width: ${px(d.indicator)}; }
  [part="entries"] { display: flex; flex-direction: column; gap: ${px(d.gap)}; }
  [hidden] { display: none !important; }
  @media (prefers-reduced-motion: reduce) { [part="chevron"] { transition: none; } }
  @media (forced-colors: active) {
    button[part~="heading"] { color: ButtonText; }
    [part~="current"] { outline: 2px solid Highlight; outline-offset: -2px; }
    [part~="current"]::before { background: Highlight !important; }
    button[part~="heading"]:focus-visible { outline-color: Highlight !important; }
  }
`;
var entryFrame = (d) => i`
  :host { display: block; min-width: 0; }
  :host([hidden]) { display: none; }
  [part~="entry"] { position: relative; display: flex; align-items: center; min-width: 0; border-radius: ${px(d.radius)}; }
  [part~="current"]::before { content: ""; position: absolute; inset-block: ${px(d.paddingBlock)}; inset-inline-start: 0; width: ${px(d.indicator)}; }
  [part="body"] {
    flex: 1; display: flex; align-items: center; gap: ${px(d.iconGap)}; min-width: 0; padding: ${px(d.paddingBlock)} ${px(d.paddingInline)};
    /* An entry with a level is set in by a step per level below the first (#53). */
    padding-inline-start: calc(${px(d.paddingInline)} + var(--h5-entry-level, 0) * ${px(d.indent)});
  }
  /* The lines one below the other; an icon before them, centered on them (CMP-entry-icon). */
  .lines { flex: 1; display: flex; flex-direction: column; gap: ${px(d.lineGap)}; min-width: 0; }
  [part="icon"] { flex: none; display: flex; width: ${px(d.icon)}; height: ${px(d.icon)}; }
  [part="icon"] ::slotted(*) { flex: none; width: 100%; height: 100%; }
  [part="icon"] ::slotted(svg) { fill: currentColor; }
  [part="main"] {
    display: flex; align-items: center; gap: ${px(d.tagGap)}; min-width: 0; margin: 0; padding: 0; border: 0; background: none; color: inherit;
    font: inherit; text-align: start; text-decoration: none; cursor: pointer;
  }
  [part="main"]::after { content: ""; position: absolute; inset: 0; border-radius: inherit; }
  [part="main"]:focus { outline: none; }
  [part~="entry"]:has([part="main"]:focus-visible) { outline: 2px solid; outline-offset: -2px; }
  [part="title"] {
    min-width: 0; overflow: hidden; text-overflow: ellipsis; white-space: nowrap;
    font-size: ${px(d.titleSize)}; line-height: ${px(d.titleLine)};
  }
  [part="tag"] { flex: none; display: inline-flex; }
  [part="supporting"], [part="figures"] { display: block; min-width: 0; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  [part="supporting"] { font-size: ${px(d.supportingSize)}; line-height: ${px(d.supportingLine)}; }
  [part="figures"] { font-size: ${px(d.figuresSize)}; line-height: ${px(d.figuresLine)}; font-variant-numeric: tabular-nums; }
  [part="actions"] { position: relative; flex: none; display: flex; align-items: center; gap: ${px(d.actionsGap)}; padding-inline-end: ${px(d.paddingInline / 2)}; }
  [hidden] { display: none !important; }
  @media (forced-colors: active) {
    /*
     * The colors are forced, also those of the tags of the page; the current entry keeps its mark
     * by an outline.
     */
    [part~="current"] { outline: 2px solid Highlight; outline-offset: -2px; }
    [part~="current"]::before { background: Highlight !important; }
    [part~="entry"]:has([part="main"]:focus-visible) { outline-color: Highlight !important; }
  }
`;
var headlessSize2 = { paddingBlock: 4, radius: 0, indicator: 4 };
var entryListHeadless = [entryListFrame(2)];
var entryHeadless = [entryFrame({
  ...headlessSize2,
  paddingInline: 8,
  lineGap: 2,
  tagGap: 8,
  actionsGap: 4,
  indent: 16,
  icon: 20,
  iconGap: 8,
  titleSize: 16,
  titleLine: 24,
  supportingSize: 14,
  supportingLine: 20,
  figuresSize: 14,
  figuresLine: 20
}), i`
  [part~="entry"]:hover { background: color-mix(in srgb, currentColor 8%, transparent); }
  [part~="current"], [part~="current"]:hover { background: transparent; }
  [part~="current"]::before { background: currentColor; }
  [part~="entry"]:has([part="main"]:focus-visible) { outline-color: Highlight; }
  [part~="current"] [part="title"] { font-weight: bold; }
`];
var entryGroupHeadless = [entryGroupFrame({ ...headlessSize2, headingSize: 14, headingLine: 24, headingPadding: 8, gap: 2, chevron: 16 }), i`
  [part~="heading"] { color: currentColor; }
  button[part~="heading"]:not([part~="current"]):hover { background: color-mix(in srgb, currentColor 8%, transparent); }
  button[part~="heading"]:focus-visible { outline-color: Highlight; }
  [part~="current"]::before { background: currentColor; }
  [part~="heading"] { font-weight: bold; }
`];

// designs/compact/navigation/entry-list.ts
var d36 = entry_list_default.sizes.default;
var { entry: v5 } = entry_list_default.variants;
var entryList = { styles: [entryListFrame(d36.gap)] };
var entry = {
  styles: [entryFrame(d36), i`
    [part~="entry"]:hover { background: color-mix(in srgb, ${color(v5.title)} 8%, transparent); }
    [part~="current"], [part~="current"]:hover { background: ${color(v5.current)}; }
    [part~="current"]::before { background: ${color(v5.indicator)}; }
    [part~="entry"]:has([part="main"]:focus-visible) { outline-color: ${color(v5.focus)}; }
    [part="title"] { color: ${color(v5.title)}; }
    [part="supporting"] { color: ${color(v5.supporting)}; }
    [part="figures"] { color: ${color(v5.figures)}; }
    [part="icon"] { color: ${color(v5.icon)}; }
    [part~="current"] :is([part="icon"], [part="title"], [part="supporting"], [part="figures"]) { color: ${color(v5.onCurrent)}; }
    :host { font-family: ${font}; }
    [part="title"] { font-weight: 500; }
  `]
};
var entryGroup = {
  icons: { chevron: icons.chevronDown },
  styles: [entryGroupFrame(d36), i`
    [part~="heading"] { color: ${color(v5.heading)}; }
    button[part~="heading"]:not([part~="current"]):hover { background: color-mix(in srgb, ${color(v5.title)} 8%, transparent); }
    button[part~="heading"]:focus-visible { outline-color: ${color(v5.focus)}; }
    [part~="current"], [part~="current"]:hover { background: ${color(v5.current)}; color: ${color(v5.onCurrent)}; }
    [part~="current"]::before { background: ${color(v5.indicator)}; }
    :host { font-family: ${font}; }
    [part="heading"] { font-weight: 600; }
  `]
};

// designs/compact/others/tooltip.ts
var tooltip = {
  styles: [tooltipLook, tooltipFrame]
};
// designs/compact/others/tag.json
var tag_default = {
  sizes: { default: { height: 20, padding: 8, dot: 6, gap: 6, fontSize: 12, border: 0 } },
  variants: {
    plain: { container: "fill", text: "on-surface" },
    neutral: { container: "fill", text: "on-surface", dot: "on-surface-muted" },
    accent: { container: "fill", text: "on-surface", dot: "accent" },
    success: { container: "fill", text: "on-surface", dot: "success" },
    warning: { container: "fill", text: "on-surface", dot: "warning" },
    error: { container: "fill", text: "on-surface", dot: "error" }
  },
  anatomy: [
    { name: "Container", part: "tag", side: "top", ring: true },
    { name: "Dot", part: "dot", side: "left" },
    { name: "Label", part: "label", side: "bottom" }
  ],
  measurements: [
    { name: "Height", size: "height", from: "tag.top", to: "tag.bottom", side: "left" },
    { name: "Left padding", size: "padding", from: "tag.left", to: "dot.left", side: "top", zone: true, variants: ["neutral"] },
    { name: "Diameter of the dot", size: "dot", from: "dot.left", to: "dot.right", side: "bottom", variants: ["neutral"] },
    { name: "Gap", size: "gap", from: "dot.right", to: "label.left", side: "top", zone: true, variants: ["neutral"] },
    { name: "Right padding", size: "padding", from: "label.right", to: "tag.right", side: "top", zone: true },
    { name: "Font size", size: "fontSize", part: "label", style: "font-size" }
  ],
  states: {
    enabled: "A label on the fill, fully rounded, as the status pills of a workspace. A tone adds a dot of its role. An active tag has a pulsing ring around its dot, without motion a ring that stays"
  }
};

// components/others/tag/frame.ts
var tagFrame = (d) => i`
  :host { display: inline-flex; vertical-align: middle; max-width: 100%; }
  :host([hidden]) { display: none; }
  [part~="tag"] {
    display: inline-flex; align-items: center; gap: ${px(d.gap)}; box-sizing: border-box; max-width: 100%;
    height: ${px(d.height)}; padding: 0 ${px(d.padding)}; border: ${px(d.border)} solid transparent; border-radius: ${px(d.height / 2)};
    font-size: ${px(d.fontSize)}; line-height: 1; white-space: nowrap;
  }
  [part~="label"] { overflow: hidden; text-overflow: ellipsis; }
  [part~="dot"] { position: relative; flex: none; width: ${px(d.dot)}; height: ${px(d.dot)}; border-radius: 50%; background: currentColor; }
  [part~="active"]::after {
    content: ""; position: absolute; inset: 0; border-radius: 50%; background: inherit; animation: pulse 1.6s ease-out infinite;
  }
  @keyframes pulse { from { transform: scale(1); opacity: 0.6; } to { transform: scale(2.5); opacity: 0; } }
  @media (prefers-reduced-motion: reduce) { [part~="active"]::after { animation: none; transform: scale(1.75); opacity: 0.35; } }
  .read { position: absolute; width: 1px; height: 1px; overflow: hidden; clip-path: inset(50%); white-space: nowrap; }
  @media (forced-colors: active) {
    /* The frame, also of a design whose tag has no border: drawn inside, its size kept. */
    [part~="tag"] { border-color: CanvasText;${d.border ? i`` : i` outline: 1px solid CanvasText; outline-offset: -1px;`} }
    [part~="dot"] { background: CanvasText !important; }
  }
`;
var tagHeadless = [tagFrame({ height: 24, padding: 8, dot: 8, gap: 6, fontSize: 14, border: 1 }), i`
  [part~="tag"] { border-color: currentColor; }
`];

// designs/compact/others/tag.ts
var variants2 = tag_default.variants;
var tones2 = Object.entries(variants2).map(([name, v]) => i`
  [part~="${r(name)}"] { background: ${color(v.container)}; color: ${color(v.text)};${v.border ? i` border-color: ${color(v.border)};` : i``} }
  ${v.dot ? i`[part~="${r(name)}"] [part~="dot"] { background: ${color(v.dot)}; }` : i``}
`);
var tag = {
  styles: [tagFrame(tag_default.sizes.default), ...tones2, i`
    [part~="tag"] { font-family: ${font}; font-weight: 500; }
  `]
};
// designs/compact/others/snackbar.json
var snackbar_default = {
  sizes: { default: { height: 40, padding: 12, fontSize: 14, lineHeight: 20, radius: 8, gap: 8, minWidth: 240, maxWidth: 480, margin: 16, paddingClose: 6 } },
  variants: {
    message: { container: "container", outline: "outline", text: "on-surface" },
    action: { container: "container", outline: "outline", text: "on-surface", action: "on-surface", icon: "on-surface-muted" }
  },
  anatomy: [
    { name: "Container", part: "container", side: "left", ring: true },
    { name: "Supporting text", part: "message", side: "top" },
    { name: "Action (optional)", part: "action", side: "bottom" },
    { name: "Close button (with an action)", part: "close", side: "top" }
  ],
  measurements: [
    { name: "Height", size: "height", from: "container.top", to: "container.bottom", side: "left" },
    { name: "Left padding", size: "padding", from: "container.left", to: "message.left", side: "top", zone: true },
    { name: "Right padding", size: "padding", from: "message.right", to: "container.right", side: "top", zone: true, variants: ["message"] },
    { name: "Gap to action", size: "gap", from: "message.right", to: "action.left", side: "top", zone: true },
    { name: "Gap to close button", size: "gap", from: "action.right", to: "close.left", side: "top", zone: true },
    { name: "Right padding", size: "paddingClose", from: "close.right", to: "container.right", side: "top", zone: true, variants: ["action"] },
    { name: "Line height", size: "lineHeight", from: "message.content.top", to: "message.content.bottom", side: "right" },
    { name: "Corner radius", size: "radius", part: "container", style: "border-top-left-radius" },
    { name: "Font size", size: "fontSize", part: "message", style: "font-size" }
  ],
  states: {
    enabled: "Appears at the bottom of the window. The states of its buttons are those of the compact button and icon button"
  }
};

// components/others/snackbar/frame.ts
var snackbarFrame = (d) => i`
  :host { display: contents; }
  .live { position: fixed; width: 1px; height: 1px; overflow: hidden; clip-path: inset(50%); white-space: nowrap; }
  [part="container"] {
    position: fixed; inset: auto 0 ${px(d.margin)}; margin: 0 auto; border: 0; box-sizing: border-box; align-items: center; gap: ${px(d.gap)};
    width: fit-content; min-width: min(${px(d.minWidth)}, 100vw - ${px(2 * d.margin)}); max-width: min(${px(d.maxWidth)}, 100vw - ${px(2 * d.margin)});
    min-height: ${px(d.height)}; padding: 0 ${px(d.padding)}; border-radius: ${px(d.radius)};
    font-size: ${px(d.fontSize)}; line-height: ${px(d.lineHeight)};
  }
  [part="container"]:popover-open { display: flex; }
  [part="container"].with-action { padding-right: ${px(d.paddingClose)}; }
  [part="message"] { flex: 1; min-width: 0; padding: ${px((d.height - d.lineHeight) / 2)} 0; overflow-wrap: anywhere; }
  .place { display: contents; }
  [part="action"], [part="close"] { flex: none; }
  @media (prefers-reduced-motion: no-preference) {
    [part="container"]:popover-open { transition: opacity .15s, translate .15s; }
    @starting-style { [part="container"]:popover-open { opacity: 0; translate: 0 8px; } }
  }
  @media (forced-colors: active) { [part="container"] { border: 1px solid CanvasText; } }
`;
var snackbarHeadless = [snackbarFrame({
  height: 48,
  padding: 16,
  paddingClose: 8,
  fontSize: 14,
  lineHeight: 20,
  radius: 0,
  gap: 8,
  minWidth: 288,
  maxWidth: 560,
  margin: 16
}), i`
  [part="container"] { border: 1px solid CanvasText; background: Canvas; color: CanvasText; }
`];

// designs/compact/others/snackbar.ts
var { container: container3, outline: outline2, text: text3 } = snackbar_default.variants.message;
var snackbar = {
  icons: { close: icons.close },
  styles: [snackbarFrame(snackbar_default.sizes.default), i`
    [part="container"] {
      background: ${color(container3)}; color: ${color(text3)}; font-family: ${font};
      box-shadow: inset 0 0 0 1px ${color(outline2)}, 0 4px 16px rgb(0 0 0 / .16);
    }
  `]
};
// designs/compact/others/theme-editor.json
var theme_editor_default = {
  sizes: {
    default: { width: 480, gap: 12, rowGap: 8, fieldWidth: 160, toneHeight: 28, fieldHeight: 32, fieldTop: 20, button: 28, toneRadius: 6, labelSize: 14, labelLineHeight: 20, labelGap: 8, actionsGap: 12, icon: 16, deriveGap: 16, imageButton: 32, suggestion: 28, suggestionGap: 6, statusSize: 12, tonesMinWidth: 88 }
  },
  variants: {
    editor: { text: "on-surface", "tone-outline": "outline", divider: "outline", status: "on-surface-muted" }
  },
  colors: { label: "on-surface" },
  minTouchTarget: 28,
  anatomy: [
    { name: "Headline (optional)", part: "label", side: "top" },
    { name: "Source color, derives the palettes", part: "source", side: "left" },
    { name: "Colors from an image", part: "image", side: "top" },
    { name: "Tones of a palette", part: "tones", side: "left" },
    { name: "Color field of the palette", part: "field", side: "bottom" },
    { name: "Reset button of the palette", part: "reset", side: "right" },
    { name: "Reset all colors", part: "reset-all", side: "bottom" }
  ],
  measurements: [
    { name: "Height of the tones", size: "toneHeight", from: "tones.top", to: "tones.bottom", side: "left" },
    { name: "Gap between tones and field", size: "gap", from: "tones.right", to: "field.left", side: "bottom", zone: true },
    { name: "Width of a color field", size: "fieldWidth", from: "field.left", to: "field.right", side: "top" },
    { name: "Corner radius of the tones", size: "toneRadius", part: "tones", style: "border-top-left-radius" },
    { name: "Headline font size", size: "labelSize", part: "label", style: "font-size" }
  ],
  states: { enabled: "The source color with its button for an image, then every palette with its tones from 100 to 0, its color field and a button that resets it. Changes apply to the page at once", focused: "The focused field or button shows its own focus indicator", disabled: "Fields and buttons are disabled, the tones stay visible" },
  scheme: {
    prefix: "--h5-compact-",
    palettes: {
      accent: { key: "accent", derive: {} },
      neutral: { key: "on-surface-muted", maxChroma: 10, derive: { chroma: 6 } },
      error: { key: "error" },
      success: { key: "success" },
      warning: { key: "warning" }
    },
    roles: { sunken: ["neutral", 95, 11], surface: ["neutral", 97, 15], container: ["neutral", 99, 20], "on-surface": ["neutral", 10, 90], "on-surface-muted": ["neutral", 40, 70], outline: ["neutral", 90, 30], "outline-strong": ["neutral", 55, 55], fill: ["neutral", 90, 25], raised: ["neutral", 100, 40], accent: ["accent", 50, 60], "accent-strong": ["accent", 40, 40], "on-accent": ["accent", 100, 100], error: ["error", 40, 70], "error-strong": ["error", 40, 40], "on-error": ["error", 100, 100], success: ["success", 40, 70], warning: ["warning", 40, 70], track: ["neutral", 55, 55] }
  }
};

// components/others/theme-editor/frame.ts
var themeEditorFrame = (d) => i`
  :host { display: block; max-width: ${px(d.width)}; }
  [part="label"] { margin-bottom: ${px(d.labelGap)}; font-size: ${px(d.labelSize)}; line-height: ${px(d.labelLineHeight)}; }
  [part="label"]:empty { display: none; }
  [part="palettes"] { display: flex; flex-direction: column; gap: ${px(d.rowGap)}; }
  [part="derive"] {
    display: flex; flex-wrap: wrap; align-items: flex-start; gap: ${px(d.gap)};
    padding-bottom: ${px(d.deriveGap)}; margin-bottom: ${px(d.deriveGap - d.rowGap)};
  }
  [part="source"] { flex: 0 1 ${px(d.fieldWidth)}; min-width: 0; }
  [part="image"] { margin-top: ${px(d.fieldTop + (d.fieldHeight - d.imageButton) / 2)}; }
  [part="suggestions"] { display: flex; gap: ${px(d.suggestionGap)}; margin-top: ${px(d.fieldTop + (d.fieldHeight - d.suggestion) / 2)}; }
  [part="suggestion"] {
    display: grid; place-items: center; width: ${px(d.suggestion)}; height: ${px(d.suggestion)}; padding: 0; border: 0; cursor: pointer;
  }
  [part="suggestion"] svg { width: ${px(d.icon)}; height: ${px(d.icon)}; fill: currentColor; visibility: hidden; }
  [part="suggestion"][aria-pressed="true"] svg { visibility: visible; }
  [part="suggestion"]:disabled { cursor: default; }
  [part="status"] { flex-basis: 100%; font-size: ${px(d.statusSize)}; }
  [part="status"]:empty { display: none; }
  [part="palette"] { display: flex; align-items: flex-start; gap: ${px(d.gap)}; }
  [part="tones"] {
    display: flex; flex: 1 1 0; min-width: ${px(d.tonesMinWidth)}; height: ${px(d.toneHeight)}; margin-top: ${px(d.fieldTop + (d.fieldHeight - d.toneHeight) / 2)};
    border-radius: ${px(d.toneRadius)}; overflow: hidden;
  }
  [part="tone"] { flex: 1; }
  [part="field"] { flex: 0 0 ${px(d.fieldWidth)}; min-width: 0; }
  [part="reset"] { flex: none; margin-top: ${px(d.fieldTop + (d.fieldHeight - d.button) / 2)}; }
  [part="actions"] { margin-top: ${px(d.actionsGap)}; }
`;
var themeEditorHeadless = i`
  :host { display: block; max-width: 480px; }
  [part="label"] { margin-bottom: 8px; }
  [part="label"]:empty { display: none; }
  [part="palettes"] { display: flex; flex-direction: column; gap: 8px; }
  [part="derive"] { display: flex; flex-wrap: wrap; align-items: flex-end; gap: 12px; padding-bottom: 16px; margin-bottom: 8px; border-bottom: 1px solid currentColor; }
  [part="source"], [part="field"] { flex: 0 1 160px; min-width: 0; }
  [part="suggestions"] { display: flex; gap: 6px; }
  [part="suggestion"] { display: grid; place-items: center; width: 28px; height: 28px; padding: 0; border: 1px solid currentColor; cursor: pointer; forced-color-adjust: none; }
  [part="suggestion"] svg { width: 16px; height: 16px; visibility: hidden; }
  [part="suggestion"][aria-pressed="true"] svg { visibility: visible; }
  [part="suggestion"]:focus-visible { outline: 2px solid Highlight; outline-offset: 2px; }
  [part="status"] { flex-basis: 100%; font-size: .875em; }
  [part="status"]:empty { display: none; }
  [part="palette"] { display: flex; align-items: flex-end; gap: 12px; }
  [part="tones"] { display: flex; flex: 1 1 0; min-width: 88px; height: 28px; border: 1px solid currentColor; forced-color-adjust: none; }
  [part="tone"] { flex: 1; }
  [part="reset"] { flex: none; }
  [part="actions"] { margin-top: 12px; }
`;
var themeEditorForced = i`
  @media (forced-colors: active) {
    [part="tones"], [part="suggestion"] { border: 1px solid CanvasText; forced-color-adjust: none; }
    [part="suggestion"]:focus-visible { outline-color: Highlight; }
  }
`;

// designs/compact/others/theme-editor.ts
var d37 = theme_editor_default.sizes.default;
var { editor } = theme_editor_default.variants;
var c16 = theme_editor_default.colors;
var themeEditor = {
  icons: { reset: icons.reset, image: icons.image, ...iconRoles("check") },
  options: {
    scheme: theme_editor_default.scheme
  },
  styles: [themeEditorFrame(d37), i`
    :host { color: ${color(editor.text)}; font-family: ${font}; }
    [part="label"] { font-weight: 600; color: ${color(c16.label)}; }
    /* The line between the source color and the palettes. */
    [part="derive"] { border-bottom: 1px solid ${color(editor.divider)}; }
    [part="suggestion"] { border-radius: 50%; box-shadow: inset 0 0 0 1px ${color(editor["tone-outline"])}; }
    [part="suggestion"]:focus-visible { ${focusRing} }
    [part="suggestion"]:disabled { opacity: .38; }
    [part="status"] { color: ${color(editor.status)}; }
    [part="tones"] { box-shadow: inset 0 0 0 1px ${color(editor["tone-outline"])}; }
    ${themeEditorForced}
  `]
};

// designs/compact/design.ts
var compact = { button, "icon-button": iconButton, badge, checkbox, switch: toggleSwitch, "segmented-button": segmentedButton, "area-checkbox": areaCheckbox, "area-radio": areaRadio, slider, "range-slider": rangeSlider, progress, "field-text": fieldText, "area-text": areaText, "field-number": fieldNumber, "field-file": fieldFile, "area-file": areaFile, chip, "field-date": fieldDate, "field-time": fieldTime, "field-color": fieldColor, "field-date-range": fieldDateRange, select, "field-option": fieldOption, "area-chip": areaChip, menu, list, tree, "data-table": dataTable, dialog, tabs, breadcrumbs, "entry-list": entryList, entry, "entry-group": entryGroup, tooltip, tag, snackbar, "theme-editor": themeEditor };

// components/shared/aria.ts
var HOST_ARIA = ["aria-label", "aria-labelledby", "aria-describedby", "aria-description"];
var ids = (value) => (value ?? "").split(/\s+/).filter(Boolean);
function resolve(node, list) {
  const root = node.getRootNode();
  const found = list.map((id) => root.getElementById?.(id) ?? null);
  return { found: found.filter((e) => !!e), missing: found.includes(null) };
}
var applied = new WeakMap;
function clearHostAria(host) {
  for (const [control, attributes] of applied.get(host) ?? []) {
    for (const [name, value] of attributes) {
      if (name === "aria-labelledby")
        control.ariaLabelledByElements = null;
      if (name === "aria-describedby")
        control.ariaDescribedByElements = null;
      if (value === null)
        control.removeAttribute(name);
      else
        control.setAttribute(name, value);
    }
  }
  applied.delete(host);
}
function textOf(host, id, text) {
  const root = host.shadowRoot;
  let span = root.getElementById(id);
  if (!span) {
    span = document.createElement("span");
    span.id = id;
    span.hidden = true;
    root.append(span);
  }
  span.textContent = text;
  return span;
}
function applyHostAria(host, targets) {
  const labelledBy = resolve(host, ids(host.getAttribute("aria-labelledby")));
  const describedBy = resolve(host, ids(host.getAttribute("aria-describedby")));
  const label = host.getAttribute("aria-label"), description = host.getAttribute("aria-description");
  const changed = new Map;
  for (const { control, named, nameSuffix = [] } of targets) {
    if (!control)
      continue;
    const attributes = new Map, keep = (name) => attributes.set(name, control.getAttribute(name));
    const own = ids(control.getAttribute("aria-describedby"));
    const root = control.getRootNode(), inside = (list) => list.map((id) => root.getElementById(id)).filter((e) => !!e);
    const suffix = inside(nameSuffix);
    if (!named && (labelledBy.found.length || label)) {
      keep("aria-labelledby");
      control.ariaLabelledByElements = labelledBy.found.length ? [...labelledBy.found, ...suffix] : [textOf(host, "host-label", label), ...suffix];
    }
    const page = describedBy.found.length ? describedBy.found : description ? [textOf(host, "host-description", description)] : [];
    if (page.length) {
      keep("aria-describedby");
      control.ariaDescribedByElements = [...inside(own), ...page];
    }
    if (attributes.size)
      changed.set(control, attributes);
  }
  if (changed.size)
    applied.set(host, changed);
  return labelledBy.missing || describedBy.missing;
}

// components/shared/facet-element.ts
var same = (a, b) => a.length === b.length && a.every((v, i) => v === b[i]);
function added(element) {
  let binding = element;
  while (!Object.hasOwn(binding, "component"))
    binding = Object.getPrototypeOf(binding);
  const own = element.elementStyles, base = binding.elementStyles;
  return base.every((s) => own.includes(s)) ? own.filter((s) => !base.includes(s)) : undefined;
}
var named = (fields) => fields;

class FacetElement extends i3 {
  internals = this.attachInternals();
  syncing = false;
  ready = false;
  ariaObserver = new MutationObserver(() => this.requestUpdate());
  pageObserver;
  static component;
  static defaults;
  stopWaiting;
  adopted;
  setByPage = new Set;
  takingDefaults = false;
  constructor() {
    super();
    const ctor = this.constructor, name = ctor.component;
    this.takeDefaults(name !== undefined && added(ctor) ? designs.entry(name) : undefined);
  }
  takeDefaults(entry) {
    const own = this.constructor.defaults ?? {}, given = named(entry?.defaults) ?? {};
    this.takingDefaults = true;
    try {
      for (const key of Object.keys(own))
        if (!this.setByPage.has(key))
          this[key] = Object.hasOwn(given, key) ? given[key] : own[key];
    } finally {
      this.takingDefaults = false;
    }
  }
  adoptDesign(root, name, extra) {
    const entry = designs.entry(name);
    if (!entry)
      return false;
    S(root, [...[entry.styles].flat(Infinity), ...extra]);
    this.adopted = entry;
    this.takeDefaults(entry);
    this.designAdopted();
    this.requestUpdate();
    return true;
  }
  requestUpdate(name, oldValue, options, ...rest) {
    super.requestUpdate(name, oldValue, options, ...rest);
    const own = this.constructor.defaults;
    if (typeof name === "string" && own && Object.hasOwn(own, name) && !this.takingDefaults)
      this.setByPage?.add(name);
    if (name !== undefined && !options?.state)
      this.syncForm();
  }
  connectedCallback() {
    super.connectedCallback();
    this.ready = true;
    this.ariaObserver.observe(this, { attributes: true, attributeFilter: HOST_ARIA });
    this.syncForm();
    this.takeDesign();
  }
  takeDesign() {
    const ctor = this.constructor, name = ctor.component, root = this.renderRoot;
    if (name === undefined || this.adopted || !(root instanceof ShadowRoot))
      return;
    const extra = added(ctor);
    if (!extra || this.adoptDesign(root, name, extra))
      return;
    this.stopWaiting ??= designs.onInstall(() => {
      this.stopWaiting?.();
      this.stopWaiting = undefined;
      this.adoptDesign(root, name, extra);
    });
  }
  designAdopted() {}
  designIcon = (name) => {
    const icons = named(this.adopted?.icons);
    return icons && Object.hasOwn(icons, name) ? icons[name] : A;
  };
  option = (name, own) => {
    const options = named(this.adopted?.options);
    return options && Object.hasOwn(options, name) ? options[name] : own;
  };
  disconnectedCallback() {
    super.disconnectedCallback();
    this.ariaObserver.disconnect();
    this.watchPage(false);
    this.stopWaiting?.();
    this.stopWaiting = undefined;
  }
  syncForm() {
    if (this.syncing || !this.ready || !this.isConnected || !this.constructor.formAssociated)
      return;
    this.syncing = true;
    try {
      this.willUpdate(new Map);
      this.formState();
    } finally {
      this.syncing = false;
    }
  }
  formState() {}
  ariaTargets() {
    return [];
  }
  update(changed) {
    clearHostAria(this);
    super.update(changed);
  }
  updated(changed = new Map) {
    super.updated(changed);
    this.formState();
    const targets = this.ariaTargets();
    this.watchPage(targets.length > 0 && applyHostAria(this, targets));
  }
  watchPage(on) {
    if (!on) {
      this.pageObserver?.disconnect();
      this.pageObserver = undefined;
    } else if (!this.pageObserver) {
      this.pageObserver = new MutationObserver(() => this.requestUpdate());
      this.pageObserver.observe(this.getRootNode(), { childList: true, subtree: true, attributes: true, attributeFilter: ["id"] });
    }
  }
  emit(reaction) {
    if (reaction)
      this.dispatchEvent(new Event(reaction, { bubbles: true, composed: true }));
  }
  submit(value) {
    if (!Array.isArray(value)) {
      this.internals.setFormValue(value);
      return;
    }
    const name = this.getAttribute("name") ?? "", data = new FormData;
    for (const entry of value)
      data.append(name, entry);
    this.internals.setFormValue(name && value.length ? data : null);
  }
  validate(problem, anchor, flags = { customError: true }) {
    this.internals.setValidity(problem ? flags : {}, problem, anchor ?? undefined);
  }
}

export { install, b, w, E, A, j, i3, buttonHeadless, fieldHeadless, pickerButtonHeadless, panelHeadless, iconButtonHeadless, badgeHeadless, checkboxHeadless, switchHeadless, tooltipHeadless, tooltipElementHeadless, segmentedButtonHeadless, areaCheckboxHeadless, areaRadioHeadless, sliderHeadless, rangeSliderHeadless, headlessProgressSize, progressHeadless, fieldTextHeadless, menuHeadless, areaTextHeadless, fieldNumberHeadless, fieldFileHeadless, areaFileHeadless, chipHeadless, calendarHeadless, timePickerHeadless, fieldColorHeadless, fieldDateRangeHeadless, selectHeadless, fieldOptionHeadless, areaChipHeadless, listHeadless, treeHeadless, dataTableHeadless, dialogHeadless, tabsHeadless, breadcrumbsHeadless, entryListHeadless, entryHeadless, entryGroupHeadless, tagHeadless, snackbarHeadless, themeEditorHeadless, compact, same, FacetElement };
