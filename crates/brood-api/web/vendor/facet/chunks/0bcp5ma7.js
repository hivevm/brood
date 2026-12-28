// components/others/tooltip/behavior.ts
var SHOW_DELAY = 500;
var HIDE_DELAY = 150;

class TooltipBehavior {
  notify;
  static current;
  state = { text: "", open: false };
  timer;
  hovered = false;
  focused = false;
  constructor(notify = () => {}) {
    this.notify = notify;
  }
  configure(patch) {
    Object.assign(this.state, patch);
    if (!this.state.text)
      this.dismiss();
  }
  enter() {
    this.hovered = true;
    clearTimeout(this.timer);
    this.timer = setTimeout(() => this.show(), SHOW_DELAY);
  }
  leave() {
    this.hovered = false;
    clearTimeout(this.timer);
    if (!this.focused)
      this.timer = setTimeout(() => this.dismiss(), HIDE_DELAY);
  }
  focus() {
    this.focused = true;
    this.show();
  }
  blur() {
    this.focused = false;
    if (!this.hovered)
      this.dismiss();
  }
  dismiss() {
    clearTimeout(this.timer);
    if (TooltipBehavior.current === this)
      TooltipBehavior.current = undefined;
    this.set(false);
  }
  show() {
    clearTimeout(this.timer);
    if (!this.state.text)
      return;
    if (TooltipBehavior.current !== this)
      TooltipBehavior.current?.dismiss();
    TooltipBehavior.current = this;
    this.set(true);
  }
  set(open) {
    if (this.state.open === open)
      return;
    this.state.open = open;
    this.notify();
  }
}

export { TooltipBehavior };
