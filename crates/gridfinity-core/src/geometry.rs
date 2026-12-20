//! Solid geometry for Gridfinity baseplates and bins, built with Manifold.
//! All dimensions in mm. Z is up; each object's origin is its front-left-bottom corner.

use crate::layout::{Piece, GRID};
use manifold3d::{CrossSection, Manifold};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;

// --- Gridfinity profile constants ------------------------------------------

/// Height of the baseplate profile.
pub const BP_HEIGHT: f64 = 4.65;
const BP_RADIUS: f64 = 4.0;
/// Baseplate pocket profile: (z, inset from the cell edge).
const BP_PROFILE: [(f64, f64); 4] = [(0.0, 2.85), (0.7, 2.15), (2.5, 2.15), (4.65, 0.0)];

const BIN_CLEAR: f64 = 0.25; // per side
const BIN_RADIUS: f64 = 3.75;
const FOOT_HEIGHT: f64 = 4.75;
/// Bin foot profile, relative to a 41.5mm cell.
const FOOT_PROFILE: [(f64, f64); 4] = [(0.0, 2.95), (0.8, 2.15), (2.6, 2.15), (4.75, 0.0)];
pub const HEIGHT_UNIT: f64 = 7.0;
const WALL: f64 = 1.2;
const FLOOR_Z: f64 = 5.75;
/// Lip height above the nominal bin height. The spec's 4.4mm is trimmed so the
/// top edge is ~0.4mm wide rather than a knife edge.
pub const LIP_TOP: f64 = 3.75;
const MAGNET_D: f64 = 6.5;
const MAGNET_H: f64 = 2.4;
const MAGNET_OFFSET: f64 = 13.0; // from the cell centre
const SEG: usize = 8; // segments per rounded corner

// --- 2D helpers --------------------------------------------------------------

/// Rounded rectangle polygon, counter-clockwise. `radii`: front-left, front-right,
/// back-right, back-left.
pub fn rounded_rect(x0: f64, y0: f64, w: f64, h: f64, radii: [f64; 4]) -> Vec<[f64; 2]> {
    let lim = w.min(h) / 2.0;
    let r = radii.map(|v| v.clamp(0.0, lim));
    let mut pts = Vec::with_capacity(4 * (SEG + 1));
    // (sharp corner, radius, start angle in degrees, arc-centre offset sign)
    let corners = [
        (x0, y0, r[0], 180.0, (1.0, 1.0)),
        (x0 + w, y0, r[1], 270.0, (-1.0, 1.0)),
        (x0 + w, y0 + h, r[2], 0.0, (-1.0, -1.0)),
        (x0, y0 + h, r[3], 90.0, (1.0, -1.0)),
    ];
    for (cx, cy, rad, a0, (sx, sy)) in corners {
        if rad <= 1e-6 {
            pts.push([cx, cy]);
            continue;
        }
        let (ox, oy) = (cx + sx * rad, cy + sy * rad);
        for i in 0..=SEG {
            let a = (a0 + 90.0 * i as f64 / SEG as f64).to_radians();
            pts.push([ox + rad * a.cos(), oy + rad * a.sin()]);
        }
    }
    pts
}

fn inset_rect(x0: f64, y0: f64, w: f64, h: f64, r0: f64, inset: f64) -> Vec<[f64; 2]> {
    let r = (r0 - inset).max(0.2);
    rounded_rect(x0 + inset, y0 + inset, w - 2.0 * inset, h - 2.0 * inset, [r; 4])
}

/// Convex frustums between successive (z, inset) layers of a rounded rectangle.
fn profile_stack(x0: f64, y0: f64, w: f64, h: f64, r0: f64, layers: &[(f64, f64)]) -> Vec<Manifold> {
    layers
        .windows(2)
        .filter(|l| l[1].0 - l[0].0 > 1e-6)
        .map(|l| {
            let (z0, i0) = l[0];
            let (z1, i1) = l[1];
            let mut pts: Vec<[f64; 3]> = inset_rect(x0, y0, w, h, r0, i0).iter().map(|p| [p[0], p[1], z0]).collect();
            pts.extend(inset_rect(x0, y0, w, h, r0, i1).iter().map(|p| [p[0], p[1], z1]));
            Manifold::hull_pts(&pts)
        })
        .collect()
}

fn prism(pts: &[[f64; 2]], z0: f64, z1: f64) -> Manifold {
    Manifold::extrude(&CrossSection::from_simple_polygon(pts), z1 - z0).translate(0.0, 0.0, z0)
}

// --- Baseplate -----------------------------------------------------------------

