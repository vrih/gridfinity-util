//! Minimal 3MF (core spec) writer. Bambu Studio, Orca, PrusaSlicer and Cura all import it.

use crate::geometry::Mesh;
use std::fmt::Write as _;
use std::io::Write;
use zip::write::SimpleFileOptions;

const CONTENT_TYPES: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types">
  <Default Extension="rels" ContentType="application/vnd.openxmlformats-package.relationships+xml"/>
  <Default Extension="model" ContentType="application/vnd.ms-package.3dmanufacturing-3dmodel+xml"/>
</Types>"#;

const RELS: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships">
  <Relationship Target="/3D/3dmodel.model" Id="rel0" Type="http://schemas.microsoft.com/3dmanufacturing/2013/01/3dmodel"/>
</Relationships>"#;

/// An object placed on the plate.
pub struct Item<'a> {
    pub name: &'a str,
    pub mesh: &'a Mesh,
    /// Identifies identical meshes so they are written once.
    pub key: &'a str,
    /// Lower-left corner of the footprint on the plate.
    pub x: f64,
    pub y: f64,
    /// Rotate 90° counter-clockwise; the footprint becomes depth × width.
    pub rot: bool,
    /// Unrotated depth of the object (needed to place it when rotated).
    pub depth: f64,
}

fn esc(s: &str) -> String {
    s.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;").replace('"', "&quot;")
}

fn num(v: f64) -> String {
    let s = format!("{v:.4}");
    let s = s.trim_end_matches('0').trim_end_matches('.');
    if s == "-0" { "0".into() } else { s.into() }
}

/// The 3D model XML for the given items.
pub fn model_xml(items: &[Item], title: &str) -> String {
    let mut out = String::new();
    let _ = write!(
        out,
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<model unit=\"millimeter\" xml:lang=\"en-US\" xmlns=\"http://schemas.microsoft.com/3dmanufacturing/core/2015/02\">\n<metadata name=\"Title\">{}</metadata>\n<metadata name=\"Application\">gridfinity-util</metadata>\n<resources>\n",
        esc(title)
    );
    // One object per distinct mesh; repeated pieces become build items
    // (instances) that point at the same object.
    let mut ids: Vec<(&str, usize)> = Vec::new();
    for it in items {
        if ids.iter().any(|(k, _)| *k == it.key) {
            continue;
        }
        let id = ids.len() + 1;
        ids.push((it.key, id));
        let _ = writeln!(out, "<object id=\"{id}\" type=\"model\" name=\"{}\"><mesh><vertices>", esc(it.name));
        for p in &it.mesh.positions {
            let _ = writeln!(out, "<vertex x=\"{}\" y=\"{}\" z=\"{}\"/>", num(p[0] as f64), num(p[1] as f64), num(p[2] as f64));
        }
        out.push_str("</vertices><triangles>\n");
        for t in &it.mesh.triangles {
            let _ = writeln!(out, "<triangle v1=\"{}\" v2=\"{}\" v3=\"{}\"/>", t[0], t[1], t[2]);
        }
        out.push_str("</triangles></mesh></object>\n");
    }
    out.push_str("</resources>\n<build>\n");
    for it in items {
        let id = ids.iter().find(|(k, _)| *k == it.key).unwrap().1;
        let _ = writeln!(out, "<item objectid=\"{id}\" transform=\"{}\"/>", item_transform(it, 0.0, 0.0));
    }
    out.push_str("</build>\n</model>\n");
    out
}

/// One print plate's worth of items, for [`write_project_3mf`].
pub struct PlateItems<'a> {
    pub name: &'a str,
    pub items: Vec<Item<'a>>,
}

/// Bambu Studio lays plates out in a grid with this many columns.
fn plate_columns(n: usize) -> usize {
    let v = (n as f32).sqrt();
    let r = v.round();
    (if v > r { r + 1.0 } else { r }).max(1.0) as usize
}

/// Where Bambu Studio puts plate `i` (of `n`) in its build space: plates sit in
/// a grid, one bed plus a fifth apart, running right then down.
pub fn plate_origin(i: usize, n: usize, bed: (f64, f64)) -> (f64, f64) {
    let cols = plate_columns(n);
    let (row, col) = (i / cols, i % cols);
    (col as f64 * bed.0 * 1.2, -(row as f64) * bed.1 * 1.2)
}

fn item_transform(it: &Item, dx: f64, dy: f64) -> String {
    if it.rot {
        format!("0 1 0 -1 0 0 0 0 1 {} {} 0", num(dx + it.x + it.depth), num(dy + it.y))
    } else {
        format!("1 0 0 0 1 0 0 0 1 {} {} 0", num(dx + it.x), num(dy + it.y))
    }
}

