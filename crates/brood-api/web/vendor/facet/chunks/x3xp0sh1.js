// components/shared/option.ts
function inOrder(options, values) {
  const on = new Set(values), known = options.map((o) => o.value);
  return [...new Set([...known.filter((v) => on.has(v)), ...[...on].filter((v) => !known.includes(v))])];
}
function toggled(options, values, value) {
  return inOrder(options, values.includes(value) ? values.filter((v) => v !== value) : [...values, value]);
}
var fold = (text) => text.normalize("NFD").replace(/\p{M}/gu, "").toLowerCase();
function matching(options, query) {
  const text = fold(query.trim());
  return options.flatMap((o, i) => fold(o.label).includes(text) ? [i] : []);
}

export { inOrder, toggled, fold, matching };
