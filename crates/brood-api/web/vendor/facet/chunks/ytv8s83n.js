// components/shared/toggle.ts
class ToggleBehavior {
  state;
  react;
  constructor(state, react = () => {}) {
    this.state = state;
    this.react = react;
  }
  configure(patch) {
    Object.assign(this.state, patch);
  }
  toggle() {
    if (this.state.disabled)
      return false;
    this.state.checked = !this.state.checked;
    this.toggled();
    this.react("input");
    this.react("change");
    return true;
  }
  reset(checked) {
    this.state.checked = checked;
  }
  toggled() {}
}

export { ToggleBehavior };
