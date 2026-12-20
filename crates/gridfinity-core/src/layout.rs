//! Grid fitting, padding and splitting the baseplate into printable pieces.
//! Pure maths, no geometry.

use serde::{Deserialize, Serialize};

/// Grid pitch in mm.
pub const GRID: f64 = 42.0;
/// Half-cell size in mm.
pub const HALF: f64 = GRID / 2.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum SegKind {
    Cell,
    Half,
    Pad,
}

/// One strip along an axis: a grid cell, a half cell or padding.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Seg {
    pub kind: SegKind,
    pub size: f64,
}

impl Seg {
    pub fn is_pad(&self) -> bool {
        self.kind == SegKind::Pad
    }
}

/// Where the grid sits along an axis; padding goes on the other side(s).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Align {
    Start,
    Center,
    End,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Axis {
    pub segs: Vec<Seg>,
    pub units: u32,
    pub half: bool,
    pub pad_start: f64,
    pub pad_end: f64,
    /// Total length of all segments.
    pub total: f64,
    /// Space left unfilled (padding thinner than the minimum).
    pub gap: f64,
}

fn round2(v: f64) -> f64 {
    (v * 100.0).round() / 100.0
}

/// Build the list of segments along one axis.
/// `units`: `None` = as many as fit.
pub fn axis_segments(length: f64, units: Option<u32>, half_cells: bool, align: Align, min_pad: f64) -> Axis {
    let max_units = (length / GRID).floor().max(0.0) as u32;
    let n = match units {
        Some(u) if u > 0 => u.min(max_units),
        _ => max_units,
    };
    let mut used = n as f64 * GRID;
    let mut half = false;
    if half_cells && length - used >= HALF {
        half = true;
        used += HALF;
    }
    let spare = (length - used).max(0.0);
    let (mut pad_start, mut pad_end) = match align {
        Align::Start => (0.0, spare),
        Align::End => (spare, 0.0),
        Align::Center => (spare / 2.0, spare / 2.0),
    };
    // Strips too thin to be worth printing are dropped (they just become a gap).
    if pad_start < min_pad {
        pad_start = 0.0;
    }
    if pad_end < min_pad {
        pad_end = 0.0;
    }

    let mut segs = Vec::new();
    if pad_start > 0.0 {
        segs.push(Seg { kind: SegKind::Pad, size: round2(pad_start) });
    }
    let mut cells: Vec<Seg> = (0..n).map(|_| Seg { kind: SegKind::Cell, size: GRID }).collect();
    if half {
        // The half cell sits on the padded side of the grid (far end when centred).
        let h = Seg { kind: SegKind::Half, size: HALF };
        if align == Align::End {
            cells.insert(0, h);
        } else {
            cells.push(h);
        }
    }
    segs.extend(cells);
    if pad_end > 0.0 {
        segs.push(Seg { kind: SegKind::Pad, size: round2(pad_end) });
    }
    let total: f64 = segs.iter().map(|s| s.size).sum();
    Axis {
        segs,
        units: n,
        half,
        pad_start: round2(pad_start),
        pad_end: round2(pad_end),
        total: round2(total),
        gap: round2(length - total),
    }
}

/// Split padding segments that are too large to print on their own.
fn split_large_pads(segs: &[Seg], max: f64) -> Vec<Seg> {
    let mut out = Vec::new();
    for s in segs {
        if s.is_pad() && s.size > max {
            let k = (s.size / max).ceil() as usize;
            for _ in 0..k {
                out.push(Seg { kind: SegKind::Pad, size: round2(s.size / k as f64) });
            }
        } else {
            out.push(*s);
        }
    }
    out
}

const EPS: f64 = 1e-9;

fn greedy_count(sizes: &[f64], limit: f64) -> Option<usize> {
    let mut count = 1;
    let mut acc = 0.0;
    for &s in sizes {
        if s > limit + EPS {
            return None;
        }
        if acc + s > limit + EPS {
            count += 1;
            acc = s;
        } else {
            acc += s;
        }
    }
    Some(count)
}

fn greedy_groups(segs: &[Seg], limit: f64) -> Vec<Vec<Seg>> {
    let mut groups: Vec<Vec<Seg>> = vec![vec![]];
    let mut acc = 0.0;
    for s in segs {
        if acc + s.size > limit + EPS && !groups.last().unwrap().is_empty() {
            groups.push(vec![]);
            acc = 0.0;
        }
        groups.last_mut().unwrap().push(*s);
        acc += s.size;
    }
    groups
}

#[derive(Debug, Clone, PartialEq)]
pub enum LayoutError {
    CellTooBig,
}

impl std::fmt::Display for LayoutError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            LayoutError::CellTooBig => write!(f, "A single grid cell is larger than the print bed"),
        }
    }
}

