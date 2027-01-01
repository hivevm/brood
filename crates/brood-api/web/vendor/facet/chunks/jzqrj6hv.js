import {
  b,
  A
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
  isOutside
} from "./nj3xf3gq.js";

// components/shared/field-element.ts
var INPUT_HINTS = ["spellcheck", "autocapitalize", "autocomplete", "inputmode"];

class TypedFieldElement extends FieldElement {
  static properties = {
    variant: { reflect: true },
    value: {},
    readOnly: { type: Boolean, attribute: "readonly", reflect: true }
  };
  constructor() {
    super();
    this.value = "";
    this.readOnly = false;
  }
  static get observedAttributes() {
    return [...super.observedAttributes, ...INPUT_HINTS];
  }
  attributeChangedCallback(name, old, value) {
    super.attributeChangedCallback(name, old, value);
    if (INPUT_HINTS.includes(name))
      this.requestUpdate();
  }
  hints(a = {}) {
    const own = (name) => this.getAttribute(name);
    return {
      spellcheck: own("spellcheck") ?? (a.spellcheck === undefined ? undefined : String(a.spellcheck)),
      autocapitalize: own("autocapitalize") ?? a.autocapitalize,
      autocomplete: own("autocomplete") ?? a.autocomplete,
      inputmode: own("inputmode") ?? a.inputmode
    };
  }
  react(reaction) {
    this.value = this.behavior.state.value;
    this.requestUpdate();
    this.emit(reaction);
  }
  config() {
    const { value, required, disabled, readOnly } = this;
    return { value, required, disabled, readOnly, customError: this.error };
  }
  push() {
    const config = this.config(), { state } = this.behavior;
    if (Object.keys(config).some((key) => state[key] !== config[key]))
      this.behavior.configure(config);
  }
  willUpdate() {
    this.push();
  }
  formState() {
    this.submit(this.value);
    this.validate(this.disabled || this.readOnly ? "" : this.texts.problem(this.behavior.problem, this.hint), this.input);
  }
  formResetCallback() {
    this.behavior.reset(this.getAttribute("value") ?? "");
  }
  get hint() {
    return "";
  }
  get input() {
    return this.renderRoot.querySelector(".control");
  }
  find(name) {
    return this.renderRoot.querySelector(`[part~="${name}"]`);
  }
  onInput(e) {
    e.stopPropagation();
    this.push();
    this.behavior.input(e.target.value);
  }
  enter() {
    this.behavior.commit();
    this.updateComplete.then(() => this.internals.form?.requestSubmit());
  }
  ariaTargets() {
    return [{ control: this.renderRoot.querySelector(".control"), named: !!this.label }];
  }
  render() {
    const { error, text } = this.behavior.state, a = this.inputAttributes(), h = this.hints(a), buttons = this.buttons(), side = sides(this, buttons.length);
    return b`
      <div part="field" class="${error ? "error" : ""} ${text ? "populated" : ""} ${side.classes} ${this.fieldClasses()}" style=${side.style}>
        ${leading(this, () => this.requestUpdate())}
        ${this.beforeInput()}
        <input part="input" id="input" class="control" .value=${text} ?disabled=${this.disabled} ?readonly=${this.readOnly} ?required=${this.required}
          role=${a.role ?? A} inputmode=${h.inputmode ?? A} autocomplete=${h.autocomplete ?? A}
          spellcheck=${h.spellcheck ?? A} autocapitalize=${h.autocapitalize ?? A}
          placeholder=${a.placeholder || A} maxlength=${a.maxlength ?? A}
          aria-valuenow=${a.valuenow ?? A} aria-valuemin=${a.valuemin ?? A} aria-valuemax=${a.valuemax ?? A}
          aria-valuetext=${a.valuetext || A} aria-invalid=${error ? "true" : "false"} aria-describedby=${a.describedby ?? "support"}
          aria-autocomplete=${a.controls ? "list" : A} aria-controls=${a.controls ?? A}
          aria-expanded=${a.expanded === undefined ? A : String(a.expanded)} aria-activedescendant=${a.activedescendant || A}
          @input=${this.onInput} @change=${this.onChange} @focus=${this.onFocus} @blur=${this.onBlur} @keydown=${this.onKey}>
        ${this.afterInput()}
        ${trailing(buttons, this.tooltip)}
        ${this.labelText()}
      </div>
      ${this.popup()}
      ${this.below()}`;
  }
  inputAttributes() {
    return {};
  }
  fieldClasses() {
    return "";
  }
  beforeInput() {
    return A;
  }
  afterInput() {
    return A;
  }
  buttons() {
    return this.clearable ? [clearButton(this.texts.messages.clear, this.designIcon("clear"), () => this.onClear())] : [];
  }
  get clearable() {
    return !this.required && this.behavior.canClear;
  }
  onClear() {
    this.input.focus();
    this.push();
    this.behavior.clear();
  }
  popup() {
    return A;
  }
  below() {
    return this.support();
  }
  onKey(e) {
    if (e.key === "Enter" && !e.isComposing)
      this.enter();
  }
  onFocus() {}
  onBlur() {
    this.behavior.commit();
  }
  onChange(e) {
    e.stopPropagation();
  }
  labelText() {
    return b`<label part="label" for="input">${this.labelContent}</label>`;
  }
  support(kept = false) {
    return this.supportText(this.behavior.state.error, this.required || kept, this.hint);
  }
}
function holds(host, node) {
  for (let at = node;at; at = at.parentNode ?? at.host ?? null)
    if (at === host)
      return true;
  return false;
}

