import {
  i3,
  b,
  A,
  FacetElement,
  px,
  color,
  font
} from "./jpbq8dsq.js";
import {
  Texts
} from "./5vd1y75g.js";
import {
  icons
} from "./pxrb93fj.js";
// components/others/snackbar/spec/design.compact.json
var design_compact_default = {
  sizes: { default: { height: 40, padding: 12, fontSize: 14, lineHeight: 20, radius: 8, gap: 8, minWidth: 240, maxWidth: 480, margin: 16, paddingClose: 6 } },
  variants: {
    message: { container: "container", outline: "outline", text: "on-surface" },
    action: { container: "container", outline: "outline", text: "on-surface", action: "on-surface", icon: "on-surface-muted" }
  },
  anatomy: [
    { name: "Container", part: "container", side: "left", ring: true },
    { name: "Supporting text", part: "message", side: "top" },
    { name: "Action (optional)", part: "action", side: "bottom" },
    { name: "Close button (with an action)", part: "close", side: "top" }
  ],
  measurements: [
    { name: "Height", size: "height", from: "container.top", to: "container.bottom", side: "left" },
    { name: "Left padding", size: "padding", from: "container.left", to: "message.left", side: "top", zone: true },
    { name: "Right padding", size: "padding", from: "message.right", to: "container.right", side: "top", zone: true, variants: ["message"] },
    { name: "Gap to action", size: "gap", from: "message.right", to: "action.left", side: "top", zone: true },
    { name: "Gap to close button", size: "gap", from: "action.right", to: "close.left", side: "top", zone: true },
    { name: "Right padding", size: "paddingClose", from: "close.right", to: "container.right", side: "top", zone: true, variants: ["action"] },
    { name: "Line height", size: "lineHeight", from: "message.content.top", to: "message.content.bottom", side: "right" },
    { name: "Corner radius", size: "radius", part: "container", style: "border-top-left-radius" },
    { name: "Font size", size: "fontSize", part: "message", style: "font-size" }
  ],
  states: {
    enabled: "Appears at the bottom of the window. The states of its buttons are those of the compact button and icon button"
  }
};

// components/others/snackbar/behavior.ts
var DURATION = 4000;

class SnackbarBehavior {
  notify;
  state = { message: "", action: "", duration: DURATION, open: false };
  timer;
  held = false;
  constructor(notify = () => {}) {
    this.notify = notify;
  }
  configure(patch) {
    Object.assign(this.state, patch);
    this.notify();
  }
  show() {
    this.state.open = true;
    this.start();
    this.notify();
  }
  close() {
    if (!this.state.open)
      return;
    clearTimeout(this.timer);
    this.state.open = this.held = false;
    this.notify();
    this.notify("closed");
  }
  activate() {
    if (!this.state.open)
      return;
    this.notify("action");
    this.close();
  }
  hold(held) {
    this.held = held;
    this.start();
  }
  start() {
    clearTimeout(this.timer);
    if (this.state.open && !this.held && !this.state.action)
      this.timer = setTimeout(() => this.close(), this.state.duration);
  }
}

