import {
  i3
} from "./qe1tmd43.js";
import {
  ControlElement
} from "./p6233tyh.js";

// components/shared/toggle-element.ts
class ToggleElement extends ControlElement {
  static shadowRootOptions = i3.shadowRootOptions;
  static properties = {
    checked: { type: Boolean },
    value: {}
  };
  constructor(role) {
    super();
    this.checked = false;
    this.value = "on";
    this.internals.role = role;
    this.addEventListener("click", (e) => {
      this.push();
      if (!this.behavior.toggle()) {
        e.preventDefault();
        e.stopImmediatePropagation();
      }
    }, true);
    this.addEventListener("keydown", (e) => {
      if (e.key === " ") {
        e.preventDefault();
        if (!e.repeat)
          this.click();
      } else if (e.key === "Enter")
        this.internals.form?.requestSubmit();
    });
  }
  push() {
    this.behavior.configure({ checked: this.checked, disabled: this.disabled });
  }
  pull() {
    this.checked = this.behavior.state.checked;
  }
  react(reaction) {
    this.pull();
    this.emit(reaction);
  }
  willUpdate() {
    this.push();
  }
  updated() {
    this.tabIndex = this.disabled ? -1 : 0;
    this.internals.ariaChecked = String(this.checked);
    this.internals.ariaDisabled = String(this.disabled);
    super.updated();
  }
  formState() {
    this.submit(this.checked ? this.value : null);
  }
  formResetCallback() {
    this.behavior.reset(this.hasAttribute("checked"));
    this.pull();
    this.requestUpdate();
  }
}

export { ToggleElement };
