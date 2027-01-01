import {
  install,
  b,
  tooltipElementHeadless,
  compact,
  FacetElement
} from "./qe1tmd43.js";
import {
  TooltipBehavior
} from "./0bcp5ma7.js";

// components/others/tooltip/element.ts
class TooltipElement extends FacetElement {
  static component = "tooltip";
  static styles = tooltipElementHeadless;
  static properties = { text: {} };
  behavior = new TooltipBehavior(() => this.sync());
  described;
  onEscape = (e) => {
    if (e.key === "Escape")
      this.behavior.dismiss();
  };
  constructor() {
    super();
    this.text = "";
    this.addEventListener("pointerenter", (e) => {
      if (e.pointerType !== "touch")
        this.behavior.enter();
    });
    this.addEventListener("pointerleave", () => this.behavior.leave());
    this.addEventListener("pointerdown", () => this.behavior.dismiss());
    this.addEventListener("focusin", (e) => {
      if (e.composedPath()[0].matches(":focus-visible"))
        this.behavior.focus();
    });
    this.addEventListener("focusout", () => this.behavior.blur());
  }
  get open() {
    return this.behavior.state.open;
  }
  disconnectedCallback() {
    super.disconnectedCallback();
    this.behavior.dismiss();
  }
  willUpdate() {
    this.behavior.configure({ text: this.text });
  }
  updated() {
    super.updated();
    this.describe();
  }
  sync() {
    const box = this.renderRoot?.querySelector('[part="tooltip"]');
    if (box && this.isConnected && this.open !== box.matches(":popover-open"))
      box.togglePopover(this.open);
    if (this.open)
      document.addEventListener("keydown", this.onEscape, true);
    else
      document.removeEventListener("keydown", this.onEscape, true);
  }
  render() {
    return b`<span part="anchor"><slot @slotchange=${() => this.describe()}></slot></span>
      <span part="tooltip" role="tooltip" popover="manual">${this.text}</span>`;
  }
  describe() {
    const anchor = this.renderRoot.querySelector("slot").assignedElements()[0];
    const repeats = !!anchor && (anchor.ariaLabel ?? anchor.textContent)?.trim() === this.text;
    const next = this.text && !repeats ? anchor : undefined;
    if (this.described !== next)
      this.described?.removeAttribute("aria-description");
    next?.setAttribute("aria-description", this.text);
    this.described = next;
  }
}

// components/others/tooltip/tag.ts
class H5Tooltip2 extends TooltipElement {
}
customElements.define("h5-tooltip", H5Tooltip2);

// dist/browser/facet-compact-0.2.0.entries/tooltip.ts
install(compact);

export { H5Tooltip2 };
