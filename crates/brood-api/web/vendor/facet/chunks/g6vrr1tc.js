import {
  install,
  b,
  A,
  dataTableHeadless,
  compact,
  same
} from "./qe1tmd43.js";
import {
  ViewElement
} from "./nabms7h1.js";
import {
  iconOr
} from "./zcpxxb6k.js";

// components/views/data-table/behavior.ts
function toColumn(column) {
  const type = column.type === "number" ? "number" : "text";
  return {
    key: column.key,
    label: column.label ?? column.key,
    sortable: column.sortable ?? true,
    type,
    align: column.align ?? (type === "number" ? "end" : "start")
  };
}
var same2 = (a, b) => a.length === b.length && a.every((v, i) => v === b[i]);
var empty = (value) => value === null || value === undefined || value === "";

class DataTableBehavior {
  notify;
  state = {
    columns: [],
    rows: [],
    rowKey: "id",
    selectable: "none",
    values: [],
    sort: null,
    pageSize: 0,
    page: 0,
    manual: false,
    total: 0,
    locale: "en",
    active: { row: -1, column: 0 },
    disabled: false
  };
  collator = new Intl.Collator("en", { numeric: true });
  constructor(notify = () => {}) {
    this.notify = notify;
  }
  configure(patch) {
    if (patch.locale && patch.locale !== this.state.locale)
      this.collator = new Intl.Collator(patch.locale, { numeric: true });
    Object.assign(this.state, patch);
    this.state.values = this.fit(this.state.values);
    this.state.page = Math.max(0, Math.min(this.state.page, this.pages - 1));
    this.state.active = this.clamp(this.state.active);
    this.notify();
  }
  key(row, index = this.state.rows.indexOf(row)) {
    const value = row[this.state.rowKey];
    return empty(value) ? String(index) : String(value);
  }
  get offset() {
    return this.state.selectable === "multiple" ? 1 : 0;
  }
  get columnCount() {
    return this.state.columns.length + this.offset;
  }
  get count() {
    return this.state.manual ? Math.max(this.state.total, this.state.rows.length) : this.state.rows.length;
  }
  get pages() {
    return this.state.pageSize > 0 ? Math.max(1, Math.ceil(this.count / this.state.pageSize)) : 1;
  }
  get first() {
    return this.state.pageSize > 0 ? this.state.page * this.state.pageSize : 0;
  }
  get sorted() {
    const { rows, sort, manual, columns } = this.state;
    const column = sort && columns.find((c) => c.key === sort.key);
    if (manual || !sort || !column)
      return rows;
    const sign = sort.direction === "ascending" ? 1 : -1;
    return [...rows].sort((a, b) => {
      const x = a[sort.key], y = b[sort.key];
      if (empty(x) || empty(y))
        return Number(empty(x)) - Number(empty(y));
      const order = column.type === "number" && typeof x === "number" && typeof y === "number" ? x - y : this.collator.compare(String(x), String(y));
      return sign * order;
    });
  }
  get visible() {
    const { pageSize, manual } = this.state;
    if (manual || pageSize <= 0)
      return manual && pageSize > 0 ? this.state.rows.slice(0, pageSize) : this.sorted;
    return this.sorted.slice(this.first, this.first + pageSize);
  }
  checked(row) {
    return this.state.values.includes(this.key(row));
  }
  get all() {
    const { rows } = this.state, on = rows.filter((r) => this.checked(r)).length;
    return on > 0 && on === rows.length ? true : on ? "mixed" : false;
  }
  sortBy(key) {
    const column = this.state.columns.find((c) => c.key === key);
    if (this.state.disabled || !column?.sortable)
      return;
    const { sort } = this.state;
    const direction = sort?.key === key && sort.direction === "ascending" ? "descending" : "ascending";
    this.state.sort = { key, direction };
    this.state.page = 0;
    this.configure({});
    this.notify("sort");
  }
  goTo(page) {
    const next = Math.max(0, Math.min(this.pages - 1, page));
    if (this.state.disabled || next === this.state.page)
      return;
    this.configure({ page: next });
    this.notify("page");
  }
  move(rows, columns = 0) {
    const { row, column } = this.state.active;
    this.moveTo({ row: row + rows, column: column + columns });
  }
  moveTo(cell) {
    if (this.state.disabled)
      return;
    this.state.active = this.clamp(cell);
    this.notify();
  }
  select(index = this.state.active.row) {
    const row = this.visible[index];
    const { selectable, values, disabled } = this.state;
    if (disabled || !row || selectable === "none")
      return;
    const key = this.key(row);
    const next = selectable === "single" ? [key] : values.includes(key) ? values.filter((v) => v !== key) : [...values, key];
    this.choose(next);
  }
  selectAll() {
    if (this.state.disabled || this.state.selectable !== "multiple")
      return;
    const keys = this.state.rows.map((r) => this.key(r));
    this.choose(this.all === true ? this.state.values.filter((v) => !keys.includes(v)) : [...new Set([...this.state.values, ...keys])]);
  }
  activate() {
    const { row, column } = this.state.active;
    if (row >= 0)
      this.select(row);
    else if (column < this.offset)
      this.selectAll();
    else
      this.sortBy(this.state.columns[column - this.offset]?.key ?? "");
  }
  choose(values) {
    const next = this.fit(values);
    if (same2(next, this.state.values))
      return;
    this.state.values = next;
    this.notify("input");
    this.notify("change");
  }
  fit(values) {
    const unique = [...new Set(values)];
    return this.state.selectable === "single" ? unique.slice(0, 1) : unique;
  }
  clamp({ row, column }) {
    return {
      row: Math.max(-1, Math.min(this.visible.length - 1, row)),
      column: Math.max(0, Math.min(this.columnCount - 1, column))
    };
  }
}

