import {
  i4
} from "./jpbq8dsq.js";
import {
  ChoiceElement
} from "./7cgx8k3d.js";

// components/shared/choice-field.ts
class ChoiceFieldElement extends ChoiceElement {
  static formAssociated = true;
  static shadowRootOptions = { ...i4.shadowRootOptions, delegatesFocus: true };
  formState() {
    this.submit(this.value);
  }
  formResetCallback() {
    this.behavior.reset(this.getAttribute("value") ?? "");
  }
}

export { ChoiceFieldElement };
