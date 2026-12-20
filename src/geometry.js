// Solid geometry for Gridfinity baseplates and bins, built with manifold-3d.
// All dimensions in mm. Z is up, origin at the front-left-bottom corner of each object.

import { GRID } from './layout.js';

// --- Gridfinity profile constants -----------------------------------------

// Baseplate pocket profile: [z, inset from the cell edge]. Pocket corner radius
// at the top is 4mm and shrinks with the inset.
export const BP_HEIGHT = 4.65;
const BP_RADIUS = 4;
const BP_PROFILE = [
  [0, 2.85],
  [0.7, 2.15],
  [2.5, 2.15],
  [4.65, 0],
];

// Bin foot profile, relative to a 41.5mm cell.
const BIN_CLEAR = 0.25; // per side
const BIN_RADIUS = 3.75;
const FOOT_HEIGHT = 4.75;
const FOOT_PROFILE = [
  [0, 2.95],
  [0.8, 2.15],
  [2.6, 2.15],
  [4.75, 0],
];
export const HEIGHT_UNIT = 7;
const WALL = 1.2;
const FLOOR_Z = 5.75; // top of the bin's internal floor
const LIP_TOP = 3.75; // lip height above the nominal bin height (spec 4.4, trimmed so the top edge is ~0.4mm wide, not a knife edge)
const MAGNET_D = 6.5;
const MAGNET_H = 2.4;
const MAGNET_OFFSET = 13; // from cell centre

const SEG = 8; // segments per rounded corner

// --- 2D helpers -----------------------------------------------------------

/**
 * Rounded rectangle polygon, CCW. radii: number or [fl, fr, br, bl].
 * x0,y0 = lower-left corner.
 */
export function roundedRect(x0, y0, w, h, radii) {
  const r = Array.isArray(radii) ? radii : [radii, radii, radii, radii];
  const lim = Math.min(w, h) / 2;
  const rr = r.map((v) => Math.max(0, Math.min(v, lim)));
  const pts = [];
  const corner = (cx, cy, rad, a0) => {
    if (rad <= 1e-6) {
      pts.push([cx, cy]);
      return;
    }
    // (cx,cy) is the sharp corner; arc centre is inset by rad
    const ox = cx + (a0 === 90 || a0 === 180 ? rad : -rad);
    const oy = cy + (a0 === 180 || a0 === 270 ? rad : -rad);
    for (let i = 0; i <= SEG; i++) {
      const a = ((a0 + (90 * i) / SEG) * Math.PI) / 180;
      pts.push([ox + rad * Math.cos(a), oy + rad * Math.sin(a)]);
    }
  };
  // fl (start angle 180), fr (270), br (0), bl (90)
  corner(x0, y0, rr[0], 180);
  corner(x0 + w, y0, rr[1], 270);
  corner(x0 + w, y0 + h, rr[2], 0);
  corner(x0, y0 + h, rr[3], 90);
  return pts;
}

/** Rounded rect for a region inset by `inset` from (x0,y0,w,h) with base radius r0. */
function insetRect(x0, y0, w, h, r0, inset) {
  const r = Math.max(0.2, r0 - inset);
  return roundedRect(x0 + inset, y0 + inset, w - 2 * inset, h - 2 * inset, r);
}

/**
 * Stack of convex frustums between successive [z, inset] layers of a rounded rect.
 * Returns an array of Manifolds (caller unions them).
 */
function profileStack(M, x0, y0, w, h, r0, layers) {
  const parts = [];
  for (let i = 0; i < layers.length - 1; i++) {
    const [z0, i0] = layers[i];
    const [z1, i1] = layers[i + 1];
    if (z1 - z0 < 1e-6) continue;
    const pts = [
      ...insetRect(x0, y0, w, h, r0, i0).map(([x, y]) => [x, y, z0]),
      ...insetRect(x0, y0, w, h, r0, i1).map(([x, y]) => [x, y, z1]),
    ];
    parts.push(M.hull(pts));
  }
  return parts;
}

function prism(wasm, pts, z0, z1) {
  const { CrossSection } = wasm;
  return new CrossSection([pts]).extrude(z1 - z0).translate([0, 0, z0]);
}

// --- Baseplate --------------------------------------------------------------

/**
 * One baseplate piece.
 * piece: { cols:[{type,size}], rows:[{type,size}], corners:{fl,fr,br,bl}, w, d }
 * opts: { bottom: solid floor thickness under the pockets (0 = open frame) }
 */
