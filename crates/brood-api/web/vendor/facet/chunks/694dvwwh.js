import {
  i3
} from "./qe1tmd43.js";
import {
  ChoiceElement
} from "./2az4ps1t.js";

// components/shared/choice-field.ts
class ChoiceFieldElement extends ChoiceElement {
  static formAssociated = true;
  static shadowRootOptions = { ...i3.shadowRootOptions, delegatesFocus: true };
  formState() {
    this.submit(this.value);
  }
  formResetCallback() {
    this.behavior.reset(this.getAttribute("value") ?? "");
  }
}

export { ChoiceFieldElement };
