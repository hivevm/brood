// components/shared/options.ts
var readOptions = (host, selector = "option") => [...host.querySelectorAll(selector)].map((o) => {
  const group = o.closest("optgroup");
  return { value: o.value, label: o.label, group: group?.label ?? "", disabled: o.disabled || !!group?.disabled };
});
function observeOptions(host, changed) {
  const observer = new MutationObserver(changed);
  observer.observe(host, { childList: true, subtree: true, characterData: true, attributeFilter: ["value", "label", "disabled"] });
  return observer;
}

export { readOptions, observeOptions };
