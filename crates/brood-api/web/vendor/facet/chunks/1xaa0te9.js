import {
  b,
  A
} from "./qe1tmd43.js";
import {
  TypedFieldElement
} from "./jzqrj6hv.js";
import {
  optionList
} from "./3bmpadjx.js";
import {
  reveal
} from "./9nfy9hs1.js";
import {
  FieldBehavior
} from "./6wtz7tpy.js";
import {
  readOptions,
  observeOptions
} from "./tptd837q.js";
import {
  ListBehavior
} from "./t95grjeq.js";

// components/shared/text.ts
function compile(pattern) {
  try {
    return new RegExp(`^(?:${pattern})$`, "v");
  } catch {
    return null;
  }
}

class TextBehavior extends FieldBehavior {
  constructor(notify) {
    super({ value: "", text: "", locale: "en", required: false, maxLength: 0, disabled: false, touched: false, customError: "", error: null }, notify);
  }
  configure(patch) {
    super.configure(patch);
  }
  input(value) {
    if (this.locked)
      return;
    this.update({ value, text: value });
    this.notify("input");
  }
  reset(value = "") {
    super.reset(value);
  }
  get counter() {
    const { value, maxLength } = this.state;
    return maxLength > 0 ? `${value.length}/${maxLength}` : "";
  }
  check(value) {
    const { required, maxLength } = this.state;
    if (required && !value.trim())
      return { code: "required" };
    if (maxLength > 0 && value.length > maxLength)
      return { code: "tooLong", max: maxLength };
    if (value && this.state.pattern && compile(this.state.pattern)?.test(value) === false)
      return { code: "pattern" };
    return null;
  }
  parse(text) {
    return text;
  }
  format(value) {
    return value;
  }
  normalize(value) {
    return value;
  }
}

// components/shared/completions.ts
var same = (a, b) => a.length === b.length && a.every((o, i) => o.value === b[i].value && o.label === b[i].label && o.group === b[i].group && o.disabled === b[i].disabled);

class CompletionsBehavior extends ListBehavior {
  notify;
  state = { options: [], open: false, active: -1, disabled: false, focused: false, dismissed: true };
  constructor(notify = () => {}) {
    super();
    this.notify = notify;
  }
  update(patch) {
    Object.assign(this.state, patch);
    this.notify();
  }
  configure(patch) {
    const changed = !!patch.options && !same(patch.options, this.state.options);
    Object.assign(this.state, patch);
    this.sync(changed);
  }
  focus(focused) {
    Object.assign(this.state, { focused, dismissed: true });
    this.sync(false);
  }
  dismiss() {
    this.state.dismissed = true;
    this.sync(false);
  }
  typed() {
    this.state.dismissed = false;
    this.sync(false);
  }
  take(index = this.state.active) {
    const option = this.state.options[index];
    return this.state.open && option && !option.disabled ? option.value : null;
  }
  sync(changed) {
    const s = this.state, open = s.focused && !s.disabled && !s.dismissed && this.enabled.length > 0;
    const active = !open ? -1 : changed || !s.open || !this.enabled.includes(s.active) ? this.start : s.active;
    if (open !== s.open || active !== s.active)
      this.update({ open, active });
    else if (changed)
      this.notify();
  }
}

