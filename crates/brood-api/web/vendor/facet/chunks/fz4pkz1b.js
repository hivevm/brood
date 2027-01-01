import {
  EMPTY,
  dateFormat,
  DateTimeBehavior,
  pickerActions
} from "./e15pcmfk.js";
import {
  b,
  A
} from "./qe1tmd43.js";
import {
  i
} from "./10zsgabz.js";
import {
  iconOr
} from "./zcpxxb6k.js";

// components/shared/pickers/calendar/behavior.ts
var DAY = 86400000;
var time = (date) => Date.parse(`${date}T00:00Z`);
var iso = (ms) => new Date(ms).toISOString().slice(0, 10);
var pad = (n, digits = 2) => String(n).padStart(digits, "0");
var FIRST = "0001-01-01";
var LAST = "9999-12-31";
var isDate = (text) => /^\d{4}-\d\d-\d\d$/.test(text) && text >= FIRST && !Number.isNaN(time(text)) && iso(time(text)) === text;
function addDays(date, days) {
  const ms = time(date) + days * DAY;
  return ms < time(FIRST) ? FIRST : ms > time(LAST) ? LAST : iso(ms);
}
function addMonths(date, months) {
  const [year, month, day] = date.split("-").map(Number);
  const count = year * 12 + month - 1 + months;
  if (count < 12)
    return FIRST;
  if (count >= 120000)
    return LAST;
  const first = `${pad(Math.floor(count / 12), 4)}-${pad(count % 12 + 1)}-01`;
  return iso(time(first) + (Math.min(day, daysIn(first)) - 1) * DAY);
}
var daysIn = (date) => {
  const [year, month] = date.split("-").map(Number);
  return new Date(Date.UTC(year % 400 + 2000, month, 0)).getUTCDate();
};
var known = (locale) => {
  try {
    return !!Intl.getCanonicalLocales(locale)[0];
  } catch {
    return false;
  }
};
var today = (now) => `${pad(now.getFullYear(), 4)}-${pad(now.getMonth() + 1)}-${pad(now.getDate())}`;

