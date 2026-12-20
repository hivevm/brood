// The page's own look of a choice. Each `<select>` stays in the page and holds the value, unseen, so
// that a script reads and sets it as ever; beside it stands what the user sees: a button with a menu
// or, with `data-segments` and at most three options, all of them side by side.

const FEW = 3;
const CHEVRON = '<svg viewBox="0 0 16 16" aria-hidden="true"><path d="M4 6l4 4 4-4"/></svg>';
const TICK = '<svg viewBox="0 0 16 16" class="tick" aria-hidden="true"><path d="M3 8.5l3.5 3.5L13 4.5"/></svg>';
const value = Object.getOwnPropertyDescriptor(HTMLSelectElement.prototype, "value");

function node(tag, props = {}, ...children) {
  const made = document.createElement(tag);
  Object.assign(made, props);
  made.append(...children);
  return made;
}

function dress(select, index) {
  const name = select.getAttribute("aria-label");
  const label = node("span", { className: "label" });
  const menu = node("div", { className: "choices", role: "listbox", ariaLabel: name, popover: "auto" });
  const button = node("button", { type: "button", className: "pick", ariaHasPopup: "listbox", ariaExpanded: "false" }, label);
  button.insertAdjacentHTML("beforeend", CHEVRON);
  button.popoverTargetElement = menu;
  const segments = node("div", { className: "segments", role: "radiogroup", ariaLabel: name });

  // Why it cannot be changed stands beside it in the settings.
  const note = select.parentElement.querySelector("small");
  if (note) {
    note.id ||= `pick-note-${index}`;
    for (const shown of [button, segments]) shown.setAttribute("aria-describedby", note.id);
  }

  const choose = (chosen) => {
    if (chosen === select.value) return;
    select.value = chosen;
    select.dispatchEvent(new Event("change", { bubbles: true }));
  };

  // Shows the value and whether it can be changed.
  const show = () => {
    const text = select.selectedOptions[0]?.text ?? "";
    label.textContent = text;
    button.ariaLabel = `${name}: ${text}`;
    button.disabled = select.disabled;
    for (const input of segments.querySelectorAll("input")) {
      input.checked = input.value === select.value;
      input.disabled = select.disabled;
    }
  };

  // Takes the options up anew.
  const draw = () => {
    const isFew = "segments" in select.dataset && select.options.length <= FEW;
    button.hidden = isFew;
    segments.hidden = !isFew;
    segments.replaceChildren(...(isFew ? [...select.options] : []).map((option) => {
      const input = node("input", { type: "radio", name: `pick-${index}`, value: option.value });
      input.addEventListener("change", () => choose(option.value));
      return node("label", {}, input, node("span", { textContent: option.text }));
    }));
    show();
  };

  menu.addEventListener("beforetoggle", (event) => {
    if (event.newState !== "open") return;
    menu.replaceChildren(...[...select.options].map((option) => {
      const entry = node("button", { type: "button", role: "option", ariaSelected: String(option.selected) },
        node("span", { className: "label", textContent: option.text }));
      if (option.selected) entry.insertAdjacentHTML("beforeend", TICK);
      entry.addEventListener("click", () => {
        menu.hidePopover();
        button.focus();
        choose(option.value);
      });
      return entry;
    }));
    // Below the button, or above it where there is more room.
    const at = button.getBoundingClientRect();
    const [above, below] = [at.top - 8, innerHeight - at.bottom - 8];
    const isBelow = below >= Math.min(above, 240);
    Object.assign(menu.style, {
      minWidth: `${at.width}px`,
      maxHeight: `${isBelow ? below : above}px`,
      right: `${document.documentElement.clientWidth - at.right}px`,
      top: isBelow ? `${at.bottom + 4}px` : "auto",
      bottom: isBelow ? "auto" : `${innerHeight - at.top + 4}px`,
    });
  });
  menu.addEventListener("toggle", (event) => {
    const isOpen = event.newState === "open";
    button.ariaExpanded = String(isOpen);
    if (isOpen) (menu.querySelector('[aria-selected="true"]') ?? menu.firstElementChild)?.focus();
  });
  // The arrows move, a letter goes to the next entry that begins with it, and Tab leaves the menu;
  // Escape closes it by itself.
  menu.addEventListener("keydown", (event) => {
    const entries = [...menu.children];
    const at = entries.indexOf(document.activeElement);
    let to = { ArrowDown: at + 1, ArrowUp: at - 1, Home: 0, End: -1 }[event.key];
    if (event.key === "Tab") {
      menu.hidePopover();
      button.focus();
      return;
    }
    if (to === undefined && /^\S$/.test(event.key) && !event.ctrlKey && !event.metaKey && !event.altKey) {
      const begins = (entry) => entry.textContent.toLowerCase().startsWith(event.key.toLowerCase());
      const next = [...entries.slice(at + 1), ...entries.slice(0, at + 1)].find(begins);
      if (next) to = entries.indexOf(next);
    }
    if (to === undefined) return;
    event.preventDefault();
    entries.at(to % entries.length).focus();
  });
  button.addEventListener("keydown", (event) => {
    if (event.key !== "ArrowDown" && event.key !== "ArrowUp") return;
    event.preventDefault();
    menu.showPopover();
  });

  // A script that sets the value tells no one, so the property itself does.
  Object.defineProperty(select, "value", {
    get: () => value.get.call(select),
    set: (chosen) => {
      value.set.call(select, chosen);
      show();
    },
  });
  new MutationObserver((changes) => (changes.some((c) => c.type === "childList") ? draw() : show()))
    .observe(select, { childList: true, attributeFilter: ["disabled"] });
  select.hidden = true;
  select.after(button, segments, menu);
  draw();
}

document.querySelectorAll("select").forEach(dress);
