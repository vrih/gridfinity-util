//! Turns user settings into a full plan: baseplate pieces, bins and print plates.

use crate::geometry::{build_baseplate_piece, build_bin, BinSpec, Mesh};
use crate::layout::{compute_layout, Align, Layout, LayoutInput, Piece};
use crate::pack::{pack_plates, PackItem, PackOptions, Placed};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Printer {
    BambuX1,
    BambuA1Mini,
    BambuH2D,
    Custom,
}

impl Printer {
    pub const ALL: [Printer; 4] = [Printer::BambuX1, Printer::BambuA1Mini, Printer::BambuH2D, Printer::Custom];

    pub fn name(&self) -> &'static str {
        match self {
            Printer::BambuX1 => "Bambu X1 / P1 / A1 (256 × 256)",
            Printer::BambuA1Mini => "Bambu A1 mini (180 × 180)",
            Printer::BambuH2D => "Bambu H2D (350 × 320)",
            Printer::Custom => "Custom",
        }
    }

    pub fn bed(&self) -> Option<(f64, f64)> {
        match self {
            Printer::BambuX1 => Some((256.0, 256.0)),
            Printer::BambuA1Mini => Some((180.0, 180.0)),
            Printer::BambuH2D => Some((350.0, 320.0)),
            Printer::Custom => None,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct BinEntry {
    pub spec: BinSpec,
    pub qty: u32,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    pub drawer_w: f64,
    pub drawer_d: f64,
    pub tolerance: f64,
    /// 0 = as many as fit.
    pub units_x: u32,
    pub units_y: u32,
    pub align_x: Align,
    pub align_y: Align,
    pub half_cells: bool,
    pub min_pad: f64,
    /// Solid floor under the baseplate pockets, mm (0 = open frame).
    pub bp_floor: f64,
    pub include_baseplate: bool,
    pub printer: Printer,
    pub bed_w: f64,
    pub bed_d: f64,
    pub bed_margin: f64,
    pub separate_plates: bool,
    pub bins: Vec<BinEntry>,
}

impl Default for Settings {
    fn default() -> Self {
        let bin = |ux, div_x, qty| BinEntry { spec: BinSpec { ux, uy: 1, uz: 3, div_x, div_y: 1, lip: true, magnets: false }, qty };
        Settings {
            drawer_w: 500.0,
            drawer_d: 400.0,
            tolerance: 1.0,
            units_x: 0,
            units_y: 0,
            align_x: Align::Start,
            align_y: Align::Start,
            half_cells: false,
            min_pad: 3.0,
            bp_floor: 0.0,
            include_baseplate: true,
            printer: Printer::BambuX1,
            bed_w: 256.0,
            bed_d: 256.0,
            bed_margin: 5.0,
            separate_plates: true,
            bins: vec![bin(1, 1, 4), bin(2, 2, 2)],
        }
    }
}

impl Settings {
    pub fn bed(&self) -> (f64, f64) {
        self.printer.bed().unwrap_or((self.bed_w, self.bed_d))
    }
}

#[derive(Clone, Debug, PartialEq)]
pub enum ObjectKind {
    Baseplate { piece: Piece, floor: f64 },
    Bin(BinSpec),
}

/// A distinct object (one mesh).
#[derive(Clone, Debug, PartialEq)]
pub struct ObjectDef {
    pub key: String,
    pub name: String,
    pub w: f64,
    pub d: f64,
    pub kind: ObjectKind,
}

impl ObjectDef {
    pub fn is_bin(&self) -> bool {
        matches!(self.kind, ObjectKind::Bin(_))
    }

    /// Build the solid and return its mesh. Slow-ish (tens to hundreds of ms).
    pub fn build_mesh(&self) -> Mesh {
        let m = match &self.kind {
            ObjectKind::Baseplate { piece, floor } => build_baseplate_piece(piece, *floor),
            ObjectKind::Bin(b) => build_bin(b),
        };
        Mesh::from_manifold(&m)
    }
}

/// A reference from a plate to an object.
#[derive(Clone, Debug, PartialEq)]
pub struct ItemRef {
    pub key: String,
    /// Piece label ("A1") or bin name.
    pub label: String,
    pub is_bin: bool,
}

#[derive(Clone, Debug)]
pub struct Plate {
    pub name: String,
    pub items: Vec<Placed<ItemRef>>,
}

#[derive(Clone, Debug)]
pub struct Plan {
    pub layout: Layout,
    pub objects: BTreeMap<String, ObjectDef>,
    pub plates: Vec<Plate>,
    pub warnings: Vec<String>,
    pub bed: (f64, f64),
    /// Where the baseplate sits inside the drawer (front-left offset).
    pub offset: (f64, f64),
}

pub fn make_plan(s: &Settings) -> Plan {
    let (bed_w, bed_d) = s.bed();
    let opt = |u: u32| if u == 0 { None } else { Some(u) };
    let layout = compute_layout(&LayoutInput {
        drawer_w: s.drawer_w,
        drawer_d: s.drawer_d,
        tolerance: s.tolerance.max(0.0),
        units_x: opt(s.units_x),
        units_y: opt(s.units_y),
        align_x: s.align_x,
        align_y: s.align_y,
        half_cells: s.half_cells,
        min_pad: s.min_pad.max(0.0),
        bed_w,
        bed_d,
        bed_margin: s.bed_margin.max(0.0),
    });
    let mut warnings = layout.warnings.clone();
    let mut objects = BTreeMap::new();

    let mut bp_items = Vec::new();
    if s.include_baseplate {
        for p in &layout.pieces {
            let key = format!("{}|f{}", p.key(), s.bp_floor);
            objects.entry(key.clone()).or_insert_with(|| ObjectDef {
                key: key.clone(),
                name: format!("Baseplate {}", p.label),
                w: p.w,
                d: p.d,
                kind: ObjectKind::Baseplate { piece: p.clone(), floor: s.bp_floor },
            });
            bp_items.push(PackItem { w: p.w, d: p.d, data: ItemRef { key, label: p.label.clone(), is_bin: false } });
        }
    }
    let mut bin_items = Vec::new();
    for e in &s.bins {
        let b = BinSpec {
            ux: e.spec.ux.clamp(1, 20),
            uy: e.spec.uy.clamp(1, 20),
            uz: e.spec.uz.clamp(1, 30),
            div_x: e.spec.div_x.clamp(1, 20),
            div_y: e.spec.div_y.clamp(1, 20),
            ..e.spec
        };
        if e.qty == 0 {
            continue;
        }
        let key = b.key();
        let (w, d) = b.footprint();
        objects.entry(key.clone()).or_insert_with(|| ObjectDef { key: key.clone(), name: b.name(), w, d, kind: ObjectKind::Bin(b) });
        for _ in 0..e.qty.min(500) {
            bin_items.push(PackItem { w, d, data: ItemRef { key: key.clone(), label: b.name(), is_bin: true } });
        }
    }

    let opts = PackOptions { bed_w, bed_d, margin: s.bed_margin.max(0.0), spacing: 4.0 };
    let groups = if s.separate_plates { vec![bp_items, bin_items] } else { vec![[bp_items, bin_items].concat()] };
    let mut plates = Vec::new();
    for g in groups {
        if g.is_empty() {
            continue;
        }
        let (packed, oversize) = pack_plates(g, opts);
        for o in oversize {
            warnings.push(format!("{} ({:.1} × {:.1} mm) is too big for the print bed and was left out.", o.data.label, o.w, o.d));
        }
        for p in packed {
            let n = plates.len() + 1;
            let bins = p.items.iter().filter(|i| i.data.is_bin).count();
            let what = if bins == 0 { "baseplate" } else if bins == p.items.len() { "bins" } else { "mixed" };
            plates.push(Plate { name: format!("Plate {n} – {what}"), items: p.items });
        }
    }

    let tol = s.tolerance.max(0.0);
    let off = |a: Align, gap: f64| {
        tol / 2.0
            + match a {
                Align::Start => 0.0,
                Align::End => gap,
                Align::Center => gap / 2.0,
            }
    };
    let offset = (off(s.align_x, layout.ax.gap), off(s.align_y, layout.ay.gap));
    Plan { layout, objects, plates, warnings, bed: (bed_w, bed_d), offset }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_plan() {
        let p = make_plan(&Settings::default());
        assert_eq!(p.layout.pieces.len(), 6);
        assert_eq!(p.plates.len(), 7, "6 baseplate plates + 1 bin plate");
        assert!(p.warnings.is_empty());
    }

    #[test]
    fn oversize_bin_warns() {
        let mut s = Settings::default();
        s.bins = vec![BinEntry { spec: BinSpec { ux: 7, uy: 1, uz: 3, div_x: 1, div_y: 1, lip: true, magnets: false }, qty: 1 }];
        let p = make_plan(&s);
        assert_eq!(p.warnings.len(), 1);
    }
}