class CalendarBehavior {
  notify;
  now;
  state;
  constructor(notify = () => {}, now = () => new Date) {
    this.notify = notify;
    this.now = now;
    this.state = {
      value: "",
      start: "",
      end: "",
      range: false,
      confirm: false,
      min: "",
      max: "",
      locale: "en",
      disabled: false,
      active: "",
      draft: "",
      view: "days",
      anchor: "",
      preview: ""
    };
    this.state.active = this.today;
  }
  configure({ value, start, end, ...patch }) {
    const s = this.state;
    Object.assign(s, patch);
    if (!known(s.locale))
      s.locale = "en";
    const day = (date) => date !== undefined && isDate(date) ? date : "";
    const moved = [value !== undefined && day(value) !== s.value, start !== undefined && day(start) !== s.start, end !== undefined && day(end) !== s.end];
    if (value !== undefined)
      s.value = day(value);
    if (start !== undefined)
      s.start = day(start);
    if (end !== undefined)
      s.end = day(end);
    const at = s.range ? s.start || s.end : s.value;
    if (moved.some(Boolean) && at)
      Object.assign(s, { active: at, draft: s.value, view: "days", anchor: "" });
    s.active = this.limit(s.active);
    this.notify();
  }
  get today() {
    return today(this.now());
  }
  press(date) {
    const s = this.state;
    if (s.disabled || !isDate(date) || !this.allowed(date))
      return;
    if (s.confirm && !s.range) {
      this.update({ draft: date, active: date });
    } else if (!s.range) {
      this.choose({ value: date, active: date });
    } else if (!s.anchor || date < s.anchor) {
      this.update({ anchor: date, active: date });
    } else {
      this.choose({ start: s.anchor, end: date, anchor: "", active: date });
    }
  }
  get canConfirm() {
    return !!this.state.draft && this.allowed(this.state.draft);
  }
  accept() {
    if (this.canConfirm && !this.state.disabled)
      this.choose({ value: this.state.draft });
  }
  cancel() {
    this.notify("cancel");
  }
  hover(date) {
    if (!this.state.range || date === this.state.preview)
      return;
    this.update({ preview: date });
  }
  show(view) {
    this.update({ view });
  }
  get months() {
    const { active } = this.state, year = active.slice(0, 5), current = Number(active.slice(5, 7));
    return Array.from({ length: 12 }, (_, i) => {
      const month = year + pad(i + 1);
      return { value: i + 1 - current, label: dateFormat(this.state.locale, { month: "long" }).format(time(`${month}-01`)), selected: i + 1 === current, disabled: !this.within(month) };
    });
  }
  get years() {
    const { active, min, max } = this.state, current = Number(active.slice(0, 4));
    const from = Math.max(isDate(min) ? Number(min.slice(0, 4)) : Math.min(1900, current), current - 150);
    const to = Math.min(isDate(max) ? Number(max.slice(0, 4)) : Math.max(2100, current), current + 150);
    return Array.from({ length: Math.max(0, to - from + 1) }, (_, i) => ({ value: (from + i - current) * 12, label: String(from + i), selected: from + i === current, disabled: false }));
  }
  jump(months) {
    this.moveMonths(months);
    this.show("days");
  }
  move(days) {
    this.go(addDays(this.state.active, days));
  }
  moveMonths(months) {
    this.go(addMonths(this.state.active, months));
  }
  moveInWeek(end) {
    const at = this.column(this.state.active);
    this.move(end < 0 ? -at : 6 - at);
  }
  canMove(months) {
    const { active, min, max } = this.state, length = Math.abs(months) < 12 ? 7 : 4, shown = active.slice(0, length);
    return months < 0 ? shown > (min || FIRST).slice(0, length) : shown < (max || LAST).slice(0, length);
  }
  get weeks() {
    const first = `${this.state.active.slice(0, 8)}01`, before = this.column(first), start = time(first) - before * DAY;
    return Array.from({ length: 6 }, (_, week) => Array.from({ length: 7 }, (_, column) => {
      const ms = start + (week * 7 + column) * DAY;
      if (ms < time(FIRST) || ms > time(LAST))
        return null;
      const date = iso(ms);
      return { date, day: Number(date.slice(8)), disabled: !this.allowed(date), outside: date.slice(0, 7) !== first.slice(0, 7) };
    }));
  }
  place(date) {
    const { anchor, start, end, preview, active } = this.state;
    let from = start, to = end;
    if (anchor) {
      const until = preview || active;
      from = anchor;
      to = until > anchor ? until : anchor;
    }
    if (!from || !to || to < from)
      return date === from || date === to ? "single" : "";
    if (from === to)
      return date === from ? "single" : "";
    return date === from ? "start" : date === to ? "end" : date > from && date < to ? "between" : "";
  }
  get weekdays() {
    const { locale } = this.state, short = dateFormat(locale, { weekday: "narrow" }), long = dateFormat(locale, { weekday: "long" });
    return Array.from({ length: 7 }, (_, i) => time("2024-01-01") + (i + this.firstDay - 1) * DAY).map((ms) => ({ short: short.format(ms), long: long.format(ms) }));
  }
  get title() {
    return dateFormat(this.state.locale, { month: "long", year: "numeric" }).format(time(this.state.active));
  }
  get month() {
    return dateFormat(this.state.locale, { month: "short" }).format(time(this.state.active));
  }
  get year() {
    return String(Number(this.state.active.slice(0, 4)));
  }
  get headline() {
    const { draft, locale } = this.state;
    return draft && dateFormat(locale, { weekday: "short", month: "short", day: "numeric" }).format(time(draft));
  }
  name(date) {
    return dateFormat(this.state.locale, { dateStyle: "full" }).format(time(date));
  }
  allowed(date) {
    const { min, max } = this.state;
    return !(min && date < min) && !(max && date > max);
  }
  choose(patch) {
    this.update(patch);
    this.notify("input");
    this.notify("change");
  }
  update(patch) {
    Object.assign(this.state, patch);
    this.notify();
  }
  go(date) {
    this.update({ active: this.limit(date) });
  }
  within(month) {
    const { min, max } = this.state;
    return !(min && month < min.slice(0, 7)) && !(max && month > max.slice(0, 7));
  }
  limit(date) {
    const { min, max } = this.state;
    return isDate(min) && date < min ? min : isDate(max) && date > max ? max : date;
  }
  get firstDay() {
    const locale = new Intl.Locale(this.state.locale);
    return (locale.getWeekInfo?.() ?? locale.weekInfo)?.firstDay ?? 1;
  }
  column(date) {
    return (new Date(time(date)).getUTCDay() - this.firstDay + 7) % 7;
  }
}