class PickerFieldElement extends TypedFieldElement {
  modal = false;
  shown = false;
  rendering = false;
  outside = false;
  constructor() {
    super();
    this.addEventListener("focusout", (e) => {
      if (this.rendering || this.shown && this.modal || this.within(e))
        return;
      this.behavior.close();
      this.behavior.commit();
    });
  }
  disconnectedCallback() {
    super.disconnectedCallback();
    this.behavior.close();
  }
  within(e) {
    return holds(this, e.relatedTarget);
  }
  performUpdate() {
    this.rendering = true;
    try {
      super.performUpdate();
    } finally {
      this.rendering = false;
    }
  }
  willUpdate() {
    super.willUpdate();
    const { open } = this.behavior.state;
    if (open !== this.shown)
      this.modal = open && this.blocks();
    this.shown = open;
  }
  updated() {
    super.updated();
    const { open } = this.behavior.state, popup = this.renderRoot.querySelector("#popup");
    if (!this.isConnected)
      return;
    if (popup instanceof HTMLDialogElement && (popup.open || open && this.modal)) {
      if (open && !popup.open)
        popup.showModal();
      else if (!open)
        popup.close();
    } else if (open !== popup.matches(":popover-open")) {
      popup.togglePopover(open);
      if (open)
        this.opened(popup);
    }
  }
  inputAttributes() {
    return { autocomplete: "off", spellcheck: false };
  }
  buttons() {
    if (this.readOnly)
      return super.buttons();
    return [...super.buttons(), b`<button part="button" type="button" aria-label=${this.action} data-tooltip=${this.action} aria-haspopup="dialog" aria-expanded=${this.behavior.state.open}
      aria-controls="popup" ?disabled=${this.disabled} @click=${this.onButton} @keydown=${this.onEscape}>${this.trigger()}</button>`];
  }
  onBlur() {}
  onChange(e) {
    e.stopPropagation();
    this.behavior.commit();
  }
  onKey(e) {
    if (e.isComposing)
      return;
    this.onEscape(e);
    if (e.key === "ArrowDown" && !this.behavior.state.open) {
      e.preventDefault();
      this.behavior.open();
    } else if (e.key === "Enter") {
      this.enter();
    }
  }
  blocks() {
    return false;
  }
  opened(_popup) {}
  dialog(content, labelledBy, label = "") {
    const stop = (e) => e.stopPropagation();
    return b`<dialog part="panel" id="popup" popover="manual" class=${this.modal ? "modal" : ""}
      aria-labelledby=${label ? A : labelledBy} aria-label=${label || A}
      @cancel=${(e) => {
      e.preventDefault();
      this.behavior.close();
    }} @close=${() => {
      if (this.modal)
        this.behavior.close();
    }}
      @input=${stop} @change=${stop} @keydown=${this.onEscape}
      @pointerdown=${(e) => {
      this.outside = this.modal && isOutside(e);
    }}
      @click=${(e) => {
      if (this.outside && isOutside(e))
        this.behavior.close();
    }}>${content}</dialog>`;
  }
  onButton() {
    this.behavior.toggle();
  }
  onEscape(e) {
    if (e.key !== "Escape" || !this.behavior.state.open)
      return;
    e.preventDefault();
    e.stopPropagation();
    const inPicker = !!this.renderRoot.activeElement?.closest("#popup");
    this.behavior.close();
    if (inPicker)
      this.find("button").focus();
  }
}

export { TypedFieldElement, holds, PickerFieldElement };
