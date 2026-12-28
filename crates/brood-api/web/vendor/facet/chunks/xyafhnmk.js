import {
  i3,
  b,
  A,
  px,
  color
} from "./jpbq8dsq.js";
import {
  FieldElement
} from "./3n1cw6xd.js";
import {
  icons
} from "./av7xs81f.js";
import {
  leading,
  clearButton,
  trailing,
  sides
} from "./05m0z5mv.js";
import {
  compactFieldStyles,
  compactSideStyles
} from "./h6jsxw5k.js";
import {
  formatSize,
  FileBehavior
} from "./z4hw80wq.js";
// components/values/field-file/spec/design.compact.json
var design_compact_default = {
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

// components/values/field-file/behavior.ts
class FieldFileBehavior extends FileBehavior {
  configure(patch) {
    super.configure({ ...patch, multiple: false });
  }
  get file() {
    return this.state.files[0] ?? null;
  }
}

// components/values/field-file/element.ts
class FieldFileElement extends FieldElement {
  static properties = {
    variant: { reflect: true },
    accept: {},
    maxSize: { type: Number, attribute: "max-size" },
    file: { attribute: false }
  };
  behavior = new FieldFileBehavior((reaction) => this.react(reaction));
  dragging = 0;
  constructor(variant) {
    super();
    this.variant = variant;
    this.accept = "";
    this.maxSize = 0;
    this.file = null;
    this.addEventListener("focusout", () => this.behavior.commit());
  }
  react(reaction) {
    if (this.file !== this.behavior.file)
      this.file = this.behavior.file;
    this.requestUpdate();
    this.emit(reaction);
  }
  push() {
    const s = this.behavior.state;
    const config = {
      accept: this.accept,
      maxSize: this.maxSize || 0,
      locale: this.texts.lang,
      required: this.required,
      disabled: this.disabled,
      customError: this.error
    };
    const changed = Object.keys(config).some((key) => s[key] !== config[key]);
    if (changed || this.behavior.file !== this.file)
      this.behavior.configure({ ...config, files: this.file ? [this.file] : [] });
  }
  willUpdate() {
    this.push();
  }
  formState() {
    this.submit(this.file);
    this.validate(this.disabled ? "" : this.texts.problem(this.behavior.problem), this.find("button"));
  }
  formResetCallback() {
    this.behavior.reset();
  }
  find(name) {
    return this.renderRoot.querySelector(`[part~="${name}"]`);
  }
  get clearable() {
    return !this.required && this.behavior.canClear;
  }
  ariaTargets() {
    return [{ control: this.renderRoot.querySelector("#button"), named: !!this.label, nameSuffix: ["button"] }];
  }
  render() {
    const { error, locale } = this.behavior.state, file = this.behavior.file, m = this.texts.messages;
    const buttons = [
      ...this.clearable ? [clearButton(m.clear, this.icons.clear, () => this.onClear())] : [],
      b`<button part="button" id="button" type="button" aria-label=${m.chooseFile} data-tooltip=${m.chooseFile} aria-labelledby="label button" aria-describedby="value support"
        ?disabled=${this.disabled} @click=${this.choose}><svg part="icon" viewBox="0 0 24 24" aria-hidden="true">${this.icons.choose}</svg></button>`
    ];
    const side = sides(this, buttons.length);
    return b`
      <div part="field" class="${error ? "error" : ""} ${file ? "populated" : ""} ${this.dragging ? "dragging" : ""} ${side.classes}" style=${side.style}
        @dragenter=${this.onDrag} @dragover=${this.onDrag} @dragleave=${this.onLeave} @drop=${this.onDrop}>
        ${leading(this, () => this.requestUpdate())}
        <span part="input" id="value" class="control" @click=${this.choose}>${file ? b`<span part="chip" title=${formatSize(file.size, locale)}><svg
          part="file-icon" viewBox="0 0 24 24" aria-hidden="true">${this.icons.file}</svg><span part="chip-label">${file.name}</span></span>` : A}</span>
        ${trailing(buttons, this.tooltip)}
        <span part="label" id="label">${this.labelContent}</span>
      </div>
      <input id="native" type="file" hidden tabindex="-1" accept=${this.accept} ?disabled=${this.disabled}
        @change=${this.onPicked} @input=${(e) => e.stopPropagation()} @cancel=${(e) => e.stopPropagation()}>
      ${this.supportText(error, this.required)}`;
  }
  choose() {
    if (this.disabled)
      return;
    this.push();
    this.renderRoot.querySelector("#native").click();
  }
  onClear() {
    this.find("button").focus();
    this.push();
    this.behavior.clear();
  }
  onPicked(e) {
    e.stopPropagation();
    const input = e.target;
    this.push();
    this.behavior.add([...input.files ?? []]);
    input.value = "";
  }
  carries(e) {
    return !this.disabled && !!e.dataTransfer?.types.includes("Files");
  }
  onDrag(e) {
    if (!this.carries(e))
      return;
    e.preventDefault();
    e.dataTransfer.dropEffect = "copy";
    if (e.type !== "dragenter")
      return;
    this.dragging++;
    this.requestUpdate();
  }
  onLeave(e) {
    if (!this.carries(e))
      return;
    this.dragging = Math.max(0, this.dragging - 1);
    this.requestUpdate();
  }
  onDrop(e) {
    if (!this.carries(e))
      return;
    e.preventDefault();
    this.dragging = 0;
    this.push();
    this.behavior.add([...e.dataTransfer.files]);
    this.find("button").focus();
  }
}

// components/values/field-file/renderers/compact.ts
var d = design_compact_default.sizes.default;
var c = design_compact_default.colors;

class H5FieldFile2 extends FieldFileElement {
  icons = { choose: icons.attach, file: icons.file, clear: icons.close };
  constructor() {
    super("outlined");
  }
  static styles = [compactFieldStyles(d, { ...c, ...design_compact_default.variants.outlined }), compactSideStyles(d, c), i3`
    /* The chip takes the place of the input text. */
    .control { display: flex; align-items: center; cursor: pointer; }
    [part="chip"] {
      display: inline-flex; align-items: center; gap: ${px(d.chipGap)}; box-sizing: border-box; max-width: 100%; height: ${px(d.chipHeight)};
      padding: 0 6px 0 ${px(d.chipGap)}; border-radius: ${px(d.chipRadius)}; background: ${color(c.chip)}; color: ${color(c.chipText)};
      font-size: 12px; line-height: 16px;
    }
    [part="file-icon"] { flex: none; width: ${px(d.chipIcon)}; height: ${px(d.chipIcon)}; fill: currentColor; }
    [part="chip-label"] { overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
    [part="field"].dragging { --line: ${color(c.focus)}; --width: ${px(d.outlineFocus)}; }
    @media (forced-colors: active) { [part="chip"] { outline: 1px solid CanvasText; } }
  `];
}
customElements.define("h5-field-file", H5FieldFile2);
export { H5FieldFile2 };
