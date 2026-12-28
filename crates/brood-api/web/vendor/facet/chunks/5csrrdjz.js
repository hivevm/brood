import {
  i3,
  b,
  A,
  same,
  px,
  color,
  tint,
  font
} from "./jpbq8dsq.js";
import {
  ViewElement
} from "./qpcwmzf6.js";
import {
  icons
} from "./pxrb93fj.js";
// components/views/data-table/spec/design.compact.json
var design_compact_default = {
  sizes: { default: { headerHeight: 32, height: 32, padding: 8, gap: 4, radius: 8, fontSize: 14, lineHeight: 20, headingSize: 12, sortIcon: 16, box: 16, boxRadius: 4, icon: 16, selectedBar: 3, footerHeight: 36, footerSize: 12, footerGap: 4, labelSize: 12, labelLineHeight: 16, labelGap: 4 } },
  variants: {
    single: { container: "surface", text: "on-surface", heading: "on-surface-muted", divider: "outline", header: "fill", selected: "fill", selectedBar: "accent" },
    multiple: { container: "surface", text: "on-surface", box: "outline-strong", checked: "accent", check: "on-accent" }
  },
  colors: { label: "on-surface", focus: "accent", sort: "on-surface-muted", footer: "on-surface-muted", outline: "outline-strong" },
  minTouchTarget: 28,
  anatomy: [
    { name: "Label (optional)", part: "label", side: "top" },
    { name: "Container", part: "scroll", side: "left", ring: true },
    { name: "Header cell", part: "heading", side: "top", at: 0.7 },
    { name: "Sort icon", part: "sort", side: "top" },
    { name: "Checkbox", part: "mark", side: "left", variants: ["multiple"] },
    { name: "Data cell", part: "cell", side: "right" },
    { name: "Footer with pages (optional)", part: "footer", side: "bottom" }
  ],
  measurements: [
    { name: "Header row height", size: "headerHeight", from: "heading.top", to: "heading.bottom", side: "left" },
    { name: "Row height", size: "height", from: "cell.top", to: "cell.bottom", side: "left" },
    { name: "Cell, left padding", size: "padding", from: "cell.left", to: "cell.content.left", side: "bottom", zone: true, across: "cell" },
    { name: "Sort icon", size: "sortIcon", from: "sort.left", to: "sort.right", side: "top" },
    { name: "Checkbox", size: "box", from: "mark.left", to: "mark.right", side: "top", variants: ["multiple"] },
    { name: "Footer height", size: "footerHeight", from: "footer.top", to: "footer.bottom", side: "right" },
    { name: "Corner radius", size: "radius", part: "scroll", style: "border-top-left-radius" },
    { name: "Cell font size", size: "fontSize", part: "cell", style: "font-size" },
    { name: "Header font size", size: "headingSize", part: "heading", style: "font-size" }
  ],
  states: {
    enabled: "Rows of 32 px between dividers in outline, the header row in fill. single: the selected row in fill with a bar in accent at its start. multiple: a checkbox at the start of every row and in the header",
    hovered: "Row: 6 % of the text color. Sortable header: its sort icon appears",
    focused: "The active cell: outline of 2 px in accent",
    disabled: "The whole component at 45 % opacity"
  }
};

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
              tabindex=${focus(-1, 0)}><svg part="check" viewBox="0 0 24 24" aria-hidden="true">${this.icons.check}</svg></span></th>` : A}
          ${columns.map((column, i) => b`<th part="heading" class="${column.align} ${column.sortable ? "sortable" : ""}" scope="col"
            aria-colindex=${i + 1 + b2.offset} aria-sort=${direction(column)} tabindex=${focus(-1, i + b2.offset)}
            @click=${() => this.act(-1, i + b2.offset, () => b2.sortBy(column.key))}>
            <span part="heading-content"><span part="heading-text">${column.label}</span>${column.sortable ? b`<svg part="sort" class=${sort?.key === column.key ? "on" : ""} viewBox="0 0 24 24" aria-hidden="true">${sort?.key === column.key && sort.direction === "descending" ? this.icons.sortDescending : this.icons.sortAscending}</svg>` : A}</span></th>`)}
        </tr></thead>
        <tbody>${rows.length ? rows.map((row, r) => {
      const selected = b2.checked(row);
      return b`<tr part="row" class=${selected ? "selected" : ""} aria-rowindex=${first + r + 2}
            aria-selected=${selectable === "none" ? A : selected} @click=${(e) => this.onRow(e, r)}>
            ${multiple ? b`<td part="cell select" aria-colindex="1" tabindex=${focus(r, 0)}><span part="mark" aria-hidden="true"><svg part="check" viewBox="0 0 24 24">${this.icons.check}</svg></span></td>` : A}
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

// components/views/data-table/renderers/compact.ts
var d = design_compact_default.sizes.default;
var { single, multiple } = design_compact_default.variants;
var c = design_compact_default.colors;

