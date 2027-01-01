import {
  b,
  A,
  fieldOptionHeadless
} from "./qe1tmd43.js";
import {
  OptionsFieldElement
} from "./0yvrawrr.js";
import {
  leading,
  clearButton,
  trailing,
  sides
} from "./2gkxw3wf.js";
import {
  inOrder,
  toggled,
  fold,
  matching
} from "./x3xp0sh1.js";
import {
  custom
} from "./vf8y3zjp.js";
import {
  ListBehavior
} from "./t95grjeq.js";

// components/values/field-option/behavior.ts
var same = (a, b) => a.length === b.length && a.every((v, i) => v === b[i]);

class FieldOptionBehavior extends ListBehavior {
  notify;
  state = {
    options: [],
    value: "",
    values: [],
    multiple: false,
    text: "",
    query: "",
    free: false,
    open: false,
    active: -1,
    required: false,
    disabled: false,
    touched: false,
    customError: "",
    error: null
  };
  committed = [];
  typing = false;
  constructor(notify = () => {}) {
    super();
    this.notify = notify;
  }
  configure({ value, values, ...patch }) {
    const switched = patch.multiple !== undefined && patch.multiple !== this.state.multiple;
    Object.assign(this.state, patch);
    const next = values ?? (value === undefined ? undefined : value ? [value] : []);
    if (next !== undefined && !same(next, this.state.values)) {
      this.set(next);
      this.committed = this.state.values;
      this.typing = false;
      this.show(false);
    } else {
      this.set(this.state.values);
      this.committed = this.state.values;
      if (switched)
        this.typing = false;
      if (!this.typing)
        this.show(!switched);
    }
    this.update({});
    this.settle();
  }
  get selected() {
    return this.state.options.findIndex((o) => this.state.values.includes(o.value));
  }
  isSelected(index) {
    const option = this.state.options[index];
    return !!option && this.state.values.includes(option.value);
  }
  get labels() {
    return this.state.values.map((v) => this.state.options.find((o) => o.value === v)?.label ?? v);
  }
  get visible() {
    return matching(this.state.options, this.state.query);
  }
  input(text) {
    if (this.state.disabled)
      return;
    this.typing = true;
    this.state.query = text;
    this.update({ text });
    if (!this.state.open)
      this.open();
    else if (this.enabled.length)
      this.update({ active: this.start });
    this.settle();
  }
  open() {
    if (!this.state.open)
      this.state.query = this.typing ? this.state.text : "";
    super.open();
  }
  select(index = this.state.active) {
    const option = this.state.options[index];
    if (this.state.disabled || !option || option.disabled)
      return;
    this.typing = false;
    if (this.state.multiple) {
      this.state.query = "";
      this.change(toggled(this.state.options, this.state.values, option.value), "");
      this.update({ active: index });
      this.settle();
      return;
    }
    this.close();
    this.change([option.value], option.label);
  }
  take() {
    if (this.state.disabled || !this.typing)
      return false;
    const text = this.state.text.trim();
    const option = this.state.options.find((o) => !o.disabled && fold(o.label) === fold(text));
    const value = option?.value ?? (this.state.free ? text : undefined);
    if (!this.state.multiple) {
      this.typing = false;
      if (option)
        this.change([option.value], option.label);
      else
        this.change(this.state.free && text ? [text] : [], text);
      return value !== undefined;
    }
    if (!text) {
      this.typing = false;
      this.update({ text: "" });
      return false;
    }
    if (value === undefined)
      return false;
    this.typing = false;
    this.state.query = "";
    this.change(inOrder(this.state.options, [...this.state.values, value]), "");
    return true;
  }
  commit() {
    if (this.state.disabled)
      return;
    this.close();
    this.take();
    this.typing = false;
    this.update({ touched: true });
  }
  remove(value) {
    if (this.state.disabled || !this.state.values.includes(value))
      return;
    this.change(this.state.values.filter((v) => v !== value), this.state.multiple ? this.state.text : "");
    this.settle();
  }
  get canClear() {
    return !this.state.disabled && (this.state.text !== "" || this.state.values.length > 0);
  }
  empty() {
    if (!this.canClear)
      return;
    this.typing = false;
    this.state.query = "";
    this.close();
    this.change([], "");
  }
  clear() {
    if (this.state.disabled || !this.state.text)
      return;
    this.typing = true;
    this.state.query = "";
    this.close();
    this.update({ text: "" });
  }
  reset(values) {
    this.close();
    this.typing = false;
    this.set(typeof values === "string" ? values ? [values] : [] : values);
    this.committed = this.state.values;
    this.show(false);
    this.update({ touched: false });
  }
  get problem() {
    const { customError, required, values, text, free, multiple } = this.state;
    if (customError)
      return custom(customError);
    if (!free && text.trim() && (multiple ? !this.typing : !values.length))
      return { code: "notInList" };
    return required && !values.length ? { code: "required" } : null;
  }
  get start() {
    const { enabled } = this;
    if (!(this.state.multiple && this.typing) && enabled.includes(this.selected))
      return this.selected;
    return this.typing && this.state.free ? -1 : enabled[0] ?? -1;
  }
  get enabled() {
    return this.visible.filter((i) => !this.state.options[i].disabled);
  }
  set(values) {
    const all = inOrder(this.state.options, values);
    this.state.values = this.state.multiple ? all : all.slice(0, 1);
    this.state.value = this.state.values[0] ?? "";
  }
  show(keep) {
    const { options, value, free, text, multiple } = this.state;
    if (multiple) {
      this.state.text = keep ? text : "";
      return;
    }
    const option = options[this.selected];
    this.state.text = option ? option.label : free ? value : keep && !value ? text : "";
  }
  change(values, text) {
    this.set(values);
    this.update({ text });
    if (same(this.state.values, this.committed))
      return;
    this.committed = this.state.values;
    this.notify("input");
    this.notify("change");
  }
  update(patch) {
    Object.assign(this.state, patch);
    const { touched, customError, disabled } = this.state;
    this.state.error = !disabled && (touched || customError) ? this.problem : null;
    this.notify();
  }
}

