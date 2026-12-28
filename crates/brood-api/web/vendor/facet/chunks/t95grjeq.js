// components/shared/list.ts
var SEARCH_PAUSE = 500;

class ListBehavior {
  query = "";
  typedAt = -Infinity;
  get start() {
    return this.enabled[0] ?? -1;
  }
  open() {
    if (this.state.disabled || this.state.open || !this.enabled.length)
      return;
    this.update({ open: true, active: this.start });
  }
  close() {
    this.query = "";
    if (this.state.open)
      this.update({ open: false, active: -1 });
  }
  toggle() {
    if (this.state.open)
      this.close();
    else
      this.open();
  }
  move(steps) {
    const { enabled } = this;
    if (!this.state.open || !enabled.length)
      return;
    const at = enabled.indexOf(this.state.active) + steps;
    this.update({ active: enabled[Math.max(0, Math.min(enabled.length - 1, at))] });
  }
  searching(now = Date.now()) {
    return this.query !== "" && now - this.typedAt < SEARCH_PAUSE;
  }
  search(char, now = Date.now()) {
    if (this.state.disabled)
      return;
    const query = (this.searching(now) ? this.query : "") + char.toLowerCase();
    this.open();
    this.query = query;
    this.typedAt = now;
    const same = [...query].every((c) => c === query[0]);
    const text = same ? query[0] : query;
    const { enabled } = this;
    const from = enabled.indexOf(this.state.active) + (same ? 1 : 0);
    const found = [...enabled.slice(from), ...enabled.slice(0, from)].find((i) => this.state.options[i].label.toLowerCase().startsWith(text));
    if (found !== undefined)
      this.update({ active: found });
  }
  settle() {
    if (this.state.disabled || !this.enabled.length)
      this.close();
    else if (this.state.open && !this.enabled.includes(this.state.active))
      this.update({ active: this.start });
  }
  get enabled() {
    return this.state.options.flatMap((o, i) => o.disabled ? [] : [i]);
  }
}

export { ListBehavior };
