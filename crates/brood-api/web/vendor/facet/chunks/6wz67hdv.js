import {
  install,
  b,
  A,
  dialogHeadless,
  compact,
  FacetElement
} from "./qe1tmd43.js";
import {
  isOutside
} from "./nj3xf3gq.js";

// components/containers/dialog/behavior.ts
class DialogBehavior {
  notify;
  state = { open: false, alert: false, returnValue: "" };
  constructor(notify = () => {}) {
    this.notify = notify;
  }
  configure(patch) {
    Object.assign(this.state, patch);
  }
  show() {
    if (this.state.open)
      return;
    Object.assign(this.state, { open: true, returnValue: "" });
    this.notify();
  }
  close(value = "") {
    if (!this.state.open)
      return;
    Object.assign(this.state, { open: false, returnValue: value });
    this.notify();
    this.notify("closed");
  }
  dismiss() {
    if (!this.state.alert)
      this.close();
  }
}

// components/containers/dialog/element.ts
class DialogElement extends FacetElement {
  static component = "dialog";
  static styles = dialogHeadless;
  static properties = {
    headline: {},
    alert: { type: Boolean },
    hasActions: { state: true }
  };
  outside = false;
  behavior = new DialogBehavior((reaction) => {
    this.sync();
    if (reaction)
      this.dispatchEvent(new Event(reaction));
  });
  constructor() {
    super();
    this.headline = "";
    this.alert = false;
    this.hasActions = false;
  }
  get open() {
    return this.behavior.state.open;
  }
  get returnValue() {
    return this.behavior.state.returnValue;
  }
  show() {
    this.behavior.show();
  }
  close(value = "") {
    this.behavior.close(value);
  }
  disconnectedCallback() {
    super.disconnectedCallback();
    this.close();
  }
  updated() {
    super.updated();
    this.sync();
  }
  sync() {
    const box = this.renderRoot?.querySelector("dialog");
    if (!box || this.open === box.open)
      return;
    if (!this.open)
      box.close();
    else if (this.isConnected) {
      box.showModal();
      this.querySelector("[autofocus]")?.focus();
    }
  }
  render() {
    return b`<dialog part="container" role=${this.alert ? "alertdialog" : A} aria-labelledby="headline" aria-describedby=${this.alert ? "content" : A}
      @cancel=${this.onCancel} @close=${this.onClose}
      @pointerdown=${(e) => {
      this.outside = isOutside(e);
    }} @click=${this.onClick}>
      <h2 part="headline" id="headline">${this.headline}</h2>
      <div part="content" id="content"><slot></slot></div>
      <div part="actions" ?hidden=${!this.hasActions} @click=${this.onAction}><slot name="actions" @slotchange=${this.onSlot}></slot></div>
    </dialog>`;
  }
  onClose(e) {
    if (!e.currentTarget.open)
      this.close();
  }
  onCancel(e) {
    if (e.target !== e.currentTarget)
      return;
    e.preventDefault();
    this.close();
  }
  onClick(e) {
    if (!this.outside || !isOutside(e))
      return;
    this.outside = false;
    this.behavior.configure({ alert: this.alert });
    this.behavior.dismiss();
  }
  onAction(e) {
    const value = e.target.closest("[value]")?.getAttribute("value");
    if (value != null && !e.defaultPrevented)
      this.close(value);
  }
  onSlot(e) {
    this.hasActions = e.target.assignedElements().length > 0;
  }
}

// components/containers/dialog/tag.ts
class H5Dialog2 extends DialogElement {
}
customElements.define("h5-dialog", H5Dialog2);

// dist/browser/facet-compact-0.2.0.entries/dialog.ts
install(compact);

export { H5Dialog2 };
