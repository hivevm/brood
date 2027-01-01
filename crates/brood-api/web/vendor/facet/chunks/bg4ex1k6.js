import {
  b,
  i3,
  iconButtonHeadless
} from "./qe1tmd43.js";
import {
  ControlElement
} from "./p6233tyh.js";
import {
  ButtonBehavior
} from "./j8xmbtx5.js";
// components/actions/icon-button/element.ts
class IconButtonElement extends ControlElement {
  static shadowRootOptions = i3.shadowRootOptions;
  static component = "icon-button";
  static defaults = { variant: "standard" };
  static styles = iconButtonHeadless;
  static properties = {
    variant: { reflect: true },
    size: { reflect: true },
    type: {},
    tone: { reflect: true },
    toggle: { type: Boolean, reflect: true },
    pressed: { type: Boolean, reflect: true },
    hasPressedIcon: { state: true }
  };
  behavior = new ButtonBehavior((reaction) => {
    if (reaction === "change")
      this.changed();
    else if (reaction === "submit")
      this.internals.form?.requestSubmit();
    else
      this.internals.form?.reset();
  });
  constructor() {
    super();
    this.size = "s";
    this.type = "button";
    this.tone = null;
    this.toggle = false;
    this.pressed = false;
    this.hasPressedIcon = false;
    this.internals.role = "button";
    this.addEventListener("click", (e) => {
      this.behavior.configure({ disabled: this.disabled, type: this.type, toggle: this.toggle, pressed: this.pressed });
      if (!this.behavior.activate()) {
        e.preventDefault();
        e.stopImmediatePropagation();
      }
    }, true);
    this.addEventListener("keydown", (e) => {
      if (e.key !== "Enter" && e.key !== " ")
        return;
      e.preventDefault();
      if (!e.repeat)
        this.click();
    });
  }
  changed() {
    this.pressed = this.behavior.state.pressed;
    const change = new Event("change", { bubbles: true, composed: true, cancelable: true });
    if (!this.dispatchEvent(change)) {
      this.behavior.revert();
      this.pressed = this.behavior.state.pressed;
    }
  }
  render() {
    const swap = this.toggle && this.pressed && this.hasPressedIcon;
    return b`<span part="target"></span><span part="container"><span part="icon"><slot ?hidden=${swap}></slot><slot name="pressed" ?hidden=${!swap} @slotchange=${this.onPressedIcon}></slot></span></span>`;
  }
  onPressedIcon(e) {
    this.hasPressedIcon = e.target.assignedElements().length > 0;
  }
  updated() {
    super.updated();
    this.tabIndex = this.disabled ? -1 : 0;
    this.internals.ariaDisabled = String(this.disabled);
    this.internals.ariaPressed = this.toggle ? String(this.pressed) : null;
  }
}

// components/actions/icon-button/tag.ts
class H5IconButton2 extends IconButtonElement {
}
customElements.define("h5-icon-button", H5IconButton2);

export { H5IconButton2 };