export function buildBaseplatePiece(wasm, piece, opts = {}) {
  const { Manifold } = wasm;
  const bottom = opts.bottom || 0;
  const height = BP_HEIGHT + bottom;
  const { w, d, corners } = piece;

  const radii = ['fl', 'fr', 'br', 'bl'].map((k) => (corners[k] ? BP_RADIUS : 0));
  const block = prism(wasm, roundedRect(0, 0, w, d, radii), 0, height);

  // Build each distinct pocket shape once, then translate copies.
  const cache = new Map();
  const pocketFor = (w, h) => {
    const k = `${w}x${h}`;
    if (!cache.has(k)) {
      // Extend the profile a little past the bottom and the top so the
      // boolean has no coplanar faces.
      const layers = BP_PROFILE.map(([z, i]) => [z + bottom, i]);
      layers.unshift([bottom > 0 ? bottom : -1, BP_PROFILE[0][1]]);
      layers.push([height + 1, -1]);
      cache.set(k, Manifold.union(profileStack(Manifold, 0, 0, w, h, BP_RADIUS, layers)));
    }
    return cache.get(k);
  };

  const pockets = [];
  let y = 0;
  for (const row of piece.rows) {
    let x = 0;
    for (const col of piece.cols) {
      if (row.type !== 'pad' && col.type !== 'pad') pockets.push(pocketFor(col.size, row.size).translate([x, y, 0]));
      x += col.size;
    }
    y += row.size;
  }
  if (!pockets.length) return block;
  return Manifold.difference([block, ...pockets]);
}

// --- Bins -------------------------------------------------------------------

/**
 * bin: { ux, uy, uz, lip, magnets, divX, divY }
 */
export function buildBin(wasm, bin) {
  const { Manifold } = wasm;
  const W = bin.ux * GRID - 2 * BIN_CLEAR;
  const D = bin.uy * GRID - 2 * BIN_CLEAR;
  const H = Math.max(1, bin.uz) * HEIGHT_UNIT;
  const lip = !!bin.lip;
  const top = lip ? H + LIP_TOP : H;
  const cell = GRID - 2 * BIN_CLEAR;

  const solids = [];
  // Feet, one per grid cell.
  for (let i = 0; i < bin.ux; i++) {
    for (let j = 0; j < bin.uy; j++) {
      solids.push(...profileStack(Manifold, i * GRID, j * GRID, cell, cell, BIN_RADIUS, FOOT_PROFILE));
    }
  }
  // Body
  solids.push(prism(wasm, roundedRect(0, 0, W, D, BIN_RADIUS), FOOT_HEIGHT, top));
  let body = Manifold.union(solids);

  // Cavity
  const floor = Math.min(FLOOR_Z, H - 1);
  const cav = [];
  if (lip) {
    // Inner wall, 45° support up to the lip, then the lip profile (mirrors the baseplate profile).
    const lipLayers = [
      [H - 0.25, 2.6],
      [H + 0.45, 1.9],
      [H + 2.25, 1.9],
      [H + 5.4, -1.25],
    ];
    const supportStart = H - 0.25 - (2.6 - WALL);
    const layers = [[Math.min(floor - 1, supportStart), WALL], [supportStart, WALL], ...lipLayers];
    cav.push(...profileStack(Manifold, 0, 0, W, D, BIN_RADIUS, layers));
  } else {
    cav.push(prism(wasm, insetRect(0, 0, W, D, BIN_RADIUS, WALL), floor - 1, top + 1));
  }
  let cavity = Manifold.union(cav).intersect(Manifold.cube([W + 10, D + 10, top + 10]).translate([-5, -5, floor]));

  // Dividers are removed from the cavity so they join the walls and floor.
  const divs = [];
  const t = WALL;
  const divTop = H;
  for (let k = 1; k < (bin.divX || 1); k++) {
    const x = (W * k) / bin.divX;
    divs.push(Manifold.cube([t, D, divTop - floor + 1]).translate([x - t / 2, 0, floor - 1]));
  }
  for (let k = 1; k < (bin.divY || 1); k++) {
    const y = (D * k) / bin.divY;
    divs.push(Manifold.cube([W, t, divTop - floor + 1]).translate([0, y - t / 2, floor - 1]));
  }
  if (divs.length) cavity = cavity.subtract(Manifold.union(divs));
  body = body.subtract(cavity);

  if (bin.magnets) {
    const holes = [];
    for (let i = 0; i < bin.ux; i++) {
      for (let j = 0; j < bin.uy; j++) {
        const cx = i * GRID + cell / 2;
        const cy = j * GRID + cell / 2;
        for (const [sx, sy] of [[-1, -1], [1, -1], [1, 1], [-1, 1]]) {
          holes.push(
            Manifold.cylinder(MAGNET_H + 1, MAGNET_D / 2, MAGNET_D / 2, 32).translate([cx + sx * MAGNET_OFFSET, cy + sy * MAGNET_OFFSET, -1]),
          );
        }
      }
    }
    body = body.subtract(Manifold.union(holes));
  }
  return body;
}

export function binKey(bin) {
  return `bin|${bin.ux}|${bin.uy}|${bin.uz}|${bin.lip ? 1 : 0}|${bin.magnets ? 1 : 0}|${bin.divX || 1}|${bin.divY || 1}`;
}

/** Convert a Manifold to plain arrays { positions: Float32Array, indices: Uint32Array }. */
export function toMesh(manifold) {
  const m = manifold.getMesh();
  const np = m.numProp;
  const nv = m.vertProperties.length / np;
  const positions = new Float32Array(nv * 3);
  for (let i = 0; i < nv; i++) {
    positions[i * 3] = m.vertProperties[i * np];
    positions[i * 3 + 1] = m.vertProperties[i * np + 1];
    positions[i * 3 + 2] = m.vertProperties[i * np + 2];
  }
  return { positions, indices: new Uint32Array(m.triVerts) };
}