// components/views/data-table/element.ts
class DataTableElement extends ViewElement {
  static component = "data-table";
  static styles = dataTableHeadless;
  static properties = {
    columns: { type: Array },
    rows: { type: Array },
    rowKey: { attribute: "row-key" },
    selectable: { reflect: true },
    sortKey: { attribute: "sort-key" },
    sortDirection: { attribute: "sort-direction" },
    pageSize: { type: Number, attribute: "page-size" },
    page: { type: Number },
    total: { type: Number },
    manual: { type: Boolean }
  };
  pageButton(direction, label, disabled) {
    return b`<h5-icon-button part=${direction} aria-label=${label} ?disabled=${disabled}>
      <svg viewBox="0 0 24 24" aria-hidden="true">${iconOr(this.designIcon(direction), direction === "previous" ? "‹" : "›")}</svg>
    </h5-icon-button>`;
  }
  behavior = new DataTableBehavior((reaction) => this.react(reaction));
  follow = false;
  constructor() {
    super();
    this.columns = [];
    this.rows = [];
    this.rowKey = "id";
    this.selectable = "none";
    this.sortKey = "";
    this.sortDirection = "ascending";
    this.pageSize = 0;
    this.page = 0;
    this.total = 0;
    this.manual = false;
  }
  react(reaction) {
    const { values, sort, page } = this.behavior.state;
    this.showSelection(values, values[0] ?? "");
    this.sortKey = sort?.key ?? "";
    if (sort)
      this.sortDirection = sort.direction;
    this.page = page;
    this.requestUpdate();
    this.emit(reaction);
  }
  push() {
    this.takeValue();
    const s = this.behavior.state;
    const sort = this.sortKey ? { key: this.sortKey, direction: this.sortDirection } : null;
    const config = {
      rowKey: this.rowKey,
      selectable: this.selectable,
      pageSize: this.pageSize,
      page: this.page,
      manual: this.manual,
      total: this.total,
      disabled: this.disabled,
      locale: this.texts.lang
    };
    const columns = this.columnsChanged();
    const changed = columns || Object.keys(config).some((key) => s[key] !== config[key]) || s.rows !== this.rows || !same(s.values, this.values) || JSON.stringify(s.sort) !== JSON.stringify(sort);
    if (changed)
      this.behavior.configure({ ...config, rows: this.rows ?? [], values: this.values, sort, columns: (this.columns ?? []).map(toColumn) });
  }
  lastColumns;
  columnsChanged() {
    const changed = this.lastColumns !== this.columns;
    this.lastColumns = this.columns;
    return changed;
  }
  willUpdate() {
    this.push();
  }
  updated() {
    super.updated();
    if (!this.follow)
      return;
    this.follow = false;
    this.renderRoot.querySelector('[tabindex="0"]')?.focus();
  }
  cell(row, column) {
    const value = row[column.key];
    if (value === null || value === undefined)
      return "";
    return column.type === "number" && typeof value === "number" ? new Intl.NumberFormat(this.texts.lang).format(value) : String(value);
  }
  ariaTargets() {
    return [{ control: this.renderRoot.querySelector("table"), named: !!this.label }];
  }
  render() {
    const b2 = this.behavior, { columns, selectable, sort, pageSize, active } = b2.state, m = this.texts.messages;
    const rows = b2.visible, multiple = selectable === "multiple", first = b2.first;
    const focus = (row, column) => !this.disabled && active.row === row && active.column === column ? 0 : -1;
    const all = b2.all;
    const direction = (column) => sort?.key === column.key ? sort.direction : column.sortable ? "none" : A;
    return b`
      <div part="label" id="label">${this.label}</div>
      <div part="scroll">
      <table part="table" role="grid" aria-labelledby=${this.label ? "label" : A}
        aria-rowcount=${b2.count + 1} aria-colcount=${b2.columnCount} aria-multiselectable=${selectable === "none" ? A : multiple}
        aria-disabled=${this.disabled} @keydown=${this.onKey}>
        <thead><tr part="header" aria-rowindex="1">
          ${multiple ? b`<th part="heading select" aria-colindex="1" @click=${() => this.act(-1, 0, () => b2.selectAll())}>
            <span part="mark" class=${all === "mixed" ? "mixed" : ""} role="checkbox" aria-checked=${String(all)} aria-label=${m.selectAll}
              tabindex=${focus(-1, 0)}><svg part="check" viewBox="0 0 24 24" aria-hidden="true">${this.designIcon("check")}</svg></span></th>` : A}
          ${columns.map((column, i) => b`<th part="heading" class="${column.align} ${column.sortable ? "sortable" : ""}" scope="col"
            aria-colindex=${i + 1 + b2.offset} aria-sort=${direction(column)} tabindex=${focus(-1, i + b2.offset)}
            @click=${() => this.act(-1, i + b2.offset, () => b2.sortBy(column.key))}>
            <span part="heading-content"><span part="heading-text">${column.label}</span>${column.sortable ? b`<svg part="sort" class=${sort?.key === column.key ? "on" : ""} viewBox="0 0 24 24" aria-hidden="true">${this.designIcon(sort?.key === column.key && sort.direction === "descending" ? "sortDescending" : "sortAscending")}</svg>` : A}</span></th>`)}
        </tr></thead>
        <tbody>${rows.length ? rows.map((row, r) => {
      const selected = b2.checked(row);
      return b`<tr part="row" class=${selected ? "selected" : ""} aria-rowindex=${first + r + 2}
            aria-selected=${selectable === "none" ? A : selected} @click=${(e) => this.onRow(e, r)}>
            ${multiple ? b`<td part="cell select" aria-colindex="1" tabindex=${focus(r, 0)}><span part="mark" aria-hidden="true"><svg part="check" viewBox="0 0 24 24">${this.designIcon("check")}</svg></span></td>` : A}
            ${columns.map((column, c) => b`<td part="cell" class=${column.align} aria-colindex=${c + 1 + b2.offset} tabindex=${focus(r, c + b2.offset)}>${this.cell(row, column)}</td>`)}
          </tr>`;
    }) : b`<tr part="row"><td part="empty" colspan=${b2.columnCount} tabindex=${focus(0, 0)}>${m.noRows}</td></tr>`}</tbody>
      </table>
      </div>
      ${pageSize > 0 ? b`<div part="footer">
        <span part="range" aria-live="polite">${m.rowRange(this.number(rows.length ? first + 1 : 0), this.number(first + rows.length), this.number(b2.count))}</span>
        <span @click=${() => this.act(active.row, active.column, () => b2.goTo(b2.state.page - 1), false)}>${this.pageButton("previous", m.previousPage, this.disabled || b2.state.page === 0)}</span>
        <span @click=${() => this.act(active.row, active.column, () => b2.goTo(b2.state.page + 1), false)}>${this.pageButton("next", m.nextPage, this.disabled || b2.state.page >= b2.pages - 1)}</span>
      </div>` : A}`;
  }
  number(n) {
    return new Intl.NumberFormat(this.texts.lang).format(n);
  }
  act(row, column, action, focus = true) {
    if (this.disabled)
      return;
    this.push();
    if (focus) {
      this.behavior.moveTo({ row, column });
      this.follow = true;
    }
    action();
  }
  onRow(e, row) {
    const cell = e.target.closest("td");
    const column = cell ? Number(cell.getAttribute("aria-colindex") ?? 1) - 1 : 0;
    this.act(row, column, () => this.behavior.select(row));
  }
  onKey(e) {
    if (e.isComposing || this.disabled)
      return;
    this.push();
    const b = this.behavior, { page } = b.state, ctrl = e.ctrlKey || e.metaKey;
    const keys = {
      ArrowDown: () => b.move(1),
      ArrowUp: () => b.move(-1),
      ArrowRight: () => b.move(0, 1),
      ArrowLeft: () => b.move(0, -1),
      Home: () => b.moveTo({ row: ctrl ? -1 : b.state.active.row, column: 0 }),
      End: () => b.moveTo({ row: ctrl ? Infinity : b.state.active.row, column: Infinity }),
      PageDown: () => b.state.pageSize > 0 ? b.goTo(page + 1) : b.move(10),
      PageUp: () => b.state.pageSize > 0 ? b.goTo(page - 1) : b.move(-10),
      Enter: () => b.activate(),
      " ": () => b.activate()
    };
    const action = ctrl && e.key === "a" && b.state.selectable === "multiple" ? () => b.selectAll() : !ctrl || e.key === "Home" || e.key === "End" ? Object.hasOwn(keys, e.key) ? keys[e.key] : undefined : undefined;
    if (!action)
      return;
    this.follow = true;
    action();
    e.preventDefault();
    e.stopPropagation();
  }
}

// components/views/data-table/tag.ts
class H5DataTable2 extends DataTableElement {
}
customElements.define("h5-data-table", H5DataTable2);

// dist/browser/facet-compact-0.2.0.entries/data-table.ts
install(compact);

export { H5DataTable2 };
