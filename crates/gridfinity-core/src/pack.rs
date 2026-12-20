//! Pack rectangles onto print plates (MaxRects, best short side fit, 90° rotation allowed).

#[derive(Clone, Debug)]
pub struct PackItem<T> {
    pub w: f64,
    pub d: f64,
    pub data: T,
}

#[derive(Clone, Debug)]
pub struct Placed<T> {
    pub data: T,
    /// Lower-left corner of the (possibly rotated) footprint, from the plate's front-left corner.
    pub x: f64,
    pub y: f64,
    /// Rotated 90° counter-clockwise.
    pub rot: bool,
    /// Footprint size after rotation.
    pub fw: f64,
    pub fd: f64,
}

#[derive(Clone, Debug)]
pub struct PackedPlate<T> {
    pub items: Vec<Placed<T>>,
}

#[derive(Clone, Copy, Debug)]
pub struct PackOptions {
    pub bed_w: f64,
    pub bed_d: f64,
    pub margin: f64,
    pub spacing: f64,
}

#[derive(Clone, Copy, Debug)]
struct Rect {
    x: f64,
    y: f64,
    w: f64,
    h: f64,
}

const EPS: f64 = 1e-9;

struct Bin<T> {
    free: Vec<Rect>,
    items: Vec<Placed<T>>,
}

/// Returns the packed plates and the items too big for the bed.
pub fn pack_plates<T: Clone>(items: Vec<PackItem<T>>, o: PackOptions) -> (Vec<PackedPlate<T>>, Vec<PackItem<T>>) {
    let uw = o.bed_w - 2.0 * o.margin;
    let ud = o.bed_d - 2.0 * o.margin;
    let (mut todo, oversize): (Vec<_>, Vec<_>) =
        items.into_iter().partition(|it| (it.w <= uw && it.d <= ud) || (it.d <= uw && it.w <= ud));
    // Big first packs better.
    todo.sort_by(|a, b| {
        (b.w * b.d)
            .partial_cmp(&(a.w * a.d))
            .unwrap()
            .then(b.w.max(b.d).partial_cmp(&a.w.max(a.d)).unwrap())
    });

    let (fw, fd) = (uw + o.spacing, ud + o.spacing);
    let mut bins: Vec<Bin<T>> = Vec::new();
    for it in todo {
        if !bins.iter_mut().any(|b| place(b, &it, o.spacing)) {
            let mut b = Bin { free: vec![Rect { x: 0.0, y: 0.0, w: fw, h: fd }], items: vec![] };
            let ok = place(&mut b, &it, o.spacing);
            debug_assert!(ok);
            bins.push(b);
        }
    }

    // Centre each plate's layout on the bed.
    let plates = bins
        .into_iter()
        .map(|b| {
            let max_x = b.items.iter().map(|i| i.x + i.fw).fold(0.0, f64::max);
            let max_y = b.items.iter().map(|i| i.y + i.fd).fold(0.0, f64::max);
            let dx = (o.bed_w - max_x) / 2.0;
            let dy = (o.bed_d - max_y) / 2.0;
            PackedPlate {
                items: b.items.into_iter().map(|i| Placed { x: i.x + dx, y: i.y + dy, ..i }).collect(),
            }
        })
        .collect();
    (plates, oversize)
}

fn place<T: Clone>(bin: &mut Bin<T>, it: &PackItem<T>, spacing: f64) -> bool {
    let mut best: Option<([f64; 4], Rect, bool)> = None;
    for rot in [false, true] {
        let w = if rot { it.d } else { it.w } + spacing;
        let h = if rot { it.w } else { it.d } + spacing;
        for f in &bin.free {
            if w <= f.w + EPS && h <= f.h + EPS {
                let short = (f.w - w).min(f.h - h);
                let long = (f.w - w).max(f.h - h);
                let score = [short, long, f.y, f.x];
                if best.as_ref().is_none_or(|(s, _, _)| lex_less(&score, s)) {
                    best = Some((score, Rect { x: f.x, y: f.y, w, h }, rot));
                }
            }
        }
    }
    let Some((_, r, rot)) = best else { return false };
    split_free(&mut bin.free, r);
    bin.items.push(Placed { data: it.data.clone(), x: r.x, y: r.y, rot, fw: r.w - spacing, fd: r.h - spacing });
    true
}

fn lex_less(a: &[f64; 4], b: &[f64; 4]) -> bool {
    for i in 0..4 {
        if a[i] < b[i] - EPS {
            return true;
        }
        if a[i] > b[i] + EPS {
            return false;
        }
    }
    false
}

fn split_free(free: &mut Vec<Rect>, r: Rect) {
    let mut next = Vec::new();
    for f in free.iter() {
        if r.x >= f.x + f.w || r.x + r.w <= f.x || r.y >= f.y + f.h || r.y + r.h <= f.y {
            next.push(*f);
            continue;
        }
        if r.x > f.x {
            next.push(Rect { x: f.x, y: f.y, w: r.x - f.x, h: f.h });
        }
        if r.x + r.w < f.x + f.w {
            next.push(Rect { x: r.x + r.w, y: f.y, w: f.x + f.w - (r.x + r.w), h: f.h });
        }
        if r.y > f.y {
            next.push(Rect { x: f.x, y: f.y, w: f.w, h: r.y - f.y });
        }
        if r.y + r.h < f.y + f.h {
            next.push(Rect { x: f.x, y: r.y + r.h, w: f.w, h: f.y + f.h - (r.y + r.h) });
        }
    }
    // Drop rectangles contained in another (keep the first of identical ones).
    let contains = |b: &Rect, a: &Rect| a.x >= b.x && a.y >= b.y && a.x + a.w <= b.x + b.w && a.y + a.h <= b.y + b.h;
    let mut keep = Vec::new();
    for (i, a) in next.iter().enumerate() {
        let dominated = next.iter().enumerate().any(|(j, b)| {
            i != j && contains(b, a) && (i > j || !contains(a, b))
        });
        if !dominated {
            keep.push(*a);
        }
    }
    *free = keep;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn packs_without_overlap_inside_bed() {
        let items: Vec<_> = (0..30)
            .map(|i| PackItem { w: 41.5 * (1 + i % 3) as f64, d: 41.5 * (1 + i % 2) as f64, data: i })
            .collect();
        let o = PackOptions { bed_w: 256.0, bed_d: 256.0, margin: 5.0, spacing: 4.0 };
        let (plates, over) = pack_plates(items, o);
        assert!(over.is_empty());
        assert_eq!(plates.iter().map(|p| p.items.len()).sum::<usize>(), 30);
        for p in &plates {
            for a in &p.items {
                assert!(a.x >= 5.0 - 1e-6 && a.y >= 5.0 - 1e-6);
                assert!(a.x + a.fw <= 251.0 + 1e-6 && a.y + a.fd <= 251.0 + 1e-6);
                for b in &p.items {
                    if a.data == b.data {
                        continue;
                    }
                    let overlap = a.x < b.x + b.fw && b.x < a.x + a.fw && a.y < b.y + b.fd && b.y < a.y + a.fd;
                    assert!(!overlap);
                }
            }
        }
    }

    #[test]
    fn reports_oversize() {
        let o = PackOptions { bed_w: 256.0, bed_d: 256.0, margin: 5.0, spacing: 4.0 };
        let (_, over) = pack_plates(vec![PackItem { w: 300.0, d: 40.0, data: () }], o);
        assert_eq!(over.len(), 1);
    }
}