/// Partition contiguous segments into the fewest groups that each fit in `max`,
/// then balance them so pieces are as even as possible.
pub fn partition(segs_in: &[Seg], max: f64) -> Result<Vec<Vec<Seg>>, LayoutError> {
    let segs = split_large_pads(segs_in, max);
    if segs.is_empty() {
        return Ok(vec![]);
    }
    let sizes: Vec<f64> = segs.iter().map(|s| s.size).collect();
    let k = greedy_count(&sizes, max).ok_or(LayoutError::CellTooBig)?;
    // Smallest limit that still needs only k groups gives the most balanced split.
    let mut lo = sizes.iter().cloned().fold(0.0, f64::max);
    let mut hi = max;
    for _ in 0..40 {
        let mid = (lo + hi) / 2.0;
        if greedy_count(&sizes, mid).is_some_and(|c| c <= k) {
            hi = mid;
        } else {
            lo = mid;
        }
    }
    Ok(greedy_groups(&segs, hi))
}

/// Which outer corners of the whole baseplate a piece owns (and so rounds).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct Corners {
    pub front_left: bool,
    pub front_right: bool,
    pub back_right: bool,
    pub back_left: bool,
}

impl Corners {
    pub fn as_array(&self) -> [bool; 4] {
        [self.front_left, self.front_right, self.back_right, self.back_left]
    }
}

/// One printable baseplate piece. Coordinates: x = left→right, y = front→back,
/// origin at the baseplate's front-left corner.
#[derive(Clone, Debug, PartialEq)]
pub struct Piece {
    pub label: String,
    /// Column / row index of the piece in the piece grid.
    pub ci: usize,
    pub ri: usize,
    pub x: f64,
    pub y: f64,
    pub w: f64,
    pub d: f64,
    pub cols: Vec<Seg>,
    pub rows: Vec<Seg>,
    pub corners: Corners,
}

impl Piece {
    /// Identifies pieces with identical geometry.
    pub fn key(&self) -> String {
        let s = |a: &[Seg]| {
            a.iter()
                .map(|x| match x.kind {
                    SegKind::Pad => format!("p{}", x.size),
                    SegKind::Cell => "c".into(),
                    SegKind::Half => "h".into(),
                })
                .collect::<Vec<_>>()
                .join(",")
        };
        let c: String = self.corners.as_array().iter().map(|&b| if b { '1' } else { '0' }).collect();
        format!("bp|{}|{}|{}", s(&self.cols), s(&self.rows), c)
    }

    pub fn cell_count(&self) -> usize {
        self.cols.iter().filter(|s| !s.is_pad()).count() * self.rows.iter().filter(|s| !s.is_pad()).count()
    }
}

#[derive(Clone, Debug)]
pub struct LayoutInput {
    pub drawer_w: f64,
    pub drawer_d: f64,
    pub tolerance: f64,
    pub units_x: Option<u32>,
    pub units_y: Option<u32>,
    pub align_x: Align,
    pub align_y: Align,
    pub half_cells: bool,
    pub min_pad: f64,
    pub bed_w: f64,
    pub bed_d: f64,
    pub bed_margin: f64,
}

#[derive(Clone, Debug)]
pub struct Layout {
    pub ax: Axis,
    pub ay: Axis,
    pub col_groups: Vec<Vec<Seg>>,
    pub row_groups: Vec<Vec<Seg>>,
    pub pieces: Vec<Piece>,
    pub warnings: Vec<String>,
    pub width: f64,
    pub depth: f64,
}

