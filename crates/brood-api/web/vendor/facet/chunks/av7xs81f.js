import {
  w
} from "./jpbq8dsq.js";

// components/shared/compact/icons.ts
var icon = (path) => w`<path d=${path}></path>`;
var icons = {
  arrowDown: icon("M7 10l5 5 5-5z"),
  arrowUp: icon("M7 14l5-5 5 5z"),
  previous: icon("M15.4 7.4 14 6l-6 6 6 6 1.4-1.4-4.6-4.6z"),
  next: icon("M8.6 16.6 10 18l6-6-6-6-1.4 1.4 4.6 4.6z"),
  more: icon("M6 10a2 2 0 1 0 0 4 2 2 0 0 0 0-4zm12 0a2 2 0 1 0 0 4 2 2 0 0 0 0-4zm-6 0a2 2 0 1 0 0 4 2 2 0 0 0 0-4z"),
  chevronDown: icon("M16.6 8.6 12 13.2 7.4 8.6 6 10l6 6 6-6z"),
  check: icon("M9 16.2 4.8 12l-1.4 1.4L9 19 21 7l-1.4-1.4z"),
  close: icon("M19 6.4 17.6 5 12 10.6 6.4 5 5 6.4l5.6 5.6L5 17.6 6.4 19l5.6-5.6 5.6 5.6 1.4-1.4-5.6-5.6z"),
  calendar: icon("M19 4h-1V2h-2v2H8V2H6v2H5a2 2 0 0 0-2 2v14a2 2 0 0 0 2 2h14a2 2 0 0 0 2-2V6a2 2 0 0 0-2-2zm0 16H5V10h14v10zm0-12H5V6h14v2z"),
  clock: icon("M12 2a10 10 0 1 0 0 20 10 10 0 0 0 0-20zm0 18a8 8 0 1 1 0-16 8 8 0 0 1 0 16zm.5-13H11v6l5.2 3.2.8-1.3-4.5-2.7V7z"),
  keyboard: icon("M20 5H4a2 2 0 0 0-2 2v10a2 2 0 0 0 2 2h16a2 2 0 0 0 2-2V7a2 2 0 0 0-2-2zm0 12H4V7h16v10zm-9-9h2v2h-2zm0 3h2v2h-2zM8 8h2v2H8zm0 3h2v2H8zm-3 0h2v2H5zm0-3h2v2H5zm3 6h8v2H8zm6-3h2v2h-2zm0-3h2v2h-2zm3 3h2v2h-2zm0-3h2v2h-2z"),
  upload: icon("M11 16V7.85l-2.6 2.6L7 9l5-5 5 5-1.4 1.45-2.6-2.6V16zm-7 4v-5h2v3h12v-3h2v5z"),
  file: icon("M14 2H6a2 2 0 0 0-2 2v16a2 2 0 0 0 2 2h12a2 2 0 0 0 2-2V8zM6 20V4h7v5h5v11z"),
  attach: icon("M16.5 6v11.5a4 4 0 0 1-8 0V5a2.5 2.5 0 0 1 5 0v10.5a1 1 0 0 1-2 0V6H10v9.5a2.5 2.5 0 0 0 5 0V5a4 4 0 0 0-8 0v12.5a5.5 5.5 0 0 0 11 0V6z"),
  image: icon("M5 21q-.825 0-1.412-.587T3 19V5q0-.825.588-1.412T5 3h14q.825 0 1.413.588T21 5v14q0 .825-.587 1.413T19 21zm0-2h14V5H5zm1-2h12l-3.75-5-3 4L9 13z"),
  reset: icon("M7 19v-2h7.1c1.05 0 1.96-.33 2.74-1S18 14.5 18 13.5s-.39-1.83-1.16-2.5S15.15 10 14.1 10H7.8l2.6 2.6L9 14 4 9l5-5 1.4 1.4L7.8 8h6.3c1.62 0 3 .53 4.16 1.58S20 11.93 20 13.5s-.58 2.87-1.74 3.93S15.72 19 14.1 19z"),
  arrowUpward: icon("M4 12l1.4 1.4L11 7.8V20h2V7.8l5.6 5.6L20 12l-8-8z"),
  arrowDownward: icon("M20 12l-1.4-1.4-5.6 5.6V4h-2v12.2l-5.6-5.6L4 12l8 8z")
};

export { icons };
