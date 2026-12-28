import {
  CheckedBehavior
} from "./6wtz7tpy.js";

// components/shared/file.ts
var UNITS = [["byte", 1], ["kilobyte", 1000], ["megabyte", 1e6], ["gigabyte", 1e9]];
var known = (locale) => {
  try {
    return !!Intl.getCanonicalLocales(locale)[0];
  } catch {
    return false;
  }
};
function formatSize(bytes, locale = "en") {
  const [unit, factor] = [...UNITS].reverse().find(([, f]) => bytes >= f) ?? UNITS[0];
  return new Intl.NumberFormat(known(locale) ? locale : "en", { style: "unit", unit, unitDisplay: "short", maximumFractionDigits: factor === 1 ? 0 : 1 }).format(bytes / factor);
}
function accepts(accept, { name, type }) {
  const tokens = accept.split(",").map((t) => t.trim().toLowerCase()).filter(Boolean);
  const lower = name.toLowerCase(), kind = type.toLowerCase();
  return !tokens.length || tokens.some((t) => t.startsWith(".") ? lower.endsWith(t) : t.endsWith("/*") ? kind.startsWith(t.slice(0, -1)) : kind === t);
}
var same = (a, b) => a.name === b.name && a.size === b.size && a.type === b.type;

class FileBehavior extends CheckedBehavior {
  constructor(notify) {
    super({ files: [], accept: "", multiple: false, maxSize: 0, locale: "en", required: false, disabled: false, touched: false, customError: "", rejected: null, error: null }, notify);
  }
  configure(patch) {
    if (patch.files)
      patch.files = [...patch.files];
    this.update(patch);
  }
  add(files) {
    const { disabled, multiple, accept, maxSize, locale } = this.state;
    if (disabled || !files.length)
      return;
    if (!multiple && files.length > 1)
      return this.reject({ code: "oneFile" });
    let rejected = null;
    const fitting = files.filter((file) => {
      if (!accepts(accept, file))
        rejected ??= { code: "fileType", name: file.name };
      else if (maxSize > 0 && file.size > maxSize)
        rejected ??= { code: "fileSize", name: file.name, limit: formatSize(maxSize, locale) };
      else
        return true;
      return false;
    });
    const before = this.state.files;
    const next = multiple ? [...before, ...fitting.filter((f, i) => !before.some((b) => same(b, f)) && fitting.findIndex((g) => same(g, f)) === i)] : fitting.length ? fitting : before;
    const changed = next.length !== before.length || next.some((f, i) => f !== before[i]);
    this.update({ files: next, rejected, touched: true });
    if (changed)
      this.changed();
  }
  remove(index) {
    if (this.state.disabled || !this.state.files[index])
      return;
    this.update({ files: this.state.files.filter((_, i) => i !== index), rejected: null, touched: true });
    this.changed();
  }
  get canClear() {
    return !this.state.disabled && this.state.files.length > 0;
  }
  clear() {
    if (!this.canClear)
      return;
    this.update({ files: [], rejected: null, touched: true });
    this.changed();
  }
  commit() {
    if (!this.state.disabled)
      this.update({ touched: true });
  }
  reset() {
    this.update({ files: [], rejected: null, touched: false });
  }
  get empty() {
    return !this.state.files.length;
  }
  invalid() {
    return this.state.rejected;
  }
  get urgent() {
    return super.urgent || !!this.state.rejected;
  }
  reject(problem) {
    this.update({ rejected: problem, touched: true });
  }
  changed() {
    this.notify("input");
    this.notify("change");
  }
}

export { formatSize, FileBehavior };
