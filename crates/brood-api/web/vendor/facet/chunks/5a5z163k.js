import {
  install,
  b,
  switchHeadless,
  compact
} from "./qe1tmd43.js";
import {
  ToggleElement
} from "./memnv8q3.js";
import {
  ToggleBehavior
} from "./ytv8s83n.js";

// components/values/switch/behavior.ts
class SwitchBehavior extends ToggleBehavior {
  constructor(react) {
    super({ checked: false, disabled: false }, react);
  }
}

// components/values/switch/element.ts
class SwitchElement extends ToggleElement {
  static component = "switch";
  static styles = switchHeadless;
  behavior = new SwitchBehavior((reaction) => this.react(reaction));
  constructor() {
    super("switch");
  }
  render() {
    return b`<div part="track" class=${this.checked ? "on" : ""}><span part="target"></span><span part="position"><span part="state"></span><span part="handle"></span></span></div>`;
  }
}

// components/values/switch/tag.ts
class H5Switch2 extends SwitchElement {
}
customElements.define("h5-switch", H5Switch2);

// dist/browser/facet-compact-0.2.0.entries/switch.ts
install(compact);

export { H5Switch2 };