/// Model XML for a whole project: every plate's items, each plate placed where
/// Bambu Studio draws it. Each distinct mesh is written once; every placed part
/// is its own object (a component pointing at the mesh), so a slicer lists
/// them separately and the plate list can name each one.
/// Returns the XML and, per plate, the object ids on it.
pub fn project_model_xml(plates: &[PlateItems], bed: (f64, f64), title: &str) -> (String, Vec<Vec<usize>>) {
    let mut out = String::new();
    let _ = write!(
        out,
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<model unit=\"millimeter\" xml:lang=\"en-US\" xmlns=\"http://schemas.microsoft.com/3dmanufacturing/core/2015/02\">\n<metadata name=\"Title\">{}</metadata>\n<metadata name=\"Application\">gridfinity-util</metadata>\n<resources>\n",
        esc(title)
    );
    let mut next_id = 1;
    let mut meshes: Vec<(&str, usize)> = Vec::new();
    for it in plates.iter().flat_map(|p| &p.items) {
        if meshes.iter().any(|(k, _)| *k == it.key) {
            continue;
        }
        let id = next_id;
        next_id += 1;
        meshes.push((it.key, id));
        let _ = writeln!(out, "<object id=\"{id}\" type=\"model\" name=\"{}\"><mesh><vertices>", esc(it.name));
        for p in &it.mesh.positions {
            let _ = writeln!(out, "<vertex x=\"{}\" y=\"{}\" z=\"{}\"/>", num(p[0] as f64), num(p[1] as f64), num(p[2] as f64));
        }
        out.push_str("</vertices><triangles>\n");
        for t in &it.mesh.triangles {
            let _ = writeln!(out, "<triangle v1=\"{}\" v2=\"{}\" v3=\"{}\"/>", t[0], t[1], t[2]);
        }
        out.push_str("</triangles></mesh></object>\n");
    }
    let mut build = String::new();
    let mut plate_ids = Vec::new();
    for (pi, plate) in plates.iter().enumerate() {
        let (dx, dy) = plate_origin(pi, plates.len(), bed);
        let mut ids = Vec::new();
        for it in &plate.items {
            let mesh_id = meshes.iter().find(|(k, _)| *k == it.key).unwrap().1;
            let id = next_id;
            next_id += 1;
            ids.push(id);
            let _ = writeln!(
                out,
                "<object id=\"{id}\" type=\"model\" name=\"{}\"><components><component objectid=\"{mesh_id}\"/></components></object>",
                esc(it.name)
            );
            let _ = writeln!(build, "<item objectid=\"{id}\" transform=\"{}\"/>", item_transform(it, dx, dy));
        }
        plate_ids.push(ids);
    }
    out.push_str("</resources>\n<build>\n");
    out.push_str(&build);
    out.push_str("</build>\n</model>\n");
    (out, plate_ids)
}

/// Bambu Studio's plate list (Metadata/model_settings.config): which object is on which plate.
pub fn plate_config_xml(plates: &[PlateItems], plate_ids: &[Vec<usize>]) -> String {
    let mut out = String::from("<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<config>\n");
    for (i, (plate, ids)) in plates.iter().zip(plate_ids).enumerate() {
        let _ = write!(
            out,
            "  <plate>\n    <metadata key=\"plater_id\" value=\"{}\"/>\n    <metadata key=\"plater_name\" value=\"{}\"/>\n    <metadata key=\"locked\" value=\"false\"/>\n",
            i + 1,
            esc(plate.name)
        );
        for id in ids {
            let _ = write!(
                out,
                "    <model_instance>\n      <metadata key=\"object_id\" value=\"{id}\"/>\n      <metadata key=\"instance_id\" value=\"0\"/>\n      <metadata key=\"identify_id\" value=\"{id}\"/>\n    </model_instance>\n"
            );
        }
        out.push_str("  </plate>\n");
    }
    out.push_str("</config>\n");
    out
}

