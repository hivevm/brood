import {
  i3,
  b,
  A,
  i4,
  FacetElement,
  px,
  color,
  font,
  focusRing
} from "./jpbq8dsq.js";
import {
  Texts
} from "./0te2d7wn.js";
import {
  icons
} from "./av7xs81f.js";
// components/others/theme-editor/spec/design.compact.json
var design_compact_default = {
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

// components/shared/tones.ts
var EPSILON = 216 / 24389;
var KAPPA = 24389 / 27;
var WHITE = [0.95047, 1, 1.08883];
var linear = (c) => c <= 0.04045 ? c / 12.92 : ((c + 0.055) / 1.055) ** 2.4;
var gamma = (c) => c <= 0.0031308 ? 12.92 * c : 1.055 * c ** (1 / 2.4) - 0.055;
var f = (t) => t > EPSILON ? Math.cbrt(t) : (KAPPA * t + 16) / 116;
var fInverse = (t) => t ** 3 > EPSILON ? t ** 3 : (116 * t - 16) / KAPPA;
var isHex = (value) => typeof value === "string" && /^#[0-9a-f]{6}$/i.test(value);
function fromHex(hex) {
  const n = parseInt(hex.slice(1), 16);
  return [n >> 16 & 255, n >> 8 & 255, n & 255].map((c) => linear(c / 255));
}
function toHex(rgb) {
  return `#${rgb.map((c) => Math.round(gamma(Math.min(1, Math.max(0, c))) * 255).toString(16).padStart(2, "0")).join("")}`;
}
function lch(hex) {
  const [r, g, b] = fromHex(hex);
  const x = f((0.4124564 * r + 0.3575761 * g + 0.1804375 * b) / WHITE[0]);
  const y = f(0.2126729 * r + 0.7151522 * g + 0.072175 * b);
  const z = f((0.0193339 * r + 0.119192 * g + 0.9503041 * b) / WHITE[2]);
  const a = 500 * (x - y), bb = 200 * (y - z);
  return { l: 116 * y - 16, c: Math.hypot(a, bb), h: (Math.atan2(bb, a) * 180 / Math.PI + 360) % 360 };
}
var tone = (hex) => lch(hex).l;
function rgbOf({ l, c, h }) {
  const angle = h * Math.PI / 180, fy = (l + 16) / 116;
  const fx = fy + c * Math.cos(angle) / 500, fz = fy - c * Math.sin(angle) / 200;
  const x = fInverse(fx) * WHITE[0], y = l > KAPPA * EPSILON ? fy ** 3 : l / KAPPA, z = fInverse(fz) * WHITE[2];
  return [
    3.2404542 * x - 1.5371385 * y - 0.4985314 * z,
    -0.969266 * x + 1.8760108 * y + 0.041556 * z,
    0.0556434 * x - 0.2040259 * y + 1.0572252 * z
  ];
}
var inGamut = (rgb) => rgb.every((c) => c >= -0.000001 && c <= 1 + 0.000001);
function colorOf(l, c, h) {
  if (l <= 0)
    return "#000000";
  if (l >= 100)
    return "#ffffff";
  if (inGamut(rgbOf({ l, c, h })))
    return toHex(rgbOf({ l, c, h }));
  let low = 0, high = c;
  for (let i = 0;i < 24; i++) {
    const mid = (low + high) / 2;
    if (inGamut(rgbOf({ l, c: mid, h })))
      low = mid;
    else
      high = mid;
  }
  return toHex(rgbOf({ l, c: low, h }));
}
function tonalPalette(hex, maxChroma = Infinity) {
  const { c, h } = lch(hex), chroma = Math.min(c, maxChroma);
  const cache = new Map;
  return (t) => {
    let color = cache.get(t);
    if (!color)
      cache.set(t, color = colorOf(t, chroma, h));
    return color;
  };
}
var GRAY = 5;
var DERIVED_TONE = 50;
function derive(source, { hue = 0, chroma }) {
  if (!hue && chroma === undefined)
    return source.toLowerCase();
  const { c, h } = lch(source);
  return colorOf(DERIVED_TONE, c < GRAY ? Math.min(c, chroma ?? c) : chroma ?? c, (h + hue + 360) % 360);
}

// components/others/theme-editor/behavior.ts
var EMPTY = { prefix: "", palettes: {}, roles: {} };
var same = (a, b) => Object.keys(a).length === Object.keys(b).length && Object.entries(a).every(([k, v]) => b[k] === v);

class ThemeEditorBehavior {
  notify;
  state = { scheme: EMPTY, colors: {}, suggestions: [], disabled: false };
  reported = {};
  constructor(notify = () => {}) {
    this.notify = notify;
  }
  configure(patch) {
    const before = this.state.colors;
    Object.assign(this.state, patch);
    this.state.colors = this.fit(this.state.colors);
    if (!same(before, this.state.colors))
      this.state.source = undefined;
    this.reported = { ...this.state.colors };
    this.notify();
  }
  get palettes() {
    return Object.keys(this.state.scheme.palettes);
  }
  own(palette) {
    return Object.hasOwn(this.state.colors, palette);
  }
  choose(palette, color, done = false) {
    if (this.state.disabled || !Object.hasOwn(this.state.scheme.palettes, palette) || !isHex(color))
      return;
    const value = color.toLowerCase();
    if (this.state.colors[palette] !== value) {
      this.state.colors = { ...this.state.colors, [palette]: value };
      if (this.state.scheme.palettes[palette].derive)
        this.state.source = undefined;
      this.notify("input");
    }
    if (done)
      this.commit();
  }
  get derived() {
    return this.palettes.filter((name) => this.state.scheme.palettes[name].derive);
  }
  derive(source, done = false) {
    if (this.state.disabled || !isHex(source))
      return;
    const value = source.toLowerCase();
    const colors = { ...this.state.colors };
    for (const name of this.derived)
      colors[name] = derive(value, this.state.scheme.palettes[name].derive);
    this.state.source = value;
    if (!same(colors, this.state.colors)) {
      this.state.colors = colors;
      this.notify("input");
    } else
      this.notify();
    if (done)
      this.commit();
  }
  suggest(colors) {
    if (this.state.disabled)
      return;
    this.state.suggestions = colors.filter(isHex).map((c) => c.toLowerCase());
    if (this.state.suggestions.length)
      this.derive(this.state.suggestions[0], true);
    else
      this.notify();
  }
  reset(palette) {
    if (this.state.disabled)
      return;
    const colors = palette === undefined ? {} : Object.fromEntries(Object.entries(this.state.colors).filter(([name]) => name !== palette));
    if (palette === undefined)
      this.state.source = undefined;
    if (same(colors, this.state.colors))
      return this.notify();
    this.state.colors = colors;
    this.notify("input");
    this.commit();
  }
  commit() {
    if (same(this.state.colors, this.reported))
      return;
    this.reported = { ...this.state.colors };
    this.notify("change");
  }
  get steps() {
    const { steps } = this.state.scheme;
    return steps ? Object.keys(steps).map(Number).sort((a, b) => steps[a] > steps[b] ? -1 : 1) : [100, 90, 80, 70, 60, 50, 40, 30, 20, 10, 0];
  }
  tone(step) {
    return this.state.scheme.steps?.[step] ?? step;
  }
  palette(palette) {
    const color = this.state.colors[palette];
    return color ? tonalPalette(color, this.state.scheme.palettes[palette]?.maxChroma) : undefined;
  }
  get roles() {
    const palettes = new Map(this.palettes.map((name) => [name, this.palette(name)]));
    return Object.fromEntries(Object.entries(this.state.scheme.roles).flatMap(([role, [name, light, dark]]) => {
      const palette = palettes.get(name);
      return palette ? [[role, [palette(this.tone(light)), palette(this.tone(dark))]]] : [];
    }));
  }
  get declarations() {
    return Object.fromEntries(Object.entries(this.roles).map(([role, [light, dark]]) => [`${this.state.scheme.prefix}${role}`, light === dark ? light : `light-dark(${light}, ${dark})`]));
  }
  get css() {
    const lines = Object.entries(this.declarations).map(([name, value]) => `  ${name}: ${value};`);
    if (!lines.length)
      return "";
    const own = Object.entries(this.state.colors).map(([name, color]) => `${name} ${color}`).join(", ");
    return `/* Own colors: ${own} */
:root {
${lines.join(`
`)}
}
`;
  }
  fit(colors) {
    return Object.fromEntries(Object.entries(colors ?? {}).filter(([name, color]) => Object.hasOwn(this.state.scheme.palettes, name) && isHex(color)).map(([name, color]) => [name, color.toLowerCase()]));
  }
}

// components/shared/image-colors.ts
var BITS = 4;
var GRAY2 = 5;
var LEAST_SHARE = 0.01;
var TARGET_CHROMA = 48;
var hex = (r, g, b) => `#${[r, g, b].map((c) => Math.round(c).toString(16).padStart(2, "0")).join("")}`;
var distance = (a, b) => 180 - Math.abs(Math.abs(a - b) - 180);
function imageColors(pixels, count = 4) {
  const shift = 8 - BITS, buckets = new Map;
  let total = 0;
  for (let i = 0;i + 3 < pixels.length; i += 4) {
    if (pixels[i + 3] < 255)
      continue;
    const r = pixels[i], g = pixels[i + 1], b = pixels[i + 2];
    const key = r >> shift << 2 * BITS | g >> shift << BITS | b >> shift;
    const bucket = buckets.get(key) ?? [0, 0, 0, 0];
    bucket[0]++;
    bucket[1] += r;
    bucket[2] += g;
    bucket[3] += b;
    buckets.set(key, bucket);
    total++;
  }
  if (!total)
    return [];
  const colors = [...buckets.values()].map(([n, r, g, b]) => {
    const color = hex(r / n, g / n, b / n);
    return { color, n, ...lch(color) };
  });
  const hues = new Float64Array(360);
  for (const { n, c, h } of colors)
    if (c >= GRAY2)
      hues[Math.floor(h) % 360] += n;
  const scored = colors.filter(({ c }) => c >= GRAY2).map((color) => {
    let near = 0;
    for (let d = -15;d <= 15; d++)
      near += hues[(Math.floor(color.h) + d + 360) % 360];
    const share = near / total;
    return { ...color, share, score: share * 70 + (color.c - TARGET_CHROMA) * (color.c < TARGET_CHROMA ? 0.1 : 0.3) };
  }).filter(({ share }) => share >= LEAST_SHARE).sort((a, b) => b.score - a.score);
  if (!scored.length)
    return [colors.reduce((a, b) => b.n > a.n ? b : a).color];
  let chosen = [];
  for (let least = 90;least >= 15; least--) {
    chosen = [];
    for (const color of scored) {
      if (chosen.every((other) => distance(other.h, color.h) >= least))
        chosen.push(color);
      if (chosen.length >= count)
        break;
    }
    if (chosen.length >= count)
      break;
  }
  return chosen.map(({ color }) => color);
}

// components/others/theme-editor/element.ts
var KEY_TONE = 40;
var IMAGE_SIZE = 128;
var same2 = (a, b) => Object.keys(a).length === Object.keys(b).length && Object.entries(a).every(([k, v]) => b[k] === v);

class ThemeEditorElement extends FacetElement {
  static shadowRootOptions = { ...i4.shadowRootOptions, delegatesFocus: true };
  static properties = {
    label: {},
    value: { attribute: false },
    target: { attribute: false },
    disabled: { type: Boolean, reflect: true }
  };
  texts = new Texts(this);
  behavior = new ThemeEditorBehavior((reaction) => this.react(reaction));
  given = {};
  applied = new Map;
  themeColors = {};
  canvas;
  status = "";
  themeWatch = new MutationObserver(() => this.readTheme());
  constructor() {
    super();
    this.label = "";
    this.value = {};
    this.disabled = false;
  }
  connectedCallback() {
    super.connectedCallback();
    if (this.target === undefined)
      this.target = document.documentElement;
    this.themeWatch.observe(document.documentElement, { attributes: true, attributeFilter: ["data-h5-theme", "class"] });
  }
  disconnectedCallback() {
    super.disconnectedCallback();
    this.themeWatch.disconnect();
  }
  get css() {
    this.push();
    return this.behavior.css;
  }
  refresh() {
    this.readTheme();
  }
  react(reaction) {
    this.value = this.given = { ...this.behavior.state.colors };
    this.requestUpdate();
    this.emit(reaction);
  }
  push() {
    const s = this.behavior.state;
    if (s.scheme !== this.scheme || s.disabled !== this.disabled || !same2(this.value, this.given)) {
      this.behavior.configure({ scheme: this.scheme, disabled: this.disabled, colors: this.value });
    }
  }
  willUpdate() {
    this.push();
  }
  updated() {
    super.updated();
    this.apply();
    this.readTheme();
  }
  apply() {
    const declarations = this.behavior.declarations;
    for (const [element, names] of this.applied) {
      for (const name of names)
        if (element !== this.target || !(name in declarations))
          element.style.removeProperty(name);
    }
    this.applied.clear();
    if (!this.target)
      return;
    for (const [name, value] of Object.entries(declarations))
      this.target.style.setProperty(name, value);
    this.applied.set(this.target, new Set(Object.keys(declarations)));
  }
  readTheme() {
    const probe = this.renderRoot.querySelector('[part="probe"]');
    if (!probe)
      return;
    this.canvas ??= document.createElement("canvas").getContext("2d");
    probe.style.colorScheme = "light";
    const colors = { ...this.themeColors };
    for (const [name, { key }] of Object.entries(this.scheme.palettes)) {
      if (this.behavior.own(name) && this.target)
        continue;
      probe.style.color = `var(${this.scheme.prefix}${key})`;
      const value = getComputedStyle(probe).color;
      if (!this.canvas)
        continue;
      this.canvas.fillStyle = "#000000";
      this.canvas.fillStyle = value;
      colors[name] = String(this.canvas.fillStyle);
    }
    if (same2(colors, this.themeColors))
      return;
    this.themeColors = colors;
    this.requestUpdate();
  }
  paletteLabel(name) {
    return this.texts.messages.palettes[name] ?? name.replace(/-/g, " ").replace(/^./, (c) => c.toUpperCase());
  }
  ariaTargets() {
    return [{ control: this.renderRoot.querySelector('[part="palettes"]'), named: !!this.label }];
  }
  render() {
    const m = this.texts.messages, { disabled } = this, b2 = this.behavior;
    return b`
      <div part="label" id="label">${this.label}</div>
      <div part="palettes" role="group" aria-labelledby=${this.label ? "label" : A}>
        ${b2.derived.length ? this.sourceRow() : A}
        ${b2.palettes.map((name) => this.row(name))}
      </div>
      <div part="actions">${this.resetAllButton({ label: m.resetColors, disabled: disabled || !Object.keys(b2.state.colors).length, onClick: () => this.act(() => b2.reset()) })}</div>
      <span part="probe" hidden></span>`;
  }
  shown(name) {
    const theme = this.themeColors[name];
    return this.behavior.palette(name) ?? (theme ? tonalPalette(theme, this.scheme.palettes[name]?.maxChroma) : undefined);
  }
  fieldValue(name) {
    const palette = this.shown(name);
    return this.behavior.state.colors[name] ?? (palette ? palette(KEY_TONE) : "#000000");
  }
  sourceRow() {
    const b2 = this.behavior, m = this.texts.messages, { source, suggestions } = b2.state;
    const pass = (done) => (e) => {
      e.stopPropagation();
      this.act(() => b2.derive(e.target.value, done));
    };
    return b`<div part="derive">
      ${this.colorField({
      part: "source",
      name: "source",
      label: m.sourceColor,
      value: source ?? this.fieldValue(b2.derived[0]),
      supporting: m.sourceSupporting,
      disabled: this.disabled,
      onInput: pass(false),
      onChange: pass(true)
    })}
      ${this.imageButton({ label: m.fromImage, disabled: this.disabled, onClick: () => this.renderRoot.querySelector('[part="file"]')?.click() })}
      <input part="file" type="file" accept="image/*" hidden tabindex="-1" aria-hidden="true" @change=${this.onImage}>
      ${suggestions.length ? b`<div part="suggestions" role="group" aria-label=${m.imageColors}>${suggestions.map((color) => b`
        <button part="suggestion" type="button" aria-pressed=${String(color === source)} aria-label=${color} title=${color}
          ?disabled=${this.disabled} style=${`background:${color};color:${tone(color) > 60 ? "#000" : "#fff"}`}
          @click=${() => this.act(() => b2.derive(color, true))}>
          <svg viewBox="0 0 24 24" aria-hidden="true">${this.icons.check}</svg>
        </button>`)}</div>` : A}
      <div part="status" role="status">${this.status}</div>
    </div>`;
  }
  onImage = async (e) => {
    const input = e.target, file = input.files?.[0];
    input.value = "";
    if (!file)
      return;
    const m = this.texts.messages;
    try {
      const bitmap = await createImageBitmap(file, { resizeWidth: IMAGE_SIZE, resizeHeight: IMAGE_SIZE, resizeQuality: "medium" });
      const canvas = document.createElement("canvas");
      canvas.width = canvas.height = IMAGE_SIZE;
      const context = canvas.getContext("2d", { willReadFrequently: true });
      context.drawImage(bitmap, 0, 0);
      bitmap.close();
      const colors = imageColors(context.getImageData(0, 0, IMAGE_SIZE, IMAGE_SIZE).data);
      this.status = colors.length ? m.imageColorsFound(colors.length) : m.imageFailed;
      this.act(() => this.behavior.suggest(colors));
    } catch {
      this.status = m.imageFailed;
      this.requestUpdate();
    }
  };
  row(name) {
    const b2 = this.behavior, own = b2.own(name), label = this.paletteLabel(name), m = this.texts.messages;
    const palette = this.shown(name);
    const pass = (done) => (e) => {
      e.stopPropagation();
      this.act(() => b2.choose(name, e.target.value, done));
    };
    return b`<div part="palette" data-palette=${name}>
      <div part="tones" aria-hidden="true">${b2.steps.map((step) => b`<span part="tone" title=${String(step)}
        style=${palette ? `background:${palette(b2.tone(step))}` : A}></span>`)}</div>
      ${this.colorField({ part: "field", name, label, value: this.fieldValue(name), supporting: own ? m.ownColor : m.themeColor, disabled: this.disabled, onInput: pass(false), onChange: pass(true) })}
      ${this.resetButton({ label: m.resetColor(label), disabled: this.disabled || !own, onClick: () => this.act(() => b2.reset(name)) })}
    </div>`;
  }
  act(action) {
    this.push();
    action();
  }
}

// components/others/theme-editor/renderers/compact.ts
var d = design_compact_default.sizes.default;
var { editor } = design_compact_default.variants;
var c = design_compact_default.colors;

class H5ThemeEditor2 extends ThemeEditorElement {
  scheme = design_compact_default.scheme;
  icons = { reset: icons.reset, image: icons.image, check: icons.check };
  colorField(f) {
    return b`<h5-field-color part=${f.part} label=${f.label} supporting=${f.supporting} .value=${f.value}
      ?disabled=${f.disabled} @input=${f.onInput} @change=${f.onChange}></h5-field-color>`;
  }
  resetButton(b2) {
    return b`<h5-icon-button part="reset" aria-label=${b2.label} ?disabled=${b2.disabled} @click=${b2.onClick}>
      <svg viewBox="0 0 24 24" aria-hidden="true">${this.icons.reset}</svg>
    </h5-icon-button>`;
  }
  resetAllButton(b2) {
    return b`<h5-button part="reset-all" ?disabled=${b2.disabled} @click=${b2.onClick}>${b2.label}</h5-button>`;
  }
  imageButton(b2) {
    return b`<h5-button part="image" ?disabled=${b2.disabled} @click=${b2.onClick}>
      <svg slot="icon" viewBox="0 0 24 24" aria-hidden="true">${this.icons.image}</svg>${b2.label}
    </h5-button>`;
  }
  static styles = [i3`
    :host { display: block; max-width: ${px(d.width)}; color: ${color(editor.text)}; font-family: ${font}; }
    [part="label"] { margin-bottom: ${px(d.labelGap)}; font-size: ${px(d.labelSize)}; line-height: ${px(d.labelLineHeight)}; font-weight: 600; color: ${color(c.label)}; }
    [part="label"]:empty { display: none; }
    [part="palettes"] { display: flex; flex-direction: column; gap: ${px(d.rowGap)}; }
    /* Source color, image and its colors: above the palettes, apart from them. */
    [part="derive"] {
      display: flex; flex-wrap: wrap; align-items: flex-start; gap: ${px(d.gap)};
      padding-bottom: ${px(d.deriveGap)}; margin-bottom: ${px(d.deriveGap - d.rowGap)}; border-bottom: 1px solid ${color(editor.divider)};
    }
    [part="source"] { flex: 0 1 ${px(d.fieldWidth)}; min-width: 0; }
    [part="image"] { margin-top: ${px(d.fieldTop + (d.fieldHeight - d.imageButton) / 2)}; }
    [part="suggestions"] { display: flex; gap: ${px(d.suggestionGap)}; margin-top: ${px(d.fieldTop + (d.fieldHeight - d.suggestion) / 2)}; }
    [part="suggestion"] {
      display: grid; place-items: center; width: ${px(d.suggestion)}; height: ${px(d.suggestion)}; padding: 0; border: 0; border-radius: 50%;
      box-shadow: inset 0 0 0 1px ${color(editor["tone-outline"])}; cursor: pointer;
    }
    [part="suggestion"] svg { width: ${px(d.icon)}; height: ${px(d.icon)}; fill: currentColor; visibility: hidden; }
    [part="suggestion"][aria-pressed="true"] svg { visibility: visible; }
    [part="suggestion"]:focus-visible { ${focusRing} }
    [part="suggestion"]:disabled { cursor: default; opacity: .38; }
    [part="status"] { flex-basis: 100%; font-size: ${px(d.statusSize)}; color: ${color(editor.status)}; }
    [part="status"]:empty { display: none; }
    /* Tones, field and button always in one row: the tones take the room that is left. */
    [part="palette"] { display: flex; align-items: flex-start; gap: ${px(d.gap)}; }
    [part="tones"] {
      display: flex; flex: 1 1 0; min-width: ${px(d.tonesMinWidth)}; height: ${px(d.toneHeight)}; margin-top: ${px(d.fieldTop + (d.fieldHeight - d.toneHeight) / 2)};
      border-radius: ${px(d.toneRadius)}; overflow: hidden; box-shadow: inset 0 0 0 1px ${color(editor["tone-outline"])};
    }
    [part="tone"] { flex: 1; }
    [part="field"] { flex: 0 0 ${px(d.fieldWidth)}; min-width: 0; }
    [part="reset"] { flex: none; margin-top: ${px(d.fieldTop + (d.fieldHeight - d.button) / 2)}; }
    [part="actions"] { margin-top: ${px(d.actionsGap)}; }
    @media (forced-colors: active) {
      [part="tones"], [part="suggestion"] { border: 1px solid CanvasText; forced-color-adjust: none; }
      [part="suggestion"]:focus-visible { outline-color: Highlight; }
    }
  `];
}
customElements.define("h5-theme-editor", H5ThemeEditor2);
export { H5ThemeEditor2 };
