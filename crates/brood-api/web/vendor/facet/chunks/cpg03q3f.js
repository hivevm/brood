import {
  install,
  b,
  A,
  areaFileHeadless,
  compact,
  same
} from "./qe1tmd43.js";
import {
  c
} from "./he6ez6c7.js";
import {
  FieldElement
} from "./p6233tyh.js";
import {
  formatSize,
  FileBehavior
} from "./z4hw80wq.js";

// components/values/area-file/behavior.ts
class AreaFileBehavior extends FileBehavior {
}

// components/values/area-file/element.ts
class AreaFileElement extends FieldElement {
  static component = "area-file";
  static styles = areaFileHeadless;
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
    const fileIcon = this.designIcon("file");
    return b`
      <div part="field" class="${error ? "error" : ""} ${this.dragging ? "dragging" : ""} ${files.length ? "with-files" : ""}" role="group" aria-labelledby=${this.label ? "label" : A}
        @dragenter=${this.onDrag} @dragover=${this.onDrag} @dragleave=${this.onLeave} @drop=${this.onDrop}>
        <span part="label" id="label">${this.labelContent}</span>
        <div part="zone" @click=${this.onZone}>
          <span part="files" role="group" aria-label=${m.chosenFiles} ?hidden=${!files.length}>${c(files, (file) => file, (file, i) => b`
            <h5-chip part="file" removable ?disabled=${this.disabled} @remove=${(e) => this.removeFile(e, i)}>${fileIcon === A ? A : b`<svg slot="icon"
              part="file-icon" viewBox="0 0 24 24" aria-hidden="true">${fileIcon}</svg>`}<span part="name">${file.name}</span> <span part="size">${formatSize(file.size, locale)}</span></h5-chip>`)}</span>
          <svg part="icon" viewBox="0 0 24 24" aria-hidden="true" ?hidden=${files.length > 0}>${this.designIcon("upload")}</svg>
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

// components/values/area-file/tag.ts
class H5AreaFile2 extends AreaFileElement {
}
customElements.define("h5-area-file", H5AreaFile2);

// dist/browser/facet-compact-0.2.0.entries/area-file.ts
install(compact);

export { H5AreaFile2 };