// components/values/field-option/element.ts
class FieldOptionElement extends OptionsFieldElement {
  static component = "field-option";
  static styles = fieldOptionHeadless;
  static properties = {
    free: { type: Boolean }
  };
  behavior = new FieldOptionBehavior((reaction) => this.react(reaction));
  constructor() {
    super();
    this.free = false;
  }
  config() {
    return { ...super.config(), free: this.free };
  }
  get control() {
    return this.find("input");
  }
  get clearable() {
    return !this.required && this.behavior.canClear;
  }
  ariaTargets() {
    return [{ control: this.renderRoot.querySelector(".control"), named: !!this.label }, { control: this.renderRoot.querySelector("#menu"), named: !!this.label }];
  }
  render() {
    const { error, open, active, text, values } = this.behavior.state;
    const chosen = this.multiple && values.length > 0;
    const clear = this.clearable ? [clearButton(this.texts.messages.clear, this.designIcon("clear"), () => {
      this.find("input").focus();
      this.act(() => this.behavior.empty());
    })] : [];
    const buttons = [...clear, b`<span part="button" aria-hidden="true" @mousedown=${(e) => e.preventDefault()} @click=${this.onButton}>
          <svg part="icon" viewBox="0 0 24 24">${this.designIcon(open ? "collapse" : "expand")}</svg></span>`];
    const side = sides(this, buttons.length);
    return b`
      <div part="field" class="${error ? "error" : ""} ${text || chosen ? "populated" : ""} ${side.classes}" style=${side.style}>
        ${leading(this, () => this.requestUpdate())}
        ${this.multiple ? this.chips() : A}
        <input part="input" id="input" class="control" .value=${text} ?disabled=${this.disabled} autocomplete="off" spellcheck="false"
          role="combobox" aria-autocomplete="list" aria-expanded=${open} aria-controls="menu"
          aria-activedescendant=${open && active >= 0 ? `option-${active}` : A}
          aria-describedby=${chosen ? "chosen support" : "support"} aria-required=${this.required} aria-invalid=${!!error}
          @input=${this.onInput} @change=${(e) => e.stopPropagation()} @click=${() => this.act(() => this.behavior.open())}
          @keydown=${this.onKey} @blur=${() => this.behavior.commit()}>
        ${trailing(buttons, this.tooltip)}
        <label part="label" id="label" for="input">${this.labelContent}</label>
      </div>
      ${this.menu(this.behavior.visible)}
      ${this.supportText(error, this.required)}`;
  }
  chips() {
    const { values } = this.behavior.state, { labels } = this.behavior, m = this.texts.messages;
    return b`<span part="chips" aria-hidden="true" @mousedown=${(e) => e.preventDefault()}>${values.map((value, i) => b`
      <span part="chip" title=${m.remove(labels[i])} @click=${(e) => {
      e.stopPropagation();
      this.act(() => this.behavior.remove(value));
    }}>
        <span part="chip-label">${labels[i]}</span><svg part="remove" viewBox="0 0 24 24">${this.designIcon("remove")}</svg></span>`)}</span>
      <span id="chosen" hidden>${labels.length ? m.chosen(labels.join(", ")) : ""}</span>`;
  }
  onInput(e) {
    e.stopPropagation();
    this.act(() => this.behavior.input(e.target.value));
  }
  onButton() {
    if (this.disabled)
      return;
    this.find("input").focus();
    this.act(() => this.behavior.toggle());
  }
  onKey(e) {
    if (e.isComposing)
      return;
    this.push();
    const b = this.behavior;
    const { open, active, text, multiple, values } = b.state;
    const chosen = open && active >= 0;
    const keys = open ? {
      ArrowDown: () => e.altKey ? undefined : b.move(1),
      ArrowUp: () => e.altKey ? b.close() : b.move(-1),
      PageDown: () => b.move(10),
      PageUp: () => b.move(-10),
      Escape: () => b.close()
    } : {
      ArrowDown: () => b.open(),
      ArrowUp: () => b.open(),
      ...text ? { Escape: () => b.clear() } : {}
    };
    if (e.key === "Tab") {
      if (chosen && !multiple)
        b.select();
      return;
    }
    if (e.key === "Enter") {
      if (chosen)
        b.select();
      else if (!(multiple && text.trim() && b.take())) {
        b.commit();
        this.updateComplete.then(() => this.internals.form?.requestSubmit());
      }
      e.preventDefault();
      return;
    }
    if (e.key === "Backspace" && multiple && !text && values.length && !e.target.selectionEnd) {
      b.remove(values[values.length - 1]);
      e.preventDefault();
      return;
    }
    if (!Object.hasOwn(keys, e.key))
      return;
    keys[e.key]();
    e.preventDefault();
    e.stopPropagation();
  }
}

export { FieldOptionBehavior, FieldOptionElement };