pub fn compute_layout(p: &LayoutInput) -> Layout {
    let bed_w = p.bed_w - 2.0 * p.bed_margin;
    let bed_d = p.bed_d - 2.0 * p.bed_margin;
    let ax = axis_segments(p.drawer_w - p.tolerance, p.units_x, p.half_cells, p.align_x, p.min_pad);
    let ay = axis_segments(p.drawer_d - p.tolerance, p.units_y, p.half_cells, p.align_y, p.min_pad);
    let mut warnings = Vec::new();
    if ax.units == 0 || ay.units == 0 {
        warnings.push("The drawer is smaller than one grid unit.".to_string());
    }
    let (width, depth) = (ax.total, ay.total);
    let empty = |ax: Axis, ay: Axis, warnings: Vec<String>| Layout {
        ax,
        ay,
        col_groups: vec![],
        row_groups: vec![],
        pieces: vec![],
        warnings,
        width,
        depth,
    };
    if ax.segs.is_empty() || ay.segs.is_empty() {
        return empty(ax, ay, warnings);
    }
    let (col_groups, row_groups) = match (partition(&ax.segs, bed_w), partition(&ay.segs, bed_d)) {
        (Ok(c), Ok(r)) => (c, r),
        (Err(e), _) | (_, Err(e)) => {
            warnings.push(e.to_string());
            return empty(ax, ay, warnings);
        }
    };

    let mut pieces = Vec::new();
    let mut y = 0.0;
    for (ri, rows) in row_groups.iter().enumerate() {
        let d: f64 = rows.iter().map(|s| s.size).sum();
        let mut x = 0.0;
        for (ci, cols) in col_groups.iter().enumerate() {
            let w: f64 = cols.iter().map(|s| s.size).sum();
            let last_c = ci == col_groups.len() - 1;
            let last_r = ri == row_groups.len() - 1;
            let corners = Corners {
                front_left: ci == 0 && ri == 0,
                front_right: last_c && ri == 0,
                back_right: last_c && last_r,
                back_left: ci == 0 && last_r,
            };
            pieces.push(Piece {
                label: format!("{}{}", (b'A' + (ri % 26) as u8) as char, ci + 1),
                ci,
                ri,
                x: round2(x),
                y: round2(y),
                w: round2(w),
                d: round2(d),
                cols: cols.clone(),
                rows: rows.clone(),
                corners,
            });
            x += w;
        }
        y += d;
    }
    Layout { ax, ay, col_groups, row_groups, pieces, warnings, width, depth }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn input() -> LayoutInput {
        LayoutInput {
            drawer_w: 500.0,
            drawer_d: 400.0,
            tolerance: 1.0,
            units_x: None,
            units_y: None,
            align_x: Align::Start,
            align_y: Align::Start,
            half_cells: false,
            min_pad: 3.0,
            bed_w: 256.0,
            bed_d: 256.0,
            bed_margin: 5.0,
        }
    }

    #[test]
    fn fits_max_units_and_pads_rest() {
        let a = axis_segments(499.0, None, false, Align::Start, 3.0);
        assert_eq!(a.units, 11);
        assert!((a.pad_end - 37.0).abs() < 1e-9);
        assert!((a.total - 499.0).abs() < 1e-9);
    }

    #[test]
    fn centres_padding() {
        let a = axis_segments(100.0, None, false, Align::Center, 0.0);
        assert!((a.pad_start - 8.0).abs() < 1e-9 && (a.pad_end - 8.0).abs() < 1e-9);
    }

    #[test]
    fn adds_half_cell() {
        let a = axis_segments(110.0, None, true, Align::Start, 0.0);
        let kinds: Vec<_> = a.segs.iter().map(|s| s.kind).collect();
        assert_eq!(kinds, vec![SegKind::Cell, SegKind::Cell, SegKind::Half, SegKind::Pad]);
    }

    #[test]
    fn drops_thin_padding() {
        let a = axis_segments(86.0, None, false, Align::Start, 3.0);
        assert_eq!(a.pad_end, 0.0);
        assert!((a.gap - 2.0).abs() < 1e-9);
    }

    #[test]
    fn unit_override() {
        let a = axis_segments(400.0, Some(3), false, Align::Start, 0.0);
        assert_eq!(a.units, 3);
        assert!((a.pad_end - (400.0 - 126.0)).abs() < 1e-9);
    }

    #[test]
    fn partition_balances() {
        let segs = vec![Seg { kind: SegKind::Cell, size: GRID }; 11];
        let g = partition(&segs, 246.0).unwrap();
        // 6 × 42 = 252 > 246, so 3 pieces of 4, 4 and 3 cells.
        let mut lens: Vec<_> = g.iter().map(|x| x.len()).collect();
        lens.sort();
        assert_eq!(lens, vec![3, 4, 4]);
    }

    #[test]
    fn partition_splits_wide_padding() {
        let segs = vec![Seg { kind: SegKind::Cell, size: GRID }, Seg { kind: SegKind::Pad, size: 400.0 }];
        let g = partition(&segs, 246.0).unwrap();
        for grp in &g {
            assert!(grp.iter().map(|s| s.size).sum::<f64>() <= 246.0 + 1e-6);
        }
        let total: f64 = g.iter().flatten().map(|s| s.size).sum();
        assert!((total - 442.0).abs() < 0.05);
    }

    #[test]
    fn pieces_tile_and_fit() {
        for w in [200.0, 333.0, 500.0, 777.0] {
            for half in [false, true] {
                let l = compute_layout(&LayoutInput { drawer_w: w, half_cells: half, align_x: Align::Center, ..input() });
                let area: f64 = l.pieces.iter().map(|p| p.w * p.d).sum();
                assert!((area - l.width * l.depth).abs() < 1.0, "area mismatch for {w}");
                for p in &l.pieces {
                    assert!(p.w <= 246.0 + 1e-6 && p.d <= 246.0 + 1e-6);
                }
            }
        }
    }

    #[test]
    fn rounds_only_outer_corners() {
        let l = compute_layout(&input());
        let a1 = l.pieces.iter().find(|p| p.label == "A1").unwrap();
        assert_eq!(a1.corners.as_array(), [true, false, false, false]);
    }
}
