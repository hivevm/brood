import {
  b,
  A,
  chipHeadless
} from "./qe1tmd43.js";
import {
  Texts
} from "./rcq8bmpf.js";
import {
  ControlElement
} from "./p6233tyh.js";
import {
  ToggleBehavior
} from "./ytv8s83n.js";
import {
  TooltipView
} from "./jk122m79.js";

// components/others/chip/behavior.ts
class ChipBehavior extends ToggleBehavior {
  notify;
  constructor(notify = () => {}) {
    super({ checked: false, disabled: false, selectable: false, removable: false }, notify);
    this.notify = notify;
  }
  get pressable() {
    return this.state.selectable || !this.state.removable;
  }
  press() {
    return this.state.selectable ? this.toggle() : !this.state.disabled;
  }
  remove() {
    if (this.state.removable && !this.state.disabled)
      this.notify("remove");
  }
}

// components/others/chip/element.ts
class ChipElement extends ControlElement {
  static component = "chip";
  static styles = chipHeadless;
  static defaults = { variant: "outlined" };
  static properties = {
    variant: { reflect: true },
    selectable: { type: Boolean },
    selected: { type: Boolean, reflect: true },
    removable: { type: Boolean },
    value: {},
    hasIcon: { state: true }
  };
  heir;
  texts = new Texts(this);
  tooltip = new TooltipView(this);
  behavior = new ChipBehavior((reaction) => {
    this.selected = this.behavior.state.checked;
    this.emit(reaction);
  });
  constructor() {
    super();
    this.selectable = false;
    this.selected = false;
    this.removable = false;
    this.value = "on";
    this.hasIcon = false;
    this.addEventListener("keydown", (e) => {
      if (e.key !== "Delete" && e.key !== "Backspace")
        return;
      this.push();
      this.onRemove(e);
    });
  }
  push() {
    const { selected: checked, disabled, selectable, removable } = this;
    this.behavior.configure({ checked, disabled, selectable, removable });
  }
  willUpdate() {
    this.push();
  }
  formState() {
    this.submit(this.selectable && this.selected ? this.value : null);
  }
  formResetCallback() {
    this.selected = this.initial;
  }
  initial = false;
  firstUpdated() {
    this.initial = this.selected;
  }
  disconnectedCallback() {
    super.disconnectedCallback();
    if (this.heir?.isConnected && document.activeElement === document.body)
      this.heir.focus();
    this.heir = undefined;
  }
  render() {
    const { pressable } = this.behavior, selected = this.selectable && this.selected, remove = this.texts.messages.remove(this.textContent.trim());
    const content = b`
      ${selected ? b`<svg part="icon" viewBox="0 0 24 24" aria-hidden="true">${this.designIcon("selected")}</svg>` : A}
      <span part="icon" ?hidden=${selected || !this.hasIcon}><slot name="icon" @slotchange=${this.onIcon}></slot></span>
      <span part="label"><slot @slotchange=${() => this.requestUpdate()}></slot></span>`;
    return b`<div part="container" class="${selected ? "selected" : ""} ${selected || this.hasIcon ? "with-icon" : ""} ${this.removable ? "removable" : ""}">
      ${pressable ? b`<button part="action" type="button" ?disabled=${this.disabled} aria-pressed=${this.selectable ? String(selected) : A}
        @click=${this.onPress}>${content}</button>` : b`<span part="action">${content}</span>`}
      ${this.removable ? b`<button part="remove" type="button" ?disabled=${this.disabled} aria-label=${remove} data-tooltip=${remove} @click=${this.onRemove}>
        <svg viewBox="0 0 24 24" aria-hidden="true">${this.designIcon("remove")}</svg></button>` : A}
    </div>${this.removable ? this.tooltip.render() : A}`;
  }
  onPress(e) {
    this.push();
    if (!this.behavior.press())
      e.stopPropagation();
  }
  onRemove(e) {
    e.stopPropagation();
    if (this.matches(":focus-within")) {
      const near = [this.nextElementSibling, this.previousElementSibling].find((el) => el?.localName === this.localName);
      this.heir = near;
    }
    this.behavior.remove();
  }
  onIcon(e) {
    this.hasIcon = e.target.assignedElements().length > 0;
  }
}

// components/others/chip/tag.ts
class H5Chip2 extends ChipElement {
}
customElements.define("h5-chip", H5Chip2);

export { H5Chip2 };
