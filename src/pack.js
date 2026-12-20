// Pack rectangles onto print plates (MaxRects, best short side fit, 90° rotation allowed).

/**
 * items: [{ id, w, d, ... }]  (one entry per physical object)
 * Returns { plates: [{ items: [{ ...item, x, y, rot }] }], oversize: [item] }
 * x,y are the lower-left corner of the item's (possibly rotated) footprint,
 * measured from the plate's front-left corner.
 */
export function packPlates(items, { bedW, bedD, margin = 5, spacing = 4 }) {
  const W = bedW - 2 * margin + spacing;
  const D = bedD - 2 * margin + spacing;
  const oversize = [];
  const todo = [];
  for (const it of items) {
    const fits = (it.w <= bedW - 2 * margin && it.d <= bedD - 2 * margin) || (it.d <= bedW - 2 * margin && it.w <= bedD - 2 * margin);
    if (fits) todo.push(it);
    else oversize.push(it);
  }
  // Big first packs better.
  todo.sort((a, b) => b.w * b.d - a.w * a.d || Math.max(b.w, b.d) - Math.max(a.w, a.d));

  const plates = [];
  for (const it of todo) {
    let placed = false;
    for (const p of plates) {
      if (place(p, it, spacing)) {
        placed = true;
        break;
      }
    }
    if (!placed) {
      const p = { free: [{ x: 0, y: 0, w: W, h: D }], items: [] };
      plates.push(p);
      if (!place(p, it, spacing)) oversize.push(it); // should not happen
    }
  }
  // Centre each plate's layout on the bed.
  for (const p of plates) {
    const maxX = Math.max(...p.items.map((it) => it.x + it.fw));
    const maxY = Math.max(...p.items.map((it) => it.y + it.fd));
    const dx = (bedW - maxX) / 2;
    const dy = (bedD - maxY) / 2;
    for (const it of p.items) {
      it.x += dx;
      it.y += dy;
    }
    delete p.free;
  }
  return { plates, oversize };
}

function place(plate, it, spacing) {
  let best = null;
  for (const rot of [0, 1]) {
    const w = (rot ? it.d : it.w) + spacing;
    const h = (rot ? it.w : it.d) + spacing;
    for (const f of plate.free) {
      if (w <= f.w + 1e-9 && h <= f.h + 1e-9) {
        const shortSide = Math.min(f.w - w, f.h - h);
        const longSide = Math.max(f.w - w, f.h - h);
        // Prefer front-left positions for tie-breaks so plates look tidy.
        const score = [shortSide, longSide, f.y, f.x];
        if (!best || lexLess(score, best.score)) best = { score, x: f.x, y: f.y, w, h, rot };
      }
    }
  }
  if (!best) return false;
  const rect = { x: best.x, y: best.y, w: best.w, h: best.h };
  splitFree(plate, rect);
  plate.items.push({ ...it, x: best.x, y: best.y, rot: best.rot, fw: best.w - spacing, fd: best.h - spacing });
  return true;
}

function lexLess(a, b) {
  for (let i = 0; i < a.length; i++) {
    if (a[i] < b[i] - 1e-9) return true;
    if (a[i] > b[i] + 1e-9) return false;
  }
  return false;
}

function splitFree(plate, r) {
  const next = [];
  for (const f of plate.free) {
    if (r.x >= f.x + f.w || r.x + r.w <= f.x || r.y >= f.y + f.h || r.y + r.h <= f.y) {
      next.push(f);
      continue;
    }
    if (r.x > f.x) next.push({ x: f.x, y: f.y, w: r.x - f.x, h: f.h });
    if (r.x + r.w < f.x + f.w) next.push({ x: r.x + r.w, y: f.y, w: f.x + f.w - (r.x + r.w), h: f.h });
    if (r.y > f.y) next.push({ x: f.x, y: f.y, w: f.w, h: r.y - f.y });
    if (r.y + r.h < f.y + f.h) next.push({ x: f.x, y: r.y + r.h, w: f.w, h: f.y + f.h - (r.y + r.h) });
  }
  // Remove rects contained in others.
  plate.free = next.filter(
    (a, i) => !next.some((b, j) => i !== j && a.x >= b.x && a.y >= b.y && a.x + a.w <= b.x + b.w && a.y + a.h <= b.y + b.h && (i > j || a.w !== b.w || a.h !== b.h || a.x !== b.x || a.y !== b.y)),
  );
}
