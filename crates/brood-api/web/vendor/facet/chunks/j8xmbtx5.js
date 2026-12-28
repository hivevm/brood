// components/actions/button/behavior.ts
class ButtonBehavior {
  react;
  state = { disabled: false, type: "button", toggle: false, pressed: false };
  constructor(react = () => {}) {
    this.react = react;
  }
  configure(patch) {
    Object.assign(this.state, patch);
  }
  activate() {
    if (this.state.disabled)
      return false;
    if (this.state.toggle) {
      this.state.pressed = !this.state.pressed;
      this.react("change");
    }
    if (this.state.type !== "button")
      this.react(this.state.type);
    return true;
  }
  revert() {
    if (this.state.toggle)
      this.state.pressed = !this.state.pressed;
  }
}

export { ButtonBehavior };
