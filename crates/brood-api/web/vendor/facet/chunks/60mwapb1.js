import {
  install,
  b,
  areaChipHeadless,
  compact
} from "./qe1tmd43.js";
import {
  c
} from "./he6ez6c7.js";
import {
  FieldOptionBehavior,
  FieldOptionElement
} from "./tm4qbyak.js";

// components/values/area-chip/behavior.ts
class AreaChipBehavior extends FieldOptionBehavior {
  configure(patch) {
    super.configure({ ...patch, multiple: true });
  }
}

// components/values/area-chip/element.ts
class AreaChipElement extends FieldOptionElement {
  static component = "area-chip";
  static styles = areaChipHeadless;
  behavior = new AreaChipBehavior((reaction) => this.react(reaction));
  follow = -1;
  constructor() {
    super();
    this.multiple = true;
  }
  willUpdate() {
    this.multiple = true;
    super.willUpdate();
  }
  updated() {
    super.updated();
    if (this.follow < 0)
      return;
    const chips = this.renderRoot.querySelectorAll('[part="chip"]');
    (chips[Math.min(this.follow, chips.length - 1)] ?? this.control).focus();
    this.follow = -1;
  }
  get clearable() {
    return false;
  }
  chips() {
    const { values } = this.behavior.state, { labels } = this.behavior, m = this.texts.messages;
    return b`<span part="chips" role="group" aria-label=${m.chosenValues} ?hidden=${!values.length}>${c(values, (value) => value, (value, i) => b`<h5-chip part="chip" removable ?disabled=${this.disabled} @remove=${(e) => this.onRemove(e, value)}>${labels[i]}</h5-chip>`)}</span>
      <span id="chosen" hidden>${labels.length ? m.chosen(labels.join(", ")) : ""}</span>`;
  }
  onRemove(e, value) {
    e.stopPropagation();
    this.follow = this.behavior.state.values.indexOf(value);
    this.act(() => this.behavior.remove(value));
  }
}

// components/values/area-chip/tag.ts
class H5AreaChip2 extends AreaChipElement {
}
customElements.define("h5-area-chip", H5AreaChip2);

// dist/browser/facet-compact-0.2.0.entries/area-chip.ts
install(compact);

export { H5AreaChip2 };