// components/values/field-date/behavior.ts
var time2 = (date) => Date.parse(`${date}T00:00Z`);
var pad2 = (n, digits = 2) => String(n).padStart(digits, "0");
var FIELD = { year: "numeric", month: "2-digit", day: "2-digit" };

class FieldDateBehavior extends DateTimeBehavior {
  now;
  constructor(notify, now = () => new Date) {
    super({ ...EMPTY }, notify);
    this.now = now;
  }
  get today() {
    return today(this.now());
  }
  pick(date) {
    this.confirmChoice(date);
  }
  hint(fields) {
    const names = { ...fields };
    return dateFormat(this.state.locale, FIELD).formatToParts(0).map((p) => names[p.type] ?? p.value).join("");
  }
  valid(value) {
    return isDate(value);
  }
  format(value) {
    return isDate(value) ? dateFormat(this.state.locale, FIELD).format(time2(value)) : value;
  }
  parse(text, short) {
    if (isDate(text.trim()))
      return text.trim();
    if (/\p{L}/u.test(text))
      return;
    const numbers = text.split(/\D+/).filter(Boolean);
    const order = dateFormat(this.state.locale, FIELD).formatToParts(0).map((p) => p.type).filter((type) => ["day", "month", "year"].includes(type));
    const thisYear = Number(this.today.slice(0, 4));
    if (short && numbers.length === 2)
      numbers.splice(order.indexOf("year"), 0, pad2(thisYear, 4));
    if (numbers.length !== 3)
      return;
    const part = (type) => numbers[order.indexOf(type)];
    let year = part("year");
    if (short && year.length === 2) {
      const century = Math.floor(thisYear / 100) * 100, full = century + Number(year);
      year = pad2(full > thisYear + 20 ? full - 100 : full, 4);
    }
    const date = `${year}-${part("month").padStart(2, "0")}-${part("day").padStart(2, "0")}`;
    return isDate(date) ? date : undefined;
  }
}

// components/shared/pickers/calendar/view.ts
var DAY2 = '[part~="day"][tabindex="0"]';
var SELECTED = '[part~="chosen"]';

