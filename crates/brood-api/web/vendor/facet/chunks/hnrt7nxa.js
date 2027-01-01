import {
  install,
  b,
  A,
  fieldFileHeadless,
  compact
} from "./qe1tmd43.js";
import {
  FieldElement
} from "./p6233tyh.js";
import {
  leading,
  clearButton,
  trailing,
  sides
} from "./2gkxw3wf.js";
import {
  formatSize,
  FileBehavior
} from "./z4hw80wq.js";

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
  static component = "field-file";
  static styles = fieldFileHeadless;
  static defaults = { variant: "outlined" };
  static properties = {
    variant: { reflect: true },
    accept: {},
    maxSize: { type: Number, attribute: "max-size" },
    file: { attribute: false }
  };
  behavior = new FieldFileBehavior((reaction) => this.react(reaction));
  dragging = 0;
  constructor() {
    super();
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
      ...this.clearable ? [clearButton(m.clear, this.designIcon("clear"), () => this.onClear())] : [],
      b`<button part="button" id="button" type="button" aria-label=${m.chooseFile} data-tooltip=${m.chooseFile} aria-labelledby="label button" aria-describedby="value support"
        ?disabled=${this.disabled} @click=${this.choose}><svg part="icon" viewBox="0 0 24 24" aria-hidden="true">${this.designIcon("choose")}</svg></button>`
    ];
    const side = sides(this, buttons.length);
    return b`
      <div part="field" class="${error ? "error" : ""} ${file ? "populated" : ""} ${this.dragging ? "dragging" : ""} ${side.classes}" style=${side.style}
        @dragenter=${this.onDrag} @dragover=${this.onDrag} @dragleave=${this.onLeave} @drop=${this.onDrop}>
        ${leading(this, () => this.requestUpdate())}
        <span part="input" id="value" class="control" @click=${this.choose}>${file ? b`<span part="chip" title=${formatSize(file.size, locale)}><svg
          part="file-icon" viewBox="0 0 24 24" aria-hidden="true">${this.designIcon("file")}</svg><span part="chip-label">${file.name}</span></span>` : A}</span>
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

// components/values/field-file/tag.ts
class H5FieldFile2 extends FieldFileElement {
}
customElements.define("h5-field-file", H5FieldFile2);

// dist/browser/facet-compact-0.2.0.entries/field-file.ts
install(compact);

export { H5FieldFile2 };
