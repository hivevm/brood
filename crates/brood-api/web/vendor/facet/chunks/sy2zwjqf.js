import {
  install,
  b,
  A,
  tabsHeadless,
  compact
} from "./qe1tmd43.js";
import {
  ChoiceBehavior,
  ChoiceElement
} from "./2az4ps1t.js";

// components/containers/tabs/behavior.ts
class TabsBehavior extends ChoiceBehavior {
  constructor(notify) {
    super({ options: [], value: "", disabled: false }, notify);
  }
  changed() {
    const { state } = this;
    if (state.options.length && this.selected < 0)
      state.value = (state.options.find((o) => !o.disabled) ?? state.options[0]).value;
  }
}

// components/containers/tabs/element.ts
class TabsElement extends ChoiceElement {
  static component = "tabs";
  static styles = tabsHeadless;
  static properties = { variant: { reflect: true } };
  behavior = new TabsBehavior((reaction) => this.react(reaction));
  source = ":scope > option";
  steps = { ArrowRight: 1, ArrowLeft: -1, Home: -Infinity, End: Infinity };
  shown = "";
  constructor() {
    super();
    this.variant = "primary";
  }
  hasPanel(value) {
    return [...this.children].some((el) => el.slot === value);
  }
  ariaTargets() {
    return [{ control: this.renderRoot.querySelector('[part="list"]'), named: !!this.label }];
  }
  render() {
    const { selected, entry, state } = this.behavior;
    return b`
      <div part="list" role="tablist" aria-label=${this.label || A}>
        ${state.options.map((option, i) => b`
          <button part=${i === selected ? "tab selected" : "tab"} id="tab-${i}" type="button" role="tab" aria-selected=${i === selected}
            aria-controls=${i === selected && this.hasPanel(option.value) ? `panel-${i}` : A}
            tabindex=${i === entry ? 0 : -1} ?disabled=${this.disabled || option.disabled}
            @click=${() => this.choose(i)} @keydown=${(e) => this.onKey(e, i)}>
            <span part="label">${option.label}</span>${i === selected ? b`<span part="indicator"></span>` : A}
          </button>`)}
      </div>
      ${state.options.map((option, i) => this.hasPanel(option.value) ? b`
        <div part="panel" id="panel-${i}" role="tabpanel" aria-labelledby="tab-${i}" tabindex="0" ?hidden=${i !== selected}>
          <slot name=${option.value}></slot></div>` : A)}`;
  }
  updated() {
    super.updated();
    if (this.shown === this.value)
      return;
    this.shown = this.value;
    const list = this.renderRoot.querySelector('[part="list"]'), tab = list.querySelector('[aria-selected="true"]');
    if (!tab)
      return;
    const box = list.getBoundingClientRect(), { left, right } = tab.getBoundingClientRect();
    if (left < box.left)
      list.scrollLeft += left - box.left;
    else if (right > box.right)
      list.scrollLeft += right - box.right;
  }
}

// components/containers/tabs/tag.ts
class H5Tabs2 extends TabsElement {
}
customElements.define("h5-tabs", H5Tabs2);

// dist/browser/facet-compact-0.2.0.entries/tabs.ts
install(compact);

export { H5Tabs2 };
