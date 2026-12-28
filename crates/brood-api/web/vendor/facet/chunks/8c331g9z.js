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
  isOutside
} from "./nj3xf3gq.js";
// components/containers/dialog/spec/design.compact.json
var design_compact_default = {
  sizes: { default: { padding: 16, radius: 12, minWidth: 240, maxWidth: 480, margin: 16, headlineSize: 16, headlineLineHeight: 24, headlineGap: 8, fontSize: 14, lineHeight: 20, actionsGap: 16, gap: 8 } },
  variants: {
    dialog: { container: "container", outline: "outline", headline: "on-surface", text: "on-surface" }
  },
  anatomy: [
    { name: "Container", part: "container", side: "left", ring: true },
    { name: "Headline", part: "headline", side: "top" },
    { name: "Content", part: "content", side: "right" },
    { name: "Actions", part: "actions", side: "bottom" }
  ],
  measurements: [
    { name: "Left padding", size: "padding", from: "container.left", to: "headline.left", side: "top", zone: true },
    { name: "Right padding", size: "padding", from: "headline.right", to: "container.right", side: "top", zone: true },
    { name: "Top padding", size: "padding", from: "container.top", to: "headline.top", side: "left", zone: true },
    { name: "Headline line height", size: "headlineLineHeight", from: "headline.top", to: "headline.bottom", side: "right" },
    { name: "Gap to content", size: "headlineGap", from: "headline.bottom", to: "content.top", side: "left", zone: true },
    { name: "Gap to actions", size: "actionsGap", from: "content.bottom", to: "actions.top", side: "left", zone: true },
    { name: "Bottom padding", size: "padding", from: "actions.bottom", to: "container.bottom", side: "left", zone: true },
    { name: "Gap between actions", size: "gap", part: "actions", style: "column-gap" },
    { name: "Corner radius", size: "radius", part: "container", style: "border-top-left-radius" },
    { name: "Headline font size", size: "headlineSize", part: "headline", style: "font-size" },
    { name: "Content font size", size: "fontSize", part: "content", style: "font-size" }
  ],
  states: {
    enabled: "Appears in the middle of the window, the page behind it is darkened by 32 %. The states of its actions are those of the compact button"
  }
};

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
      @cancel=${this.onCancel} @close=${() => this.close()}
      @pointerdown=${(e) => {
      this.outside = isOutside(e);
    }} @click=${this.onClick}>
      <h2 part="headline" id="headline">${this.headline}</h2>
      <div part="content" id="content"><slot></slot></div>
      <div part="actions" ?hidden=${!this.hasActions} @click=${this.onAction}><slot name="actions" @slotchange=${this.onSlot}></slot></div>
    </dialog>`;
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

// components/containers/dialog/frame.ts
var dialogFrame = (d) => i3`
  :host { display: contents; }
  [part="container"] {
    box-sizing: border-box; width: fit-content; min-width: min(${px(d.minWidth)}, 100vw - ${px(2 * d.margin)}); max-width: min(${px(d.maxWidth)}, 100vw - ${px(2 * d.margin)});
    max-height: calc(100dvh - ${px(2 * d.margin)}); padding: ${px(d.padding)}; border: 0; border-radius: ${px(d.radius)}; flex-direction: column;
    font-size: ${px(d.fontSize)}; line-height: ${px(d.lineHeight)}; text-align: start;
  }
  [part="container"][open] { display: flex; }
  [part="container"]::backdrop { background: rgb(0 0 0 / .32); }
  [part="headline"] { flex: none; margin: 0 0 ${px(d.headlineGap)}; font-size: ${px(d.headlineSize)}; line-height: ${px(d.headlineLineHeight)}; overflow-wrap: anywhere; }
  [part="headline"]:empty { display: none; }
  /* Long content scrolls, headline and actions stay. As wide as the container, so that focus rings are not cut off. */
  [part="content"] { flex: 0 1 auto; min-height: 0; margin: 0 ${px(-d.padding)}; padding: 0 ${px(d.padding)}; overflow-y: auto; overscroll-behavior: contain; }
  ::slotted(p:first-of-type) { margin-top: 0; }
  ::slotted(p:last-of-type) { margin-bottom: 0; }
  [part="actions"] { flex: none; display: flex; flex-wrap: wrap; justify-content: flex-end; gap: ${px(d.gap)}; margin-top: ${px(d.actionsGap)}; }
  [part="actions"][hidden] { display: none; }
  @media (prefers-reduced-motion: no-preference) {
    [part="container"][open] { transition: opacity .15s, translate .15s; }
    @starting-style { [part="container"][open] { opacity: 0; translate: 0 -8px; } }
  }
  @media (forced-colors: active) { [part="container"] { border: 1px solid CanvasText; } }
`;

// components/containers/dialog/renderers/compact.ts
var { container, outline, headline, text } = design_compact_default.variants.dialog;

class H5Dialog2 extends DialogElement {
  static styles = [dialogFrame(design_compact_default.sizes.default), i3`
    [part="container"] {
      background: ${color(container)}; color: ${color(text)}; font-family: ${font};
      box-shadow: inset 0 0 0 1px ${color(outline)}, 0 8px 32px rgb(0 0 0 / .24);
    }
    [part="headline"] { font-weight: 600; color: ${color(headline)}; }
  `];
}
customElements.define("h5-dialog", H5Dialog2);
export { H5Dialog2 };
