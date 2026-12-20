// Pure layout maths: no geometry here, so it is easy to test.

export const GRID = 42; // mm per grid unit
export const HALF = GRID / 2;

export const PRINTERS = {
  'bambu-x1': { name: 'Bambu X1 / P1 / A1 (256 × 256)', w: 256, d: 256 },
  'bambu-a1mini': { name: 'Bambu A1 mini (180 × 180)', w: 180, d: 180 },
  'bambu-h2d': { name: 'Bambu H2D (350 × 320)', w: 350, d: 320 },
  custom: { name: 'Custom', w: 256, d: 256 },
};

/**
 * Build the list of segments along one axis.
 * A segment is { type: 'cell' | 'half' | 'pad', size }.
 *
 * align: 'start' | 'center' | 'end' — where the grid sits; padding goes to the other side(s).
 */
export function axisSegments({ length, units, halfCells, align, minPad }) {
  const maxUnits = Math.max(0, Math.floor(length / GRID));
  const n = units == null || units === '' || units <= 0 ? maxUnits : Math.min(Math.floor(units), maxUnits);
  let used = n * GRID;
  let half = false;
  if (halfCells && length - used >= HALF) {
    half = true;
    used += HALF;
  }
  const spare = Math.max(0, length - used);

  let padStart = 0;
  let padEnd = 0;
  if (align === 'start') padEnd = spare;
  else if (align === 'end') padStart = spare;
  else {
    padStart = spare / 2;
    padEnd = spare / 2;
  }
  // Strips too thin to be worth printing are dropped (they just become a gap).
  if (padStart < minPad) padStart = 0;
  if (padEnd < minPad) padEnd = 0;

  const segs = [];
  if (padStart > 0) segs.push({ type: 'pad', size: round2(padStart) });
  // Half cell sits on the padded side of the grid (or the far end when centred).
  const cells = Array.from({ length: n }, () => ({ type: 'cell', size: GRID }));
  if (half) {
    if (align === 'end') cells.unshift({ type: 'half', size: HALF });
    else cells.push({ type: 'half', size: HALF });
  }
  segs.push(...cells);
  if (padEnd > 0) segs.push({ type: 'pad', size: round2(padEnd) });

  const total = segs.reduce((a, s) => a + s.size, 0);
  return { segs, units: n, half, padStart: round2(padStart), padEnd: round2(padEnd), total: round2(total), gap: round2(length - total) };
}

function round2(v) {
  return Math.round(v * 100) / 100;
}

/** Split pad segments that are too large to print on their own. */
function splitLargePads(segs, max) {
  const out = [];
  for (const s of segs) {
    if (s.type === 'pad' && s.size > max) {
      const k = Math.ceil(s.size / max);
      for (let i = 0; i < k; i++) out.push({ type: 'pad', size: round2(s.size / k) });
    } else out.push(s);
  }
  return out;
}

function greedyCount(sizes, limit) {
  let count = 1;
  let acc = 0;
  for (const s of sizes) {
    if (s > limit + 1e-9) return Infinity;
    if (acc + s > limit + 1e-9) {
      count++;
      acc = s;
    } else acc += s;
  }
  return count;
}

function greedyGroups(segs, limit) {
  const groups = [[]];
  let acc = 0;
  for (const s of segs) {
    if (acc + s.size > limit + 1e-9 && groups[groups.length - 1].length) {
      groups.push([]);
      acc = 0;
    }
    groups[groups.length - 1].push(s);
    acc += s.size;
  }
  return groups;
}

/**
 * Partition contiguous segments into the fewest groups that each fit in `max`,
 * then balance them so pieces are as even as possible.
 */
export function partition(segsIn, max) {
  const segs = splitLargePads(segsIn, max);
  if (!segs.length) return [];
  const sizes = segs.map((s) => s.size);
  const k = greedyCount(sizes, max);
  if (!isFinite(k)) throw new Error('A single grid cell is larger than the print bed');
  // Smallest limit that still needs only k groups → most balanced split.
  let lo = Math.max(...sizes);
  let hi = max;
  for (let i = 0; i < 40; i++) {
    const mid = (lo + hi) / 2;
    if (greedyCount(sizes, mid) <= k) hi = mid;
    else lo = mid;
  }
  return greedyGroups(segs, hi);
}

/**
 * Compute the whole baseplate layout.
 * Coordinates: x = left→right (width), y = front→back (depth). Origin at front-left
 * corner of the baseplate.
 */
export function computeLayout(p) {
  const bedW = p.bedW - 2 * p.bedMargin;
  const bedD = p.bedD - 2 * p.bedMargin;
  const usableW = p.drawerW - p.tolerance;
  const usableD = p.drawerD - p.tolerance;

  const ax = axisSegments({ length: usableW, units: p.unitsX, halfCells: p.halfCells, align: p.alignX, minPad: p.minPad });
  const ay = axisSegments({ length: usableD, units: p.unitsY, halfCells: p.halfCells, align: p.alignY, minPad: p.minPad });

  const warnings = [];
  if (ax.units === 0 || ay.units === 0) warnings.push('Drawer is smaller than one grid unit.');
  if (!ax.segs.length || !ay.segs.length) return { ax, ay, pieces: [], colGroups: [], rowGroups: [], warnings, width: 0, depth: 0 };

  let colGroups;
  let rowGroups;
  try {
    colGroups = partition(ax.segs, bedW);
    rowGroups = partition(ay.segs, bedD);
  } catch (e) {
    warnings.push(e.message);
    return { ax, ay, pieces: [], colGroups: [], rowGroups: [], warnings, width: ax.total, depth: ay.total };
  }

  const pieces = [];
  let y = 0;
  rowGroups.forEach((rows, ri) => {
    let x = 0;
    const d = rows.reduce((a, s) => a + s.size, 0);
    colGroups.forEach((cols, ci) => {
      const w = cols.reduce((a, s) => a + s.size, 0);
      const corners = {
        // front-left, front-right, back-right, back-left
        fl: ci === 0 && ri === 0,
        fr: ci === colGroups.length - 1 && ri === 0,
        br: ci === colGroups.length - 1 && ri === rowGroups.length - 1,
        bl: ci === 0 && ri === rowGroups.length - 1,
      };
      const label = String.fromCharCode(65 + ri) + (ci + 1);
      pieces.push({
        label,
        ci,
        ri,
        x: round2(x),
        y: round2(y),
        w: round2(w),
        d: round2(d),
        cols,
        rows,
        corners,
        key: pieceKey(cols, rows, corners),
      });
      x += w;
    });
    y += d;
  });

  return { ax, ay, colGroups, rowGroups, pieces, warnings, width: ax.total, depth: ay.total };
}

export function pieceKey(cols, rows, corners) {
  const s = (a) => a.map((x) => (x.type === 'pad' ? 'p' + x.size : x.type[0])).join(',');
  const c = ['fl', 'fr', 'br', 'bl'].map((k) => (corners[k] ? 1 : 0)).join('');
  return `bp|${s(cols)}|${s(rows)}|${c}`;
}

/** Outer footprint of a bin in mm. */
export function binFootprint(bin) {
  return { w: bin.ux * GRID - 0.5, d: bin.uy * GRID - 0.5 };
}
