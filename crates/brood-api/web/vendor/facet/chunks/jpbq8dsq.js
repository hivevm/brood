// node_modules/@lit/reactive-element/css-tag.js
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
var r2 = (t) => new n(typeof t == "string" ? t : t + "", undefined, s);
var i3 = (t, ...e) => {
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
  return r2(e);
})(t) : t;

// node_modules/@lit/reactive-element/reactive-element.js
var { is: i, defineProperty: e2, getOwnPropertyDescriptor: h, getOwnPropertyNames: r, getOwnPropertySymbols: o2, getPrototypeOf: n2 } = Object;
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
var f = (t, s) => !i(t, s);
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
      const t = this.properties, s = [...r(t), ...o2(t)];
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

// node_modules/lit-html/lit-html.js
var t2 = globalThis;
var i2 = (t) => t;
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
      const s = i2(t).nextSibling;
      i2(t).remove(), t = s;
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
// node_modules/lit-element/lit-element.js
var s3 = globalThis;

class i4 extends y {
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
i4._$litElement$ = true, i4["finalized"] = true, s3.litElementHydrateSupport?.({ LitElement: i4 });
var o4 = s3.litElementPolyfillSupport;
o4?.({ LitElement: i4 });
(s3.litElementVersions ??= []).push("4.2.2");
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

class FacetElement extends i4 {
  internals = this.attachInternals();
  syncing = false;
  ready = false;
  ariaObserver = new MutationObserver(() => this.requestUpdate());
  pageObserver;
  requestUpdate(name, oldValue, options, ...rest) {
    super.requestUpdate(name, oldValue, options, ...rest);
    if (name !== undefined && !options?.state)
      this.syncForm();
  }
  connectedCallback() {
    super.connectedCallback();
    this.ready = true;
    this.ariaObserver.observe(this, { attributes: true, attributeFilter: HOST_ARIA });
    this.syncForm();
  }
  disconnectedCallback() {
    super.disconnectedCallback();
    this.ariaObserver.disconnect();
    this.watchPage(false);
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

// components/shared/css.ts
var px = (n) => r2(`${n}px`);
var dropdown = i3`
  position-anchor: --field; position-area: block-end span-inline-end; justify-self: start;
  position-try-fallbacks: flip-block, flip-inline, flip-block flip-inline;
  box-sizing: border-box; inset: auto; margin: 4px 0; border: 0; max-width: calc(100vw - 16px); overflow-y: auto;`;

// components/shared/compact/css.ts
var color = (role) => r2(`var(--h5-compact-${role})`);
var tint = (container, percent) => r2(`color-mix(in srgb, currentColor ${percent}%, ${container})`);
var font = i3`var(--h5-compact-typeface, Inter, Roboto, system-ui, sans-serif)`;
var focusRing = i3`outline: 2px solid ${color("accent")}; outline-offset: 2px;`;

export { r2, i3, b, w, E, A, j, i4, same, FacetElement, px, dropdown, color, tint, font, focusRing };