// components/shared/text-element.ts
class TextElement extends TypedFieldElement {
  static properties = {
    maxLength: { type: Number, attribute: "maxlength" },
    suggestion: { hasChanged: () => true },
    completions: { type: Boolean, reflect: true }
  };
  completer = new CompletionsBehavior(() => this.requestUpdate());
  dropped = false;
  observer;
  constructor() {
    super();
    this.maxLength = 0;
    this.suggestion = "";
    this.completions = false;
  }
  config() {
    return { ...super.config(), maxLength: this.maxLength };
  }
  connectedCallback() {
    super.connectedCallback();
    this.observer = observeOptions(this, () => this.readCompletions());
    this.readCompletions();
  }
  disconnectedCallback() {
    super.disconnectedCallback();
    this.observer?.disconnect();
    this.completer.focus(false);
  }
  readCompletions() {
    this.completer.configure({ options: this.completions ? readOptions(this) : [] });
  }
  willUpdate(changed) {
    super.willUpdate();
    if (changed?.has("value") && this.value)
      this.dropped = true;
    if (changed?.has("suggestion"))
      this.dropped = false;
    if (changed?.has("completions"))
      this.readCompletions();
    this.completer.configure({ disabled: this.disabled || this.readOnly });
  }
  updated(changed) {
    super.updated(changed);
    const menu = this.renderRoot.querySelector("#menu");
    if (!menu || !this.isConnected)
      return;
    const { open, active } = this.completer.state;
    if (open !== menu.matches(":popover-open"))
      menu.togglePopover(open);
    if (open)
      reveal(menu, this.renderRoot.querySelector(`#option-${active}`));
  }
  fieldClasses() {
    return this.offered ? "populated" : "";
  }
  get offered() {
    return !!this.suggestion && !this.dropped && !this.behavior.state.text && !this.disabled && !this.readOnly;
  }
  offers() {
    const { open, active } = this.completer.state;
    return {
      placeholder: this.offered ? this.suggestion : "",
      describedby: this.offered ? " suggestion" : "",
      controls: this.completions ? "menu" : undefined,
      expanded: this.completions ? open : undefined,
      activedescendant: open && active >= 0 ? `option-${active}` : ""
    };
  }
  onInput(e) {
    this.dropped = true;
    this.completer.typed();
    super.onInput(e);
  }
  onFocus() {
    this.completer.focus(true);
  }
  onBlur() {
    this.completer.focus(false);
    super.onBlur();
  }
  onKey(e) {
    if (!this.offer(e))
      super.onKey(e);
  }
  offer(e) {
    if (e.isComposing || e.keyCode === 229 || e.altKey || e.ctrlKey || e.metaKey)
      return false;
    const c = this.completer, steps = { ArrowDown: 1, ArrowUp: -1, PageDown: 10, PageUp: -10 };
    let used = false;
    if (c.state.open && !e.shiftKey && Object.hasOwn(steps, e.key)) {
      c.move(steps[e.key]);
      used = true;
    } else if (c.state.open && e.key === "Escape") {
      c.dismiss();
      e.stopPropagation();
      used = true;
    } else if (c.state.open && !e.shiftKey && (e.key === "Enter" || e.key === "Tab")) {
      used = this.complete();
    } else if (this.offered && !e.shiftKey && (e.key === "Tab" || e.key === "ArrowRight")) {
      this.take(this.suggestion);
      used = true;
    }
    if (used)
      e.preventDefault();
    return used;
  }
  complete(index) {
    const value = this.completer.take(index);
    if (value === null)
      return false;
    this.completer.dismiss();
    const detail = { value };
    if (this.dispatchEvent(new CustomEvent("completion", { detail, bubbles: true, composed: true, cancelable: true })))
      this.take(value);
    return true;
  }
  take(text) {
    this.dropped = true;
    this.push();
    this.behavior.input(text);
    this.updateComplete.then(() => this.input.setSelectionRange(text.length, text.length));
  }
  below() {
    const { error } = this.behavior.state, { counter } = this.behavior;
    return b`<div class="below">
        ${this.support(!!counter)}
        ${counter ? b`<div part="counter" id="counter" class=${error ? "error" : ""}>${counter}</div>` : A}
      </div>
      ${this.offered ? b`<span id="suggestion" hidden>${this.texts.messages.suggestion(this.suggestion)}</span>` : A}
      ${this.completions ? this.menu() : A}`;
  }
  menu() {
    const { options, active, open } = this.completer.state;
    return b`<div part="menu" id="menu" class="completions" role="listbox" aria-label=${this.label || A} popover="manual"
      @mousedown=${(e) => e.preventDefault()}>
      ${optionList({ options, visible: open ? options.map((_, i) => i) : [], active, isSelected: (i) => i === active, select: (i) => this.complete(i) })}
    </div>`;
  }
}

export { TextBehavior, TextElement };
