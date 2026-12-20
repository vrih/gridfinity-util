import { describe, it, expect } from 'vitest';
import { axisSegments, partition, computeLayout, GRID } from '../src/layout.js';
import { packPlates } from '../src/pack.js';

const base = { drawerW: 500, drawerD: 400, tolerance: 1, bedW: 256, bedD: 256, bedMargin: 5, alignX: 'start', alignY: 'start', halfCells: false, minPad: 3 };
const sum = (a) => a.reduce((s, x) => s + x.size, 0);

describe('axisSegments', () => {
  it('fits as many units as possible and pads the rest', () => {
    const a = axisSegments({ length: 499, halfCells: false, align: 'start', minPad: 3 });
    expect(a.units).toBe(11);
    expect(a.padEnd).toBeCloseTo(37);
    expect(a.total).toBeCloseTo(499);
  });
  it('centres padding', () => {
    const a = axisSegments({ length: 100, halfCells: false, align: 'center', minPad: 0 });
    expect(a.padStart).toBeCloseTo(8);
    expect(a.padEnd).toBeCloseTo(8);
  });
  it('adds a half cell when there is room', () => {
    const a = axisSegments({ length: 110, halfCells: true, align: 'start', minPad: 0 });
    expect(a.half).toBe(true);
    expect(a.segs.map((s) => s.type)).toEqual(['cell', 'cell', 'half', 'pad']);
  });
  it('drops padding thinner than the minimum', () => {
    const a = axisSegments({ length: 86, halfCells: false, align: 'start', minPad: 3 });
    expect(a.padEnd).toBe(0);
    expect(a.gap).toBeCloseTo(2);
  });
  it('respects a unit override', () => {
    const a = axisSegments({ length: 400, units: 3, halfCells: false, align: 'start', minPad: 0 });
    expect(a.units).toBe(3);
    expect(a.padEnd).toBeCloseTo(400 - 3 * GRID);
  });
});

describe('partition', () => {
  it('uses the fewest pieces and balances them', () => {
    const segs = Array.from({ length: 11 }, () => ({ type: 'cell', size: 42 }));
    const g = partition(segs, 246);
    expect(g.length).toBe(3); // 6 × 42 = 252 > 246
    expect(g.map((x) => x.length).sort()).toEqual([3, 4, 4]);
  });
  it('splits padding that is too wide for the bed', () => {
    const g = partition([{ type: 'cell', size: 42 }, { type: 'pad', size: 400 }], 246);
    for (const grp of g) expect(sum(grp)).toBeLessThanOrEqual(246);
    expect(g.flat().reduce((s, x) => s + x.size, 0)).toBeCloseTo(442);
  });
});

describe('computeLayout', () => {
  it('produces pieces that fit the bed and tile the baseplate', () => {
    for (const drawerW of [200, 333, 500, 777]) {
      for (const halfCells of [false, true]) {
        const L = computeLayout({ ...base, drawerW, halfCells, alignX: 'center' });
        const area = L.pieces.reduce((s, p) => s + p.w * p.d, 0);
        expect(area).toBeCloseTo(L.width * L.depth, 0);
        for (const p of L.pieces) {
          expect(p.w).toBeLessThanOrEqual(246 + 1e-6);
          expect(p.d).toBeLessThanOrEqual(246 + 1e-6);
        }
      }
    }
  });
  it('rounds only the outer corners', () => {
    const L = computeLayout(base);
    const a1 = L.pieces.find((p) => p.label === 'A1');
    expect(a1.corners).toEqual({ fl: true, fr: false, br: false, bl: false });
  });
});

describe('packPlates', () => {
  it('packs without overlap and inside the bed', () => {
    const items = Array.from({ length: 30 }, (_, i) => ({ key: 'k' + i, w: 41.5 * (1 + (i % 3)), d: 41.5 * (1 + (i % 2)) }));
    const { plates, oversize } = packPlates(items, { bedW: 256, bedD: 256, margin: 5, spacing: 4 });
    expect(oversize).toEqual([]);
    expect(plates.reduce((s, p) => s + p.items.length, 0)).toBe(30);
    for (const p of plates) {
      for (const a of p.items) {
        expect(a.x).toBeGreaterThanOrEqual(5 - 1e-6);
        expect(a.y).toBeGreaterThanOrEqual(5 - 1e-6);
        expect(a.x + a.fw).toBeLessThanOrEqual(251 + 1e-6);
        expect(a.y + a.fd).toBeLessThanOrEqual(251 + 1e-6);
        for (const b of p.items) {
          if (a === b) continue;
          const overlap = a.x < b.x + b.fw && b.x < a.x + a.fw && a.y < b.y + b.fd && b.y < a.y + a.fd;
          expect(overlap).toBe(false);
        }
      }
    }
  });
  it('reports items too big for the bed', () => {
    const { oversize } = packPlates([{ w: 300, d: 40 }], { bedW: 256, bedD: 256 });
    expect(oversize.length).toBe(1);
  });
});