class H5DataTable2 extends DataTableElement {
  icons = { sortAscending: icons.arrowUpward, sortDescending: icons.arrowDownward, previous: icons.previous, next: icons.next, check: icons.check };
  pageButton(direction, label, disabled) {
    return b`<h5-icon-button part=${direction} aria-label=${label} ?disabled=${disabled}>
      <svg viewBox="0 0 24 24" aria-hidden="true">${this.icons[direction]}</svg>
    </h5-icon-button>`;
  }
  static styles = [i3`
    :host { display: inline-flex; flex-direction: column; max-width: 100%; vertical-align: top; font-family: ${font}; }
    [part="label"] {
      margin-bottom: ${px(d.labelGap)}; font-size: ${px(d.labelSize)}; line-height: ${px(d.labelLineHeight)}; font-weight: 500; color: ${color(c.label)};
    }
    [part="label"]:empty { display: none; }
    [part="scroll"] {
      overflow: auto; border-radius: ${px(d.radius)}; background: ${color(single.container)}; color: ${color(single.text)};
      box-shadow: inset 0 0 0 1px ${color(c.outline)};
    }
    [part="table"] { border-collapse: separate; border-spacing: 0; min-width: 100%; font-size: ${px(d.fontSize)}; line-height: ${px(d.lineHeight)}; }
    [part~="heading"], [part~="cell"], [part="empty"] {
      box-sizing: border-box; padding: 0 ${px(d.padding)}; text-align: start; white-space: nowrap; outline: none;
      box-shadow: inset 0 -1px 0 ${color(single.divider)};
    }
    [part~="heading"] {
      position: sticky; top: 0; z-index: 1; height: ${px(d.headerHeight)}; background: ${color(single.header)};
      font-size: ${px(d.headingSize)}; font-weight: 600; color: ${color(single.heading)}; user-select: none;
    }
    [part~="heading"]:first-child { border-start-start-radius: ${px(d.radius)}; }
    [part~="heading"]:last-child { border-start-end-radius: ${px(d.radius)}; }
    [part~="heading"].sortable { cursor: pointer; }
    [part~="cell"], [part="empty"] { height: ${px(d.height)}; }
    tbody tr:last-child > * { box-shadow: none; }
    .end { text-align: end; }
    [part="heading-content"] { display: inline-flex; align-items: center; gap: ${px(d.gap)}; vertical-align: middle; }
    .end [part="heading-content"] { flex-direction: row-reverse; }
    [part="sort"] { flex: none; width: ${px(d.sortIcon)}; height: ${px(d.sortIcon)}; fill: ${color(c.sort)}; opacity: 0; }
    [part="sort"].on { opacity: 1; }
    [part~="heading"]:is(:hover, :focus-visible) [part="sort"]:not(.on) { opacity: .5; }
    [part="row"] { cursor: default; }
    :host(:not([selectable="none"])) [part="row"] { cursor: pointer; }
    [part="row"]:hover > [part~="cell"] { background: ${tint("transparent", 6)}; }
    :host([selectable="single"]) [part="row"].selected > * { background: ${color(single.selected)}; }
    :host([selectable="single"]) [part="row"].selected > :first-child { box-shadow: inset ${px(d.selectedBar)} 0 0 ${color(single.selectedBar)}, inset 0 -1px 0 ${color(single.divider)}; }
    [part~="heading"]:focus-visible, [part~="cell"]:focus-visible, [part="empty"]:focus-visible { outline: 2px solid ${color(c.focus)}; outline-offset: -2px; }
    [part~="select"] { width: ${px(d.box)}; }

    /* Checkboxes of multiple. */
    [part="mark"] {
      display: inline-block; position: relative; box-sizing: border-box; width: ${px(d.box)}; height: ${px(d.box)}; vertical-align: middle;
      border-radius: ${px(d.boxRadius)}; box-shadow: inset 0 0 0 1px ${color(multiple.box)}; outline: none;
    }
    [part="check"] { position: absolute; inset: 0; width: ${px(d.icon)}; height: ${px(d.icon)}; fill: ${color(multiple.check)}; visibility: hidden; }
    .selected [part="mark"], [part="mark"][aria-checked="true"], [part="mark"].mixed { background: ${color(multiple.checked)}; box-shadow: none; }
    .selected [part="check"], [aria-checked="true"] [part="check"] { visibility: visible; }
    [part="mark"].mixed::after { content: ""; position: absolute; left: 3px; right: 3px; top: calc(50% - 1px); height: 2px; background: ${color(multiple.check)}; }
    [part="mark"]:focus-visible { outline: 2px solid ${color(c.focus)}; outline-offset: 2px; }

    [part="footer"] {
      display: flex; align-items: center; justify-content: flex-end; gap: ${px(d.footerGap)}; box-sizing: border-box; min-height: ${px(d.footerHeight)};
      padding: 0 ${px(d.footerGap)} 0 ${px(d.padding)}; font-size: ${px(d.footerSize)}; color: ${color(c.footer)};
    }
    [part="range"] { margin-inline-end: ${px(d.padding)}; }
    :host([disabled]) { opacity: .45; }
    :host([disabled]) [part="table"] { pointer-events: none; }
    @media (forced-colors: active) {
      [part="scroll"] { border: 1px solid CanvasText; }
      [part="row"].selected > * { outline: 2px solid Highlight; outline-offset: -2px; }
      [part~="heading"]:focus-visible, [part~="cell"]:focus-visible { outline-color: CanvasText; }
      [part="mark"] { border: 1px solid CanvasText; }
      [part="check"], [part="sort"] { fill: CanvasText !important; }
    }
  `];
}
customElements.define("h5-data-table", H5DataTable2);
export { H5DataTable2 };
