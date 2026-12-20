import { describe, it, expect, beforeAll } from 'vitest';
import Module from 'manifold-3d';
import { buildBaseplatePiece, buildBin, toMesh } from '../src/geometry.js';
import { computeLayout } from '../src/layout.js';

let wasm;
beforeAll(async () => {
  wasm = await Module();
  wasm.setup();
});

function watertight(mesh) {
  const edges = new Map();
  const t = mesh.indices;
  for (let i = 0; i < t.length; i += 3) {
    for (const [a, b] of [[t[i], t[i + 1]], [t[i + 1], t[i + 2]], [t[i + 2], t[i]]]) {
      const k = `${a},${b}`;
      edges.set(k, (edges.get(k) || 0) + 1);
    }
  }
  for (const [k, n] of edges) {
    const [a, b] = k.split(',');
    if (n !== 1 || edges.get(`${b},${a}`) !== 1) return false;
  }
  return true;
}

describe('geometry', () => {
  it('builds valid baseplate pieces with one hole per cell', () => {
    const L = computeLayout({ drawerW: 300, drawerD: 200, tolerance: 1, bedW: 256, bedD: 256, bedMargin: 5, alignX: 'center', alignY: 'start', halfCells: true, minPad: 3 });
    for (const p of L.pieces) {
      const m = buildBaseplatePiece(wasm, p);
      expect(m.status()).toBe('NoError');
      const cells = p.cols.filter((c) => c.type !== 'pad').length * p.rows.filter((r) => r.type !== 'pad').length;
      expect(m.genus()).toBe(cells);
      const bb = m.boundingBox();
      expect(bb.max[0] - bb.min[0]).toBeCloseTo(p.w, 3);
      expect(bb.max[1] - bb.min[1]).toBeCloseTo(p.d, 3);
      expect(bb.max[2]).toBeCloseTo(4.65, 3);
      expect(watertight(toMesh(m))).toBe(true);
    }
  });

  it('builds a solid-floor baseplate with no through holes', () => {
    const L = computeLayout({ drawerW: 100, drawerD: 100, tolerance: 0, bedW: 256, bedD: 256, bedMargin: 5, alignX: 'start', alignY: 'start', halfCells: false, minPad: 3 });
    const m = buildBaseplatePiece(wasm, L.pieces[0], { bottom: 2 });
    expect(m.genus()).toBe(0);
    expect(m.boundingBox().max[2]).toBeCloseTo(6.65, 3);
  });

  it('builds bins of the right size', () => {
    for (const bin of [
      { ux: 1, uy: 1, uz: 1, lip: true },
      { ux: 2, uy: 3, uz: 6, lip: true, magnets: true, divX: 2, divY: 3 },
      { ux: 1, uy: 2, uz: 3, lip: false },
    ]) {
      const m = buildBin(wasm, bin);
      expect(m.status()).toBe('NoError');
      expect(m.decompose().length).toBe(1);
      const bb = m.boundingBox();
      expect(bb.max[0]).toBeCloseTo(42 * bin.ux - 0.5, 3);
      expect(bb.max[1]).toBeCloseTo(42 * bin.uy - 0.5, 3);
      expect(bb.max[2]).toBeCloseTo(7 * bin.uz + (bin.lip ? 3.75 : 0), 3);
      expect(watertight(toMesh(m))).toBe(true);
    }
  });
});
