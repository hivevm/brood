import {
  install,
  b,
  A,
  snackbarHeadless,
  compact,
  FacetElement
} from "./qe1tmd43.js";
import {
  Texts
} from "./rcq8bmpf.js";
import {
  iconOr
} from "./zcpxxb6k.js";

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
  static component = "snackbar";
  static styles = snackbarHeadless;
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
  actionButton() {
    const { variant, size } = this.option("buttons", {}).action ?? {};
    return b`<h5-button part="action" variant=${variant ?? A} size=${size ?? A}>${this.action}</h5-button>`;
  }
  closeButton() {
    return b`<h5-icon-button part="close" aria-label=${this.texts.messages.close}>
      <svg viewBox="0 0 24 24" aria-hidden="true">${iconOr(this.designIcon("close"), "×")}</svg>
    </h5-icon-button>`;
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

// components/others/snackbar/tag.ts
class H5Snackbar2 extends SnackbarElement {
}
customElements.define("h5-snackbar", H5Snackbar2);

// dist/browser/facet-compact-0.2.0.entries/snackbar.ts
install(compact);

export { H5Snackbar2 };
