// components/shared/outside.ts
function isOutside(e) {
  const box = e.currentTarget, r = box.getBoundingClientRect();
  return e.target === box && (e.clientX < r.left || e.clientX > r.right || e.clientY < r.top || e.clientY > r.bottom);
}

export { isOutside };
