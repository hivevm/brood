import {
  b,
  A,
  buttonHeadless
} from "./qe1tmd43.js";
import {
  ControlElement
} from "./p6233tyh.js";
import {
  ButtonBehavior
} from "./j8xmbtx5.js";

// components/actions/button/element.ts
class ButtonElement extends ControlElement {
  static component = "button";
  static defaults = { variant: "filled" };
  static styles = buttonHeadless;
  static properties = {
    variant: { reflect: true },
    size: { reflect: true },
    type: {},
    tone: { reflect: true },
    toggle: { type: Boolean, reflect: true },
    pressed: { type: Boolean, reflect: true },
    hasIcon: { state: true },
    accessibleLabel: { attribute: "aria-label" },
    popup: { attribute: "aria-haspopup" },
    expanded: { attribute: "aria-expanded" },
    description: { attribute: "aria-description" }
  };
  behavior = new ButtonBehavior((reaction) => {
    if (reaction === "change")
      this.changed();
    else if (reaction === "submit")
      this.internals.form?.requestSubmit();
    else if (reaction === "reset")
      this.internals.form?.reset();
  });
  constructor() {
    super();
    this.size = "s";
    this.type = "button";
    this.tone = null;
    this.toggle = false;
    this.pressed = false;
    this.hasIcon = false;
    this.addEventListener("click", (e) => {
      this.behavior.configure({ disabled: this.disabled, type: this.type, toggle: this.toggle, pressed: this.pressed });
      if (!this.behavior.activate()) {
        e.preventDefault();
        e.stopImmediatePropagation();
      }
    }, true);
  }
  changed() {
    this.pressed = this.behavior.state.pressed;
    const change = new Event("change", { bubbles: true, composed: true, cancelable: true });
    if (!this.dispatchEvent(change)) {
      this.behavior.revert();
      this.pressed = this.behavior.state.pressed;
    }
  }
  ariaTargets() {
    return [{ control: this.renderRoot.querySelector("button"), named: false }];
  }
  render() {
    return b`
      <button part="button" type="button" ?disabled=${this.disabled} aria-label=${this.accessibleLabel ?? A}
        aria-haspopup=${this.popup ?? A} aria-expanded=${this.expanded ?? A} aria-pressed=${this.toggle ? String(this.pressed) : A}
        aria-description=${this.description ?? A}>
        <span part="icon" ?hidden=${!this.hasIcon}><slot name="icon" @slotchange=${this.onIcon}></slot></span>
        <span part="label"><slot></slot></span>
      </button>`;
  }
  onIcon(e) {
    this.hasIcon = e.target.assignedElements().length > 0;
  }
}

// components/actions/button/tag.ts
class H5Button2 extends ButtonElement {
}
customElements.define("h5-button", H5Button2);

export { H5Button2 };
