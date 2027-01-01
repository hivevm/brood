import {
  install,
  b,
  A,
  areaTextHeadless,
  compact
} from "./qe1tmd43.js";
import {
  TextBehavior,
  TextElement
} from "./1xaa0te9.js";
import {
  trailing
} from "./2gkxw3wf.js";

// components/values/area-text/behavior.ts
class AreaTextBehavior extends TextBehavior {
}

// components/values/area-text/element.ts
class AreaTextElement extends TextElement {
  static component = "area-text";
  static styles = areaTextHeadless;
  static defaults = { variant: "outlined" };
  static properties = {
    rows: { type: Number },
    maxRows: { type: Number, attribute: "max-rows" }
  };
  behavior = new AreaTextBehavior((reaction) => this.react(reaction));
  constructor() {
    super();
    this.rows = 3;
    this.maxRows = 10;
  }
  ariaTargets() {
    return [{ control: this.renderRoot.querySelector(".control"), named: !!this.label }];
  }
  onKey(e) {
    this.offer(e);
  }
  render() {
    const { error } = this.behavior.state, buttons = this.buttons(), h = this.hints(), o = this.offers();
    return b`
      <div part="field" class="${error ? "error" : ""} ${this.value || this.offered ? "populated" : ""} ${buttons.length ? "with-trailing" : ""}"
        style="--rows: ${this.rows}; --max-rows: ${this.maxRows}; --buttons: ${buttons.length}">
        <textarea part="input" id="input" class="control" rows=${this.rows} .value=${this.value} ?disabled=${this.disabled} ?readonly=${this.readOnly}
          spellcheck=${h.spellcheck ?? A} autocapitalize=${h.autocapitalize ?? A} autocomplete=${h.autocomplete ?? A} inputmode=${h.inputmode ?? A}
          ?required=${this.required} aria-invalid=${error ? "true" : "false"} aria-describedby="support counter${o.describedby}"
          placeholder=${o.placeholder || A} aria-autocomplete=${o.controls ? "list" : A} aria-controls=${o.controls ?? A}
          aria-activedescendant=${o.activedescendant || A}
          @input=${this.onInput} @change=${(e) => e.stopPropagation()} @focus=${this.onFocus} @blur=${this.onBlur} @keydown=${this.onKey}></textarea>
        ${trailing(buttons, this.tooltip)}
        ${this.labelText()}
      </div>
      ${this.below()}`;
  }
}

// components/values/area-text/tag.ts
class H5AreaText2 extends AreaTextElement {
}
customElements.define("h5-area-text", H5AreaText2);

// dist/browser/facet-compact-0.2.0.entries/area-text.ts
install(compact);

export { H5AreaText2 };
