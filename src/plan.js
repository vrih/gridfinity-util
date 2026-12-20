// Turns user settings into a full plan: baseplate pieces, bins and print plates.
import { computeLayout, binFootprint } from './layout.js';
import { binKey } from './geometry.js';
import { packPlates } from './pack.js';

export const DEFAULTS = {
  drawerW: 500,
  drawerD: 400,
  tolerance: 1,
  unitsX: '',
  unitsY: '',
  alignX: 'start',
  alignY: 'start',
  halfCells: false,
  minPad: 3,
  bpStyle: '0',
  includeBaseplate: true,
  printer: 'bambu-x1',
  bedW: 256,
  bedD: 256,
  bedMargin: 5,
  separatePlates: true,
  bins: [
    { ux: 1, uy: 1, uz: 3, divX: 1, divY: 1, lip: true, magnets: false, qty: 4 },
    { ux: 2, uy: 1, uz: 3, divX: 2, divY: 1, lip: true, magnets: false, qty: 2 },
  ],
};

export function binName(b) {
  const split = (b.divX || 1) > 1 || (b.divY || 1) > 1 ? ` ${b.divX || 1}×${b.divY || 1} split` : '';
  return `Bin ${b.ux}×${b.uy}×${b.uz}${split}`;
}

export function makePlan(s) {
  const num = (v) => (v === '' || v == null ? null : Number(v));
  const layout = computeLayout({
    drawerW: Number(s.drawerW),
    drawerD: Number(s.drawerD),
    tolerance: Number(s.tolerance) || 0,
    unitsX: num(s.unitsX),
    unitsY: num(s.unitsY),
    alignX: s.alignX,
    alignY: s.alignY,
    halfCells: !!s.halfCells,
    minPad: Number(s.minPad) || 0,
    bedW: Number(s.bedW),
    bedD: Number(s.bedD),
    bedMargin: Number(s.bedMargin) || 0,
  });
  const bottom = Number(s.bpStyle) || 0;
  const warnings = [...layout.warnings];

  // Distinct objects (one mesh each) and the physical items that use them.
  const objects = new Map();
  const bpItems = [];
  if (s.includeBaseplate) {
    for (const p of layout.pieces) {
      const key = `${p.key}|b${bottom}`;
      if (!objects.has(key)) objects.set(key, { key, kind: 'baseplate', name: `Baseplate ${p.label}`, w: p.w, d: p.d, piece: p, bottom });
      bpItems.push({ key, w: p.w, d: p.d, label: p.label, kind: 'baseplate' });
    }
  }
  const binItems = [];
  for (const b of s.bins) {
    const bin = { ux: clampInt(b.ux, 1, 20), uy: clampInt(b.uy, 1, 20), uz: clampInt(b.uz, 1, 30), divX: clampInt(b.divX, 1, 20), divY: clampInt(b.divY, 1, 20), lip: !!b.lip, magnets: !!b.magnets };
    const qty = clampInt(b.qty, 0, 200);
    if (!qty) continue;
    const key = binKey(bin);
    const fp = binFootprint(bin);
    if (!objects.has(key)) objects.set(key, { key, kind: 'bin', name: binName(bin), w: fp.w, d: fp.d, bin });
    for (let i = 0; i < qty; i++) binItems.push({ key, w: fp.w, d: fp.d, label: binName(bin), kind: 'bin' });
  }

  const packOpts = { bedW: Number(s.bedW), bedD: Number(s.bedD), margin: Number(s.bedMargin) || 0, spacing: 4 };
  let plates = [];
  const oversize = [];
  const groups = s.separatePlates ? [bpItems, binItems] : [[...bpItems, ...binItems]];
  for (const g of groups) {
    if (!g.length) continue;
    const r = packPlates(g, packOpts);
    plates.push(...r.plates);
    oversize.push(...r.oversize);
  }
  for (const o of oversize) warnings.push(`${o.label} (${o.w.toFixed(1)} × ${o.d.toFixed(1)} mm) is too big for the print bed and was left out.`);
  plates = plates.map((p, i) => ({ ...p, index: i + 1, name: plateName(p, i + 1) }));

  return { layout, objects, plates, warnings, bottom, bed: { w: Number(s.bedW), d: Number(s.bedD) } };
}

function plateName(p, i) {
  const kinds = new Set(p.items.map((it) => it.kind));
  const what = kinds.size === 2 ? 'mixed' : kinds.has('baseplate') ? 'baseplate' : 'bins';
  return `Plate ${i} – ${what}`;
}

function clampInt(v, lo, hi) {
  const n = Math.round(Number(v));
  if (!isFinite(n)) return lo;
  return Math.max(lo, Math.min(hi, n));
}