/// One .3mf holding every plate. Parts are laid out on Bambu Studio's plate
/// grid for a bed of size `bed`, and the plate list is included for slicers
/// that read it.
pub fn write_project_3mf(plates: &[PlateItems], bed: (f64, f64), title: &str) -> std::io::Result<Vec<u8>> {
    let (model, ids) = project_model_xml(plates, bed, title);
    let config = plate_config_xml(plates, &ids);
    let mut buf = std::io::Cursor::new(Vec::new());
    {
        let mut zip = zip::ZipWriter::new(&mut buf);
        let opts = SimpleFileOptions::default().compression_method(zip::CompressionMethod::Deflated);
        zip.start_file("[Content_Types].xml", opts)?;
        zip.write_all(CONTENT_TYPES.as_bytes())?;
        zip.start_file("_rels/.rels", opts)?;
        zip.write_all(RELS.as_bytes())?;
        zip.start_file("3D/3dmodel.model", opts)?;
        zip.write_all(model.as_bytes())?;
        zip.start_file("Metadata/model_settings.config", opts)?;
        zip.write_all(config.as_bytes())?;
        zip.finish()?;
    }
    Ok(buf.into_inner())
}

/// A complete .3mf file.
pub fn write_3mf(items: &[Item], title: &str) -> std::io::Result<Vec<u8>> {
    let mut buf = std::io::Cursor::new(Vec::new());
    {
        let mut zip = zip::ZipWriter::new(&mut buf);
        let opts = SimpleFileOptions::default().compression_method(zip::CompressionMethod::Deflated);
        zip.start_file("[Content_Types].xml", opts)?;
        zip.write_all(CONTENT_TYPES.as_bytes())?;
        zip.start_file("_rels/.rels", opts)?;
        zip.write_all(RELS.as_bytes())?;
        zip.start_file("3D/3dmodel.model", opts)?;
        zip.write_all(model_xml(items, title).as_bytes())?;
        zip.finish()?;
    }
    Ok(buf.into_inner())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn writes_rotated_and_shared_items() {
        let mesh = Mesh { positions: vec![[0.0, 0.0, 0.0], [1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]], triangles: vec![[0, 2, 1], [0, 1, 3], [1, 2, 3], [0, 3, 2]] };
        let items = [
            Item { name: "A & B", mesh: &mesh, key: "k", x: 10.0, y: 5.0, rot: false, depth: 1.0 },
            Item { name: "A & B", mesh: &mesh, key: "k", x: 20.0, y: 5.0, rot: true, depth: 1.0 },
        ];
        let xml = model_xml(&items, "t");
        assert_eq!(xml.matches("<object ").count(), 1);
        assert_eq!(xml.matches("<item ").count(), 2);
        assert!(xml.contains("A &amp; B"));
        assert!(xml.contains("transform=\"0 1 0 -1 0 0 0 0 1 21 5 0\""));
        let bytes = write_3mf(&items, "t").unwrap();
        assert_eq!(&bytes[..2], b"PK");
    }

    #[test]
    fn plate_grid_matches_bambu() {
        let bed = (256.0, 256.0);
        assert_eq!(plate_origin(0, 1, bed), (0.0, 0.0));
        // 3 plates: 2 columns.
        assert_eq!(plate_origin(1, 3, bed), (256.0 * 1.2, 0.0));
        assert_eq!(plate_origin(2, 3, bed), (0.0, -256.0 * 1.2));
        // 7 plates: 3 columns.
        assert_eq!(plate_origin(4, 7, bed), (256.0 * 1.2, -256.0 * 1.2));
    }

    #[test]
    fn project_has_every_plate() {
        let mesh = Mesh { positions: vec![[0.0, 0.0, 0.0], [1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]], triangles: vec![[0, 2, 1], [0, 1, 3], [1, 2, 3], [0, 3, 2]] };
        let item = |x| Item { name: "Bin", mesh: &mesh, key: "k", x, y: 5.0, rot: false, depth: 1.0 };
        let plates = [
            PlateItems { name: "Plate 1", items: vec![item(10.0), item(20.0)] },
            PlateItems { name: "Plate 2 & more", items: vec![item(10.0)] },
        ];
        let (xml, ids) = project_model_xml(&plates, (100.0, 100.0), "t");
        assert_eq!(xml.matches("<mesh>").count(), 1, "shared mesh written once");
        assert_eq!(xml.matches("<item ").count(), 3);
        assert_eq!(ids, vec![vec![2, 3], vec![4]]);
        assert!(xml.contains("<item objectid=\"4\" transform=\"1 0 0 0 1 0 0 0 1 130 5 0\"/>"));
        let cfg = plate_config_xml(&plates, &ids);
        assert_eq!(cfg.matches("<plate>").count(), 2);
        assert!(cfg.contains("Plate 2 &amp; more"));
        assert!(cfg.contains("<metadata key=\"object_id\" value=\"4\"/>"));
        let bytes = write_project_3mf(&plates, (100.0, 100.0), "t").unwrap();
        assert_eq!(&bytes[..2], b"PK");
    }
}
