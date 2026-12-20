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
        let _ = write!(out, "<object id=\"{id}\" type=\"model\" name=\"{}\"><mesh><vertices>\n", esc(it.name));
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
        let tf = if it.rot {
            format!("0 1 0 -1 0 0 0 0 1 {} {} 0", num(it.x + it.depth), num(it.y))
        } else {
            format!("1 0 0 0 1 0 0 0 1 {} {} 0", num(it.x), num(it.y))
        };
        let _ = writeln!(out, "<item objectid=\"{id}\" transform=\"{tf}\"/>");
    }
    out.push_str("</build>\n</model>\n");
    out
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
}