/// One baseplate piece. `bottom` is a solid floor under the pockets (0 = open frame).
pub fn build_baseplate_piece(piece: &Piece, bottom: f64) -> Manifold {
    let height = BP_HEIGHT + bottom;
    let radii = piece.corners.as_array().map(|c| if c { BP_RADIUS } else { 0.0 });
    let block = prism(&rounded_rect(0.0, 0.0, piece.w, piece.d, radii), 0.0, height);

    // Build each distinct pocket shape once, then translate copies.
    let mut cache: HashMap<(u64, u64), Manifold> = HashMap::new();
    let mut pocket_for = |w: f64, h: f64| {
        cache
            .entry((w.to_bits(), h.to_bits()))
            .or_insert_with(|| {
                // Extend past the bottom and top so the boolean has no coplanar faces.
                let mut layers = vec![(if bottom > 0.0 { bottom } else { -1.0 }, BP_PROFILE[0].1)];
                layers.extend(BP_PROFILE.iter().map(|&(z, i)| (z + bottom, i)));
                layers.push((height + 1.0, -1.0));
                Manifold::batch_union(&profile_stack(0.0, 0.0, w, h, BP_RADIUS, &layers))
            })
            .clone()
    };

    let mut parts = vec![block];
    let mut y = 0.0;
    for row in &piece.rows {
        let mut x = 0.0;
        for col in &piece.cols {
            if !row.is_pad() && !col.is_pad() {
                parts.push(pocket_for(col.size, row.size).translate(x, y, 0.0));
            }
            x += col.size;
        }
        y += row.size;
    }
    if parts.len() == 1 {
        return parts.pop().unwrap();
    }
    Manifold::batch_difference(&parts)
}

// --- Bins ------------------------------------------------------------------------

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct BinSpec {
    /// Width, depth in grid units; height in 7mm units.
    pub ux: u32,
    pub uy: u32,
    pub uz: u32,
    /// Compartments across and deep.
    pub div_x: u32,
    pub div_y: u32,
    pub lip: bool,
    pub magnets: bool,
}

impl BinSpec {
    pub fn footprint(&self) -> (f64, f64) {
        (self.ux as f64 * GRID - 2.0 * BIN_CLEAR, self.uy as f64 * GRID - 2.0 * BIN_CLEAR)
    }

    pub fn height(&self) -> f64 {
        self.uz.max(1) as f64 * HEIGHT_UNIT + if self.lip { LIP_TOP } else { 0.0 }
    }

    pub fn name(&self) -> String {
        let split = if self.div_x > 1 || self.div_y > 1 { format!(" {}×{} split", self.div_x.max(1), self.div_y.max(1)) } else { String::new() };
        format!("Bin {}×{}×{}{}", self.ux, self.uy, self.uz, split)
    }

    pub fn key(&self) -> String {
        format!("bin|{}|{}|{}|{}|{}|{}|{}", self.ux, self.uy, self.uz, self.lip as u8, self.magnets as u8, self.div_x, self.div_y)
    }
}

pub fn build_bin(bin: &BinSpec) -> Manifold {
    let (w, d) = bin.footprint();
    let h = bin.uz.max(1) as f64 * HEIGHT_UNIT;
    let top = if bin.lip { h + LIP_TOP } else { h };
    let cell = GRID - 2.0 * BIN_CLEAR;

    let mut solids = Vec::new();
    for i in 0..bin.ux {
        for j in 0..bin.uy {
            solids.extend(profile_stack(i as f64 * GRID, j as f64 * GRID, cell, cell, BIN_RADIUS, &FOOT_PROFILE));
        }
    }
    solids.push(prism(&rounded_rect(0.0, 0.0, w, d, [BIN_RADIUS; 4]), FOOT_HEIGHT, top));
    let body = Manifold::batch_union(&solids);

    // Cavity
    let floor = FLOOR_Z.min(h - 1.0);
    let cav_parts = if bin.lip {
        // Inner wall, a 45° support up to the lip, then the lip profile (which
        // mirrors the baseplate profile so bins stack).
        let support_start = h - 0.25 - (2.6 - WALL);
        let layers = [
            ((floor - 1.0).min(support_start), WALL),
            (support_start, WALL),
            (h - 0.25, 2.6),
            (h + 0.45, 1.9),
            (h + 2.25, 1.9),
            (h + 5.4, -1.25),
        ];
        profile_stack(0.0, 0.0, w, d, BIN_RADIUS, &layers)
    } else {
        vec![prism(&inset_rect(0.0, 0.0, w, d, BIN_RADIUS, WALL), floor - 1.0, top + 1.0)]
    };
    let mut cavity = Manifold::batch_union(&cav_parts)
        .intersection(&Manifold::cube(w + 10.0, d + 10.0, top + 10.0, false).translate(-5.0, -5.0, floor));

    // Dividers are cut out of the cavity so they join the walls and floor.
    let mut divs = Vec::new();
    let t = WALL;
    let div_h = h - floor + 1.0;
    for k in 1..bin.div_x.max(1) {
        let x = w * k as f64 / bin.div_x as f64;
        divs.push(Manifold::cube(t, d, div_h, false).translate(x - t / 2.0, 0.0, floor - 1.0));
    }
    for k in 1..bin.div_y.max(1) {
        let y = d * k as f64 / bin.div_y as f64;
        divs.push(Manifold::cube(w, t, div_h, false).translate(0.0, y - t / 2.0, floor - 1.0));
    }
    if !divs.is_empty() {
        cavity = cavity.difference(&Manifold::batch_union(&divs));
    }
    let mut parts = vec![body, cavity];

    if bin.magnets {
        for i in 0..bin.ux {
            for j in 0..bin.uy {
                let cx = i as f64 * GRID + cell / 2.0;
                let cy = j as f64 * GRID + cell / 2.0;
                for (sx, sy) in [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)] {
                    parts.push(
                        Manifold::cylinder(MAGNET_H + 1.0, MAGNET_D / 2.0, MAGNET_D / 2.0, 32, false)
                            .translate(cx + sx * MAGNET_OFFSET, cy + sy * MAGNET_OFFSET, -1.0),
                    );
                }
            }
        }
    }
    Manifold::batch_difference(&parts)
}

