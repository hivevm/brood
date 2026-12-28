import {
  b
} from "./jpbq8dsq.js";
import {
  TooltipBehavior
} from "./0bcp5ma7.js";

// components/others/tooltip/view.ts
var anchorOf = (e) => e.composedPath().find((n) => n instanceof Element && n.hasAttribute("data-tooltip"));
var shows = (anchor) => anchor.getAttribute("aria-expanded") !== "true";
var isTooltip = (e) => e.composedPath().some((n) => n instanceof Element && n.id === "tooltip");

class TooltipView {
  host;
  behavior = new TooltipBehavior(() => this.host.requestUpdate());
  anchor;
  root;
  onEscape = (e) => {
    if (e.key === "Escape")
      this.behavior.dismiss();
  };
  listeners = [
    ["pointerover", (e) => {
      if (e.pointerType === "touch")
        return;
      const anchor = anchorOf(e);
      if (anchor) {
        if (shows(anchor))
          this.point(anchor);
      } else if (isTooltip(e))
        this.behavior.enter();
    }],
    ["pointerout", (e) => {
      const to = e.relatedTarget;
      if ((anchorOf(e) || isTooltip(e)) && !(to && this.root?.contains(to) && to.closest?.("[data-tooltip], #tooltip")))
        this.behavior.leave();
    }],
    ["pointerdown", () => this.behavior.dismiss()],
    ["focusin", (e) => {
      const anchor = anchorOf(e);
      if (!anchor || !shows(anchor) || !anchor.matches(":focus-visible"))
        return;
      this.show(anchor);
      this.behavior.focus();
    }],
    ["focusout", () => this.behavior.blur()]
  ];
  constructor(host) {
    this.host = host;
    host.addController(this);
  }
  get open() {
    return this.behavior.state.open;
  }
  hostConnected() {
    this.root = this.host.renderRoot;
    for (const [type, listener] of this.listeners)
      this.root.addEventListener(type, listener);
  }
  hostDisconnected() {
    for (const [type, listener] of this.listeners)
      this.root?.removeEventListener(type, listener);
    this.behavior.dismiss();
    document.removeEventListener("keydown", this.onEscape, true);
  }
  hostUpdated() {
    const box = this.root && this.root.querySelector("#tooltip");
    const open = this.open && !!this.anchor?.isConnected && shows(this.anchor);
    this.anchor?.toggleAttribute("data-tooltip-anchor", open);
    if (box && open !== box.matches(":popover-open"))
      box.togglePopover(open);
    if (open)
      document.addEventListener("keydown", this.onEscape, true);
    else
      document.removeEventListener("keydown", this.onEscape, true);
  }
  render() {
    return b`<span part="tooltip" id="tooltip" role="tooltip" popover="manual" aria-hidden="true">${this.anchor?.dataset.tooltip ?? ""}</span>`;
  }
  point(anchor) {
    if (this.open && anchor !== this.anchor) {
      this.show(anchor);
      return;
    }
    this.show(anchor, false);
    this.behavior.enter();
  }
  show(anchor, update = true) {
    const changed = anchor !== this.anchor;
    if (changed)
      this.anchor?.removeAttribute("data-tooltip-anchor");
    this.anchor = anchor;
    this.behavior.configure({ text: anchor.dataset.tooltip ?? "" });
    if (changed && update)
      this.host.requestUpdate();
  }
}

export { TooltipView };
