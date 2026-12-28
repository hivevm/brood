// components/values/slider/behavior.ts
class SliderBehavior {
  notify;
  state = { value: 0, min: 0, max: 100, step: 1, disabled: false };
  committed = 0;
  constructor(notify = () => {}) {
    this.notify = notify;
  }
  configure(patch) {
    const before = this.state.value;
    Object.assign(this.state, patch);
    this.state.value = this.fit(this.state.value);
    if (this.state.value !== before)
      this.committed = this.state.value;
    this.notify();
  }
  input(value) {
    const next = this.fit(value);
    if (this.state.disabled || next === this.state.value)
      return;
    this.state.value = next;
    this.notify();
    this.notify("input");
  }
  commit() {
    if (this.state.disabled || this.state.value === this.committed)
      return;
    this.committed = this.state.value;
    this.notify("change");
  }
  reset(value) {
    this.configure({ value });
  }
  get fraction() {
    const { value, min, max } = this.state;
    return max > min ? (value - min) / (max - min) : 0;
  }
  fit(value) {
    return fit(value, this.state);
  }
}
function fit(value, { min, max, step }) {
  if (!Number.isFinite(value) || max <= min)
    return min;
  const limited = Math.max(min, Math.min(max, value));
  if (!(step > 0))
    return limited;
  const last = Math.floor((max - min) / step + 0.000000001), steps = Math.min(last, Math.round((limited - min) / step));
  return Number((min + steps * step).toFixed(10));
}

export { SliderBehavior, fit };
