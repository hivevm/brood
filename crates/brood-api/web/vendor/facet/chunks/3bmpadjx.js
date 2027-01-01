import {
  b
} from "./qe1tmd43.js";

// components/shared/pickers/option-list/view.ts
function optionList({ options, visible, active, isSelected, select, prefix = "option-" }) {
  const groups = visible.map((i) => options[i].group).filter((g, i, all) => i === 0 || g !== all[i - 1]);
  const item = (option, index) => b`<div part="option" id="${prefix}${index}" role="option" class=${index === active ? "active" : ""}
    aria-selected=${isSelected(index)} aria-disabled=${option.disabled} @click=${() => select(index)}><span part="text">${option.label}</span></div>`;
  let at = 0;
  return b`${groups.map((group) => {
    const items = [];
    while (at < visible.length && options[visible[at]].group === group)
      items.push(item(options[visible[at]], visible[at++]));
    return group ? b`<div role="group" aria-label=${group}><div part="group" aria-hidden="true">${group}</div>${items}</div>` : items;
  })}`;
}

export { optionList };