class CalendarView {
  host;
  texts;
  callbacks;
  now;
  behavior;
  openings = 0;
  fresh = true;
  quiet = false;
  follow = "";
  look;
  modal = false;
  constructor(host, texts, callbacks, now) {
    this.host = host;
    this.texts = texts;
    this.callbacks = callbacks;
    this.now = now;
    this.behavior = this.create();
    host.addController(this);
  }
  create() {
    return new CalendarBehavior((reaction) => {
      if (this.quiet)
        return;
      this.host.requestUpdate();
      const { value, start, end } = this.behavior.state;
      if (reaction === "change")
        this.callbacks.change({ value, start, end });
      else if (reaction === "cancel")
        this.callbacks.cancel?.();
    }, this.now);
  }
  open() {
    this.behavior = this.create();
    this.openings++;
    this.fresh = true;
  }
  focus() {
    this.find(DAY2)?.focus();
  }
  find(selector) {
    return this.host.renderRoot.querySelector(selector);
  }
  hostUpdated() {
    if (this.follow === SELECTED)
      this.find(SELECTED)?.scrollIntoView({ block: "center" });
    if (!this.follow)
      return;
    this.find(this.follow)?.focus();
    this.follow = "";
  }
  render(config, modal, look) {
    this.look = look;
    this.modal = modal;
    const b2 = this.behavior, st = b2.state, wanted = { ...config, confirm: config.confirm && look.confirms && !config.range };
    if (this.fresh || Object.keys(wanted).some((key) => st[key] !== wanted[key])) {
      this.quiet = true;
      try {
        b2.configure(wanted);
      } finally {
        this.quiet = false;
      }
      this.fresh = false;
    }
    const { confirm } = st;
    return i(this.openings, b`<div part="picker" class="${confirm ? "confirm" : "plain"} ${modal ? "modal" : ""}" @mousedown=${this.keepFocus} @keydown=${(e) => this.onEscape(e)}
      @mouseleave=${() => this.behavior.hover("")}>${confirm ? this.confirmed() : this.plain()}</div>`);
  }
  plain() {
    const b2 = this.behavior, { range, anchor } = b2.state, m = this.texts.messages;
    return b`<div part="header">
        ${this.page(-1, m.previousMonth)}
        <span part="title" id="title" aria-live="polite">${b2.title}</span>
        ${this.page(1, m.nextMonth)}
      </div>
      ${range ? b`<span class="name" aria-live="polite">${anchor ? m.endDate : m.startDate}</span>` : A}
      ${this.days(b2.state.value)}`;
  }
  confirmed() {
    const b2 = this.behavior, { view, draft } = b2.state, { modal } = this, m = this.texts.messages;
    return b`${modal ? b`<div part="top"><div part="supporting">${m.selectDate}</div><div part="headline" aria-live="polite">${b2.headline || m.selectedDate}</div></div>` : A}
      <div part="header" class=${view}>
        <span class="name" id="title" aria-live="polite">${b2.title}</span>
        ${modal ? b`${this.menu("years", b2.title)}${this.page(-1, m.previousMonth)}${this.page(1, m.nextMonth)}` : b`
          <div class="group">${this.page(-1, m.previousMonth)}${this.menu("months", b2.month)}${this.page(1, m.nextMonth)}</div>
          <div class="group">${this.page(-12, m.previousYear)}${this.menu("years", b2.year)}${this.page(12, m.nextYear)}</div>`}
      </div>
      ${view === "days" ? this.days(draft, !modal) : this.list(view, view === "months" ? b2.months : b2.years)}
      ${view === "days" || modal ? pickerActions(m, this.look.buttons, () => b2.cancel(), () => b2.accept(), b2.canConfirm) : A}`;
  }
  days(selected, outside = false) {
    const b2 = this.behavior;
    return b`<table part="calendar" role="grid" aria-labelledby="title" @keydown=${(e) => this.onGridKey(e)}>
        <thead><tr>${b2.weekdays.map(({ short, long }) => b`<th part="weekday" scope="col"><span aria-hidden="true">${short}</span><span class="name">${long}</span></th>`)}</tr></thead>
        <tbody>${b2.weeks.map((week) => b`<tr>${week.map((day) => day && (outside || !day.outside) ? this.day(day, selected) : b`<td></td>`)}</tr>`)}</tbody>
      </table>`;
  }
  day({ date, day, disabled, outside }, value) {
    const b2 = this.behavior, { active, range } = b2.state, today = date === b2.today;
    const common = (parts, content) => b`<button part="day ${parts} ${today ? "today" : ""}" type="button"
      tabindex=${date === active ? 0 : -1} aria-label=${b2.name(date)} aria-current=${today ? "date" : A} aria-disabled=${disabled}
      @mouseenter=${() => b2.hover(disabled ? "" : date)} @click=${() => this.press(date, disabled)}>${content}</button>`;
    if (range) {
      const place = b2.place(date);
      return b`<td role="gridcell" part="cell ${place}" aria-selected=${!!place}>${common(`${place} ${place && place !== "between" ? "selected" : ""}`, day)}</td>`;
    }
    const selected = date === value;
    return b`<td role="gridcell" aria-selected=${selected}>${common(`${selected ? "selected" : ""} ${outside ? "outside" : ""}`, day)}</td>`;
  }
  page(months, name) {
    const icon = months < 0 ? iconOr(this.look.icons.previous, "‹") : iconOr(this.look.icons.next, "›");
    return b`<button part="month" type="button" aria-label=${name} data-tooltip=${name} aria-disabled=${!this.behavior.canMove(months)}
      @click=${() => {
      if (this.behavior.canMove(months))
        this.behavior.moveMonths(months);
    }}><svg viewBox="0 0 24 24" aria-hidden="true">${icon}</svg></button>`;
  }
  menu(view, text) {
    const b2 = this.behavior, expanded = b2.state.view === view;
    return b`<button part="menu-button" type="button" data-view=${view} aria-label=${`${this.viewName(view)}: ${text}`} aria-expanded=${expanded} aria-controls="choices"
      ?disabled=${b2.state.view !== "days" && !expanded} @click=${() => {
      if (expanded)
        this.back();
      else {
        b2.show(view);
        this.follow = SELECTED;
      }
    }}>${text}
      <svg part="arrow" viewBox="0 0 24 24" aria-hidden="true">${iconOr(this.look.icons.menu, "▾")}</svg></button>`;
  }
  list(view, choices) {
    return b`<div part="choices" id="choices" class=${view} role="listbox" aria-label=${this.viewName(view)} @keydown=${(e) => this.onListKey(e)}>
      ${choices.map(({ value, label, selected, disabled }) => b`<button part="choice ${selected ? "chosen" : ""}" type="button" role="option"
        aria-selected=${selected} tabindex=${selected ? 0 : -1} ?disabled=${disabled}
        @click=${() => {
      this.back(() => this.behavior.jump(value));
    }}><svg part="check" viewBox="0 0 24 24" aria-hidden="true">${iconOr(this.look.icons.chosen, "✓")}</svg>${label}</button>`)}</div>`;
  }
  viewName(view) {
    return view === "months" ? this.texts.messages.month : this.texts.messages.year;
  }
  back(how = () => this.behavior.show("days")) {
    this.follow = `[data-view="${this.behavior.state.view}"]`;
    how();
  }
  press(date, disabled) {
    if (disabled)
      return;
    this.behavior.press(date);
    if (this.behavior.state.confirm || this.behavior.state.anchor)
      this.follow = DAY2;
  }
  onEscape(e) {
    if (e.key !== "Escape" || this.behavior.state.view === "days")
      return;
    e.preventDefault();
    e.stopPropagation();
    this.back();
  }
  onGridKey(e) {
    const b = this.behavior;
    const keys = {
      ArrowRight: () => b.move(1),
      ArrowLeft: () => b.move(-1),
      ArrowDown: () => b.move(7),
      ArrowUp: () => b.move(-7),
      Home: () => b.moveInWeek(-1),
      End: () => b.moveInWeek(1),
      PageDown: () => b.moveMonths(e.shiftKey ? 12 : 1),
      PageUp: () => b.moveMonths(e.shiftKey ? -12 : -1)
    };
    if (!Object.hasOwn(keys, e.key))
      return;
    e.preventDefault();
    keys[e.key]();
    this.follow = DAY2;
  }
  onListKey(e) {
    const items = [...e.currentTarget.querySelectorAll("button:not(:disabled)")], at = items.indexOf(e.target);
    const row = this.modal ? 3 : 1;
    const to = { ArrowDown: at + row, ArrowUp: at - row, ArrowRight: at + 1, ArrowLeft: at - 1, Home: 0, End: items.length - 1 }[e.key];
    if (to === undefined)
      return;
    e.preventDefault();
    items[to]?.focus();
  }
  keepFocus(e) {
    if (!e.target.closest('button, [part~="actions"]'))
      e.preventDefault();
  }
}

export { isDate, FieldDateBehavior, CalendarView };