// --- Mesh output ---------------------------------------------------------------

/// Indexed triangle mesh.
#[derive(Clone, Debug, Default)]
pub struct Mesh {
    pub positions: Vec<[f32; 3]>,
    pub triangles: Vec<[u32; 3]>,
}

impl Mesh {
    pub fn from_manifold(m: &Manifold) -> Self {
        let (verts, num_prop, tris) = m.to_mesh_f32();
        let positions = verts.chunks_exact(num_prop).map(|v| [v[0], v[1], v[2]]).collect();
        let triangles = tris.chunks_exact(3).map(|t| [t[0], t[1], t[2]]).collect();
        Mesh { positions, triangles }
    }

    /// Every directed edge appears exactly once and has a matching opposite edge.
    pub fn is_watertight(&self) -> bool {
        let mut edges: HashMap<(u32, u32), u32> = HashMap::new();
        for t in &self.triangles {
            for (a, b) in [(t[0], t[1]), (t[1], t[2]), (t[2], t[0])] {
                *edges.entry((a, b)).or_default() += 1;
            }
        }
        edges.iter().all(|(&(a, b), &n)| n == 1 && edges.get(&(b, a)) == Some(&1))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::layout::{compute_layout, Align, LayoutInput};

    fn layout(w: f64, d: f64, half: bool) -> crate::layout::Layout {
        compute_layout(&LayoutInput {
            drawer_w: w,
            drawer_d: d,
            tolerance: 1.0,
            units_x: None,
            units_y: None,
            align_x: Align::Center,
            align_y: Align::Start,
            half_cells: half,
            min_pad: 3.0,
            bed_w: 256.0,
            bed_d: 256.0,
            bed_margin: 5.0,
        })
    }

    #[test]
    fn baseplate_pieces_are_valid() {
        for p in &layout(300.0, 200.0, true).pieces {
            let m = build_baseplate_piece(p, 0.0);
            m.status().unwrap();
            assert_eq!(m.genus() as usize, p.cell_count(), "one through-hole per cell");
            let bb = m.bounding_box().unwrap();
            assert!((bb.max()[0] - bb.min()[0] - p.w).abs() < 1e-3);
            assert!((bb.max()[1] - bb.min()[1] - p.d).abs() < 1e-3);
            assert!((bb.max()[2] - BP_HEIGHT).abs() < 1e-3);
            assert!(Mesh::from_manifold(&m).is_watertight());
        }
    }

    #[test]
    fn solid_floor_baseplate_has_no_holes() {
        let l = layout(100.0, 100.0, false);
        let m = build_baseplate_piece(&l.pieces[0], 2.0);
        assert_eq!(m.genus(), 0);
        assert!((m.bounding_box().unwrap().max()[2] - 6.65).abs() < 1e-3);
    }

    #[test]
    fn bins_are_valid_and_sized() {
        let specs = [
            BinSpec { ux: 1, uy: 1, uz: 1, div_x: 1, div_y: 1, lip: true, magnets: false },
            BinSpec { ux: 2, uy: 3, uz: 6, div_x: 2, div_y: 3, lip: true, magnets: true },
            BinSpec { ux: 1, uy: 2, uz: 3, div_x: 1, div_y: 1, lip: false, magnets: false },
        ];
        for b in specs {
            let m = build_bin(&b);
            m.status().unwrap();
            assert_eq!(m.decompose().len(), 1, "{:?} is one piece", b);
            let bb = m.bounding_box().unwrap();
            let (w, d) = b.footprint();
            assert!(bb.min()[0].abs() < 1e-3 && bb.min()[1].abs() < 1e-3 && bb.min()[2].abs() < 1e-3);
            assert!((bb.max()[0] - w).abs() < 1e-3 && (bb.max()[1] - d).abs() < 1e-3);
            assert!((bb.max()[2] - b.height()).abs() < 1e-3);
            assert!(Mesh::from_manifold(&m).is_watertight());
        }
    }
}
