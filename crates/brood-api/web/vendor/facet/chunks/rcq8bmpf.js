// components/shared/messages.ts
var en = {
  required: "Required field",
  tooLong: (max) => `At most ${max} characters`,
  pattern: (hint) => hint ? `Match the requested format: ${hint}` : "Match the requested format",
  format: (example) => `Format: ${example}`,
  before: (limit) => `Not before ${limit}`,
  after: (limit) => `Not after ${limit}`,
  order: "The end is before the start",
  notInList: "Choose one of the options",
  tooSmall: (limit) => `At least ${limit}`,
  tooLarge: (limit) => `At most ${limit}`,
  step: (step) => `In steps of ${step}`,
  fileType: (name) => `${name}: this type of file is not accepted`,
  fileSize: (name, limit) => `${name} is larger than ${limit}`,
  oneFile: "Choose only one file",
  dateFields: { day: "DD", month: "MM", year: "YYYY" },
  clear: "Clear",
  close: "Close",
  cancel: "Cancel",
  ok: "OK",
  remove: (label) => `Remove ${label}`,
  chosen: (labels) => `Chosen: ${labels}`,
  suggestion: (text) => `Suggestion: ${text}. Tab takes it.`,
  chosenValues: "Chosen values",
  chooseDate: "Choose date",
  selectDate: "Select date",
  selectedDate: "Selected date",
  previousMonth: "Previous month",
  nextMonth: "Next month",
  previousYear: "Previous year",
  nextYear: "Next year",
  month: "Month",
  year: "Year",
  chooseDates: "Choose dates",
  startDate: "Start date",
  endDate: "End date",
  chooseTime: "Choose time",
  selectTime: "Select time",
  enterTime: "Enter time",
  time: "Time",
  hour: "Hour",
  minute: "Minute",
  halfOfDay: "Half of the day",
  useClock: "Use the clock",
  typeTime: "Type the time",
  chooseColor: "Choose color",
  color: "Color",
  colorModel: "Color model",
  hue: "Hue",
  saturation: "Saturation",
  brightness: "Brightness",
  red: "Red",
  green: "Green",
  blue: "Blue",
  lightness: "Lightness",
  cyan: "Cyan",
  magenta: "Magenta",
  yellow: "Yellow",
  black: "Black",
  rangeStart: (label) => label ? `${label}, minimum` : "Minimum",
  rangeEnd: (label) => label ? `${label}, maximum` : "Maximum",
  chooseFile: "Choose file",
  chooseFiles: "Choose files",
  dropFile: "or drop it here",
  dropFiles: "or drop them here",
  chosenFiles: "Chosen files",
  palettes: {
    primary: "Primary",
    secondary: "Secondary",
    tertiary: "Tertiary",
    error: "Error",
    neutral: "Neutral",
    "neutral-variant": "Neutral variant",
    accent: "Accent"
  },
  ownColor: "Own color",
  themeColor: "Color of the theme",
  resetColor: (palette) => `Reset ${palette}`,
  resetColors: "Reset all colors",
  sourceColor: "Source color",
  sourceSupporting: "Derives the palettes",
  fromImage: "From image",
  imageColors: "Colors of the image",
  imageColorsFound: (count) => count === 1 ? "1 color found in the image" : `${count} colors found in the image`,
  imageFailed: "The image could not be read",
  selectAll: "Select all rows",
  noRows: "No data",
  rowRange: (first, last, total) => `${first}–${last} of ${total}`,
  previousPage: "Previous page",
  nextPage: "Next page",
  breadcrumbs: "Breadcrumbs",
  morePath: "Show more of the path"
};
var tables = new Map;
var merged = new Map;
var listeners = new Set;
function messagesFor(lang) {
  const key = lang.toLowerCase();
  let messages = merged.get(key);
  if (!messages)
    merged.set(key, messages = { ...en, ...tables.get("en"), ...tables.get(key.split("-")[0]), ...tables.get(key) });
  return messages;
}
function onMessages(listener) {
  listeners.add(listener);
  return () => {
    listeners.delete(listener);
  };
}
function describe(problem, messages, example = "") {
  switch (problem?.code) {
    case undefined:
      return "";
    case "custom":
      return problem.message;
    case "required":
      return messages.required;
    case "tooLong":
      return messages.tooLong(problem.max);
    case "pattern":
      return messages.pattern(example);
    case "format":
      return messages.format(example);
    case "before":
      return messages.before(problem.limit);
    case "after":
      return messages.after(problem.limit);
    case "order":
      return messages.order;
    case "notInList":
      return messages.notInList;
    case "tooSmall":
      return messages.tooSmall(problem.limit);
    case "tooLarge":
      return messages.tooLarge(problem.limit);
    case "step":
      return messages.step(problem.step);
    case "fileType":
      return messages.fileType(problem.name);
    case "fileSize":
      return messages.fileSize(problem.name, problem.limit);
    case "oneFile":
      return messages.oneFile;
  }
}

// components/shared/texts.ts
class Texts {
  host;
  stop;
  constructor(host) {
    this.host = host;
    host.addController(this);
  }
  hostConnected() {
    this.stop = onMessages(() => this.host.requestUpdate());
  }
  hostDisconnected() {
    this.stop?.();
  }
  get lang() {
    for (let node = this.host;node; node = node instanceof ShadowRoot ? node.host : node.parentNode) {
      if (node instanceof HTMLElement && node.lang)
        return node.lang;
    }
    return navigator.language;
  }
  get messages() {
    return messagesFor(this.lang);
  }
  problem(problem, example) {
    return describe(problem, this.messages, example);
  }
}

export { Texts };