// components/others/snackbar/element.ts
class SnackbarElement extends FacetElement {
  static properties = {
    message: {},
    action: {},
    duration: { type: Number }
  };
  returnTo = null;
  texts = new Texts(this);
  behavior = new SnackbarBehavior((reaction) => {
    this.requestUpdate();
    this.emit(reaction);
  });
  constructor() {
    super();
    this.message = "";
    this.action = "";
    this.duration = DURATION;
  }
  get open() {
    return this.behavior.state.open;
  }
  show(message = this.message, { action = "", duration = DURATION } = {}) {
    Object.assign(this, { message, action, duration });
    this.behavior.configure({ message, action, duration });
    this.behavior.show();
  }
  close() {
    this.behavior.close();
  }
  disconnectedCallback() {
    super.disconnectedCallback();
    this.close();
  }
  updated() {
    super.updated();
    const { open } = this.behavior.state, box = this.renderRoot.querySelector('[part="container"]');
    if (!this.isConnected || open === box.matches(":popover-open"))
      return;
    const focused = box.matches(":focus-within");
    box.togglePopover(open);
    if (!open && focused)
      this.returnTo?.focus();
  }
  render() {
    return b`<span class="live" role="status">${this.open ? this.message : ""}</span>
      <div part="container" popover="manual" class=${this.action ? "with-action" : ""}
        @pointerenter=${() => this.behavior.hold(true)} @pointerleave=${(e) => this.behavior.hold(e.currentTarget.matches(":focus-within"))}
        @focusin=${this.onFocus} @focusout=${() => this.behavior.hold(false)} @keydown=${this.onKey}>
        <span part="message" aria-hidden="true">${this.message}</span>
        ${this.action ? b`
          <span class="place" @click=${() => this.behavior.activate()}>${this.actionButton()}</span>
          <span class="place" @click=${() => this.close()}>${this.closeButton()}</span>` : A}
      </div>`;
  }
  onFocus(e) {
    this.behavior.hold(true);
    const from = e.relatedTarget;
    if (from && !this.renderRoot.contains(from))
      this.returnTo = from;
  }
  onKey(e) {
    if (e.key !== "Escape")
      return;
    e.stopPropagation();
    this.close();
  }
}

// components/others/snackbar/frame.ts
var snackbarFrame = (d) => i3`
  :host { display: contents; }
  .live { position: fixed; width: 1px; height: 1px; overflow: hidden; clip-path: inset(50%); white-space: nowrap; }
  [part="container"] {
    position: fixed; inset: auto 0 ${px(d.margin)}; margin: 0 auto; border: 0; box-sizing: border-box; align-items: center; gap: ${px(d.gap)};
    width: fit-content; min-width: min(${px(d.minWidth)}, 100vw - ${px(2 * d.margin)}); max-width: min(${px(d.maxWidth)}, 100vw - ${px(2 * d.margin)});
    min-height: ${px(d.height)}; padding: 0 ${px(d.padding)}; border-radius: ${px(d.radius)};
    font-size: ${px(d.fontSize)}; line-height: ${px(d.lineHeight)};
  }
  [part="container"]:popover-open { display: flex; }
  [part="container"].with-action { padding-right: ${px(d.paddingClose)}; }
  [part="message"] { flex: 1; min-width: 0; padding: ${px((d.height - d.lineHeight) / 2)} 0; overflow-wrap: anywhere; }
  .place { display: contents; }
  [part="action"], [part="close"] { flex: none; }
  @media (prefers-reduced-motion: no-preference) {
    [part="container"]:popover-open { transition: opacity .15s, translate .15s; }
    @starting-style { [part="container"]:popover-open { opacity: 0; translate: 0 8px; } }
  }
  @media (forced-colors: active) { [part="container"] { border: 1px solid CanvasText; } }
`;

// components/others/snackbar/renderers/compact.ts
var { container, outline, text } = design_compact_default.variants.message;

class H5Snackbar2 extends SnackbarElement {
  actionButton() {
    return b`<h5-button part="action">${this.action}</h5-button>`;
  }
  closeButton() {
    return b`<h5-icon-button part="close" aria-label=${this.texts.messages.close}>
      <svg viewBox="0 0 24 24" aria-hidden="true">${icons.close}</svg>
    </h5-icon-button>`;
  }
  static styles = [snackbarFrame(design_compact_default.sizes.default), i3`
    [part="container"] {
      background: ${color(container)}; color: ${color(text)}; font-family: ${font};
      box-shadow: inset 0 0 0 1px ${color(outline)}, 0 4px 16px rgb(0 0 0 / .16);
    }
  `];
}
customElements.define("h5-snackbar", H5Snackbar2);
export { H5Snackbar2 };
