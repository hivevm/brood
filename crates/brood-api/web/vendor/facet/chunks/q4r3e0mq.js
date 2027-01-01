import {
  install,
  b,
  A,
  segmentedButtonHeadless,
  compact
} from "./qe1tmd43.js";
import {
  ChoiceFieldElement
} from "./694dvwwh.js";
import {
  ChoiceBehavior
} from "./2az4ps1t.js";
import {
  TooltipView
} from "./jk122m79.js";

// components/values/segmented-button/behavior.ts
class SegmentedButtonBehavior extends ChoiceBehavior {
  constructor(notify) {
    super({ options: [], value: "", disabled: false }, notify);
  }
}

// components/values/segmented-button/element.ts
class SegmentedButtonElement extends ChoiceFieldElement {
  static component = "segmented-button";
  static styles = segmentedButtonHeadless;
  behavior = new SegmentedButtonBehavior((reaction) => this.react(reaction));
  copies = new WeakMap;
  tooltip = new TooltipView(this);
  mark() {
    return b`<svg part="check" viewBox="0 0 24 24" aria-hidden="true">${this.designIcon("check")}</svg>`;
  }
  ariaTargets() {
    return [{ control: this.renderRoot.querySelector('[part="group"]'), named: !!this.label }];
  }
  icon(source) {
    if (!source)
      return { nodes: [], alone: false };
    let copy = this.copies.get(source);
    if (copy?.markup !== source.innerHTML)
      this.copies.set(source, copy = { markup: source.innerHTML, nodes: [...source.children].map((c) => c.cloneNode(true)) });
    const text = [...source.childNodes].some((n) => n.nodeType === Node.TEXT_NODE && n.textContent.trim());
    return { nodes: copy.nodes, alone: copy.nodes.length > 0 && !text };
  }
  render() {
    const { selected, entry, state } = this.behavior, sources = [...this.querySelectorAll(this.source)];
    return b`<div part="group" role="radiogroup" aria-label=${this.label || A} aria-disabled=${this.disabled}>
      ${state.options.map((option, i) => {
      const { nodes, alone } = this.icon(sources[i]);
      return b`
        <button part=${i === selected ? "segment selected" : "segment"} class=${alone ? "icon-only" : ""} type="button" role="radio" aria-checked=${i === selected}
          aria-label=${alone ? option.label : A} data-tooltip=${alone ? option.label : A}
          tabindex=${i === entry ? 0 : -1} ?disabled=${this.disabled || option.disabled}
          @click=${() => this.choose(i)} @keydown=${(e) => this.onKey(e, i)}>
          ${i === selected ? this.mark() : A}
          ${nodes.length ? b`<span part="icon" aria-hidden="true">${nodes}</span>` : A}
          ${alone ? A : b`<span part="label">${option.label}</span>`}
        </button>`;
    })}
    </div>${this.tooltip.render()}`;
  }
}

// components/values/segmented-button/tag.ts
class H5SegmentedButton2 extends SegmentedButtonElement {
}
customElements.define("h5-segmented-button", H5SegmentedButton2);

// dist/browser/facet-compact-0.2.0.entries/segmented-button.ts
install(compact);

export { H5SegmentedButton2 };
