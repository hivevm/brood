// components/shared/reveal.ts
function reveal(list, item) {
  if (!item)
    return;
  const padding = parseFloat(getComputedStyle(list).paddingTop);
  const top = item.offsetTop - padding, bottom = item.offsetTop + item.offsetHeight + padding;
  if (top < list.scrollTop)
    list.scrollTop = top;
  else if (bottom > list.scrollTop + list.clientHeight)
    list.scrollTop = bottom - list.clientHeight;
}

export { reveal };
