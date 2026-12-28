import {
  i3,
  b,
  A,
  same,
  px,
  color,
  tint,
  font,
  focusRing
} from "./jpbq8dsq.js";
import {
  c
} from "./y06eab6t.js";
import {
  FieldElement
} from "./3n1cw6xd.js";
import {
  icons
} from "./av7xs81f.js";
import {
  formatSize,
  FileBehavior
} from "./z4hw80wq.js";
// components/values/area-file/spec/design.compact.json
var design_compact_default = {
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

// components/values/area-file/behavior.ts
class AreaFileBehavior extends FileBehavior {
}

// components/values/area-file/element.ts
class AreaFileElement extends FieldElement {
  static properties = {
    accept: {},
    multiple: { type: Boolean },
    maxSize: { type: Number, attribute: "max-size" },
    files: { attribute: false }
  };
  behavior = new AreaFileBehavior((reaction) => this.react(reaction));
  dragging = 0;
  follow = -1;
  constructor() {
    super();
    this.accept = "";
    this.multiple = false;
    this.maxSize = 0;
    this.files = [];
    this.addEventListener("focusout", () => this.behavior.commit());
  }
  react(reaction) {
    if (!same(this.files, this.behavior.state.files))
      this.files = [...this.behavior.state.files];
    this.requestUpdate();
    this.emit(reaction);
  }
  push() {
    const s = this.behavior.state;
    const config = {
      accept: this.accept,
      multiple: this.multiple,
      maxSize: this.maxSize || 0,
      locale: this.texts.lang,
      required: this.required,
      disabled: this.disabled,
      customError: this.error
    };
    const changed = Object.keys(config).some((key) => s[key] !== config[key]);
    if (changed || !same(s.files, this.files))
      this.behavior.configure({ ...config, files: this.files });
  }
  willUpdate() {
    this.push();
  }
  formState() {
    this.submit(this.files);
    this.validate(this.disabled ? "" : this.texts.problem(this.behavior.problem), this.find("button"));
  }
  updated() {
    super.updated();
    if (this.follow < 0)
      return;
    const chips = this.renderRoot.querySelectorAll('[part="file"]');
    (chips[Math.min(this.follow, chips.length - 1)] ?? this.find("button")).focus();
    this.follow = -1;
  }
  formResetCallback() {
    this.behavior.reset();
  }
  find(name) {
    return this.renderRoot.querySelector(`[part~="${name}"]`);
  }
  ariaTargets() {
    return [{ control: this.renderRoot.querySelector('[part="field"]'), named: !!this.label }];
  }
  render() {
    const { error, files, locale } = this.behavior.state, m = this.texts.messages;
    return b`
      <div part="field" class="${error ? "error" : ""} ${this.dragging ? "dragging" : ""} ${files.length ? "with-files" : ""}" role="group" aria-labelledby=${this.label ? "label" : A}
        @dragenter=${this.onDrag} @dragover=${this.onDrag} @dragleave=${this.onLeave} @drop=${this.onDrop}>
        <span part="label" id="label">${this.labelContent}</span>
        <div part="zone" @click=${this.onZone}>
          <span part="files" role="group" aria-label=${m.chosenFiles} ?hidden=${!files.length}>${c(files, (file) => file, (file, i) => b`
            <h5-chip part="file" removable ?disabled=${this.disabled} @remove=${(e) => this.removeFile(e, i)}><svg slot="icon" part="file-icon" viewBox="0 0 24 24"
              aria-hidden="true">${this.icons.file}</svg><span part="name">${file.name}</span> <span part="size">${formatSize(file.size, locale)}</span></h5-chip>`)}</span>
          <svg part="icon" viewBox="0 0 24 24" aria-hidden="true" ?hidden=${files.length > 0}>${this.icons.upload}</svg>
          <span part="choose">
            <button part="button" type="button" aria-describedby="label support" ?disabled=${this.disabled}
              @click=${this.choose}>${this.multiple ? m.chooseFiles : m.chooseFile}</button>
            <span part="hint">${this.multiple ? m.dropFiles : m.dropFile}</span>
          </span>
        </div>
        <input part="input" type="file" hidden tabindex="-1" accept=${this.accept} ?multiple=${this.multiple} ?disabled=${this.disabled}
          @change=${this.onPicked} @input=${(e) => e.stopPropagation()} @cancel=${(e) => e.stopPropagation()}>
      </div>
      ${this.supportText(error, false)}`;
  }
  choose() {
    if (this.disabled)
      return;
    this.push();
    this.find("input").click();
  }
  onZone(e) {
    if (!e.target.closest("button, h5-chip"))
      this.choose();
  }
  onPicked(e) {
    e.stopPropagation();
    const input = e.target;
    this.push();
    this.behavior.add([...input.files ?? []]);
    input.value = "";
  }
  removeFile(e, index) {
    e.stopPropagation();
    this.push();
    this.behavior.remove(index);
    this.follow = index;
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

// components/values/area-file/renderers/compact.ts
var d = design_compact_default.sizes.default;
var { zone, dragging, file } = design_compact_default.variants;
var c2 = design_compact_default.colors;

class H5AreaFile2 extends AreaFileElement {
  icons = { upload: icons.upload, file: icons.file };
  static styles = [i3`
    :host { display: inline-block; width: 320px; max-width: 100%; vertical-align: top; font-family: ${font}; }
    [part="field"] { display: flex; flex-direction: column; }
    [part="label"] { margin-bottom: ${px(d.labelGap)}; font-size: ${px(d.labelSize)}; line-height: ${px(d.labelLineHeight)}; font-weight: 500; color: ${color(c2.label)}; }
    [part="label"]:empty { display: none; }

    [part="zone"] {
      --line: ${color(zone.outline)};
      display: flex; flex-direction: column; align-items: center; padding: ${px(d.padding)}; border-radius: ${px(d.radius)};
      background: ${color(zone.container)}; outline: ${px(d.outline)} dashed var(--line); outline-offset: ${px(-d.outline)}; cursor: pointer; text-align: center;
    }
    [part="zone"]:hover { --line: ${color(c2.hover)}; }
    .error [part="zone"] { --line: ${color(c2.error)}; }
    .dragging [part="zone"] { --line: ${color(dragging.outline)}; background: ${color(dragging.container)}; outline: ${px(d.outlineDrag)} solid var(--line); outline-offset: ${px(-d.outlineDrag)}; }
    [part="icon"] { width: ${px(d.icon)}; height: ${px(d.icon)}; margin-bottom: ${px(d.iconGap)}; fill: ${color(zone.icon)}; }

    [part="button"] {
      box-sizing: border-box; height: ${px(d.buttonHeight)}; padding: 0 ${px(d.buttonPadding)}; border: 0; border-radius: ${px(d.buttonRadius)};
      --container: ${color(zone.container)}; background: var(--container); box-shadow: inset 0 0 0 ${px(d.outline)} ${color(zone.buttonOutline)}; color: ${color(zone.button)}; cursor: pointer;
      font: inherit; font-size: ${px(d.buttonFontSize)}; line-height: 20px; outline: none;
    }
    [part="button"]:hover { background: ${tint("var(--container)", 6)}; }
    [part="button"]:active { background: ${tint("var(--container)", 12)}; }
    [part="button"]:focus-visible { ${focusRing} }
    [part="hint"] { margin-top: ${px(d.hintGap)}; font-size: ${px(d.hintSize)}; line-height: ${px(d.hintLineHeight)}; color: ${color(zone.hint)}; }

    [part="icon"][hidden], [part="files"][hidden] { display: none; }
    [part="choose"] { display: flex; flex-direction: column; align-items: center; }
    /* With files: the chips at the top of the area, below them button and hint in a row. */
    .with-files [part="zone"] { align-items: stretch; text-align: left; }
    .with-files [part="choose"] { flex-direction: row; flex-wrap: wrap; gap: 0 ${px(d.chooseGap)}; }
    .with-files [part="hint"] { margin-top: 0; }
    [part="files"] { display: flex; flex-wrap: wrap; gap: ${px(d.chipGap)}; margin-bottom: ${px(d.filesGap)}; }
    [part="file"] { max-width: 100%; }
    [part="file-icon"] { fill: ${color(file.icon)}; }
    [part="name"] { color: ${color(file.name)}; }
    [part="size"] { color: ${color(file.size)}; font-variant-numeric: tabular-nums; }

    [part="support"] { padding-top: ${px(d.supportGap)}; font-size: ${px(d.supportSize)}; line-height: ${px(d.supportLineHeight)}; color: ${color(c2.supporting)}; }
    [part="support"].error { color: ${color(c2.error)}; }
    [part="support"].empty { display: none; }
    :host([disabled]) { opacity: .45; }
    :host([disabled]) [part="zone"] { pointer-events: none; }
    @media (forced-colors: active) {
      [part="zone"] { outline-color: CanvasText; }
      .dragging [part="zone"] { outline-color: Highlight; }
      [part="button"] { border: 1px solid ButtonText; }
      :is([part="icon"], [part="file-icon"]) { fill: CanvasText; }
    }
  `];
}
customElements.define("h5-area-file", H5AreaFile2);
export { H5AreaFile2 };
