import {
  b,
  A
} from "./jpbq8dsq.js";
import {
  c
} from "./y06eab6t.js";

// components/shared/field-parts.ts
var hasLeading = (host) => !!host.querySelector(':scope > [slot="leading-icon"]');
var leading = (host, update) => b`<span part="leading" ?hidden=${!hasLeading(host)}><slot name="leading-icon" @slotchange=${update}></slot></span>`;
var clearButton = (label, icon, clear) => b`<button part="clear" type="button" aria-label=${label} data-tooltip=${label} @mousedown=${(e) => e.preventDefault()} @click=${clear}><svg
    part="clear-icon" viewBox="0 0 24 24" aria-hidden="true">${icon}</svg></button>`;
var trailing = (buttons, tooltip) => buttons.length ? b`<span class="trailing">${c(buttons, (button) => button.strings, (button) => button)}</span>${tooltip.render()}` : A;
var sides = (host, buttons) => ({
  classes: `${hasLeading(host) ? "with-leading" : ""} ${buttons ? "with-trailing" : ""}`,
  style: `--buttons: ${buttons}`
});

export { leading, clearButton, trailing, sides };
