// Minimal 3MF (core spec) writer. Bambu Studio, PrusaSlicer, Cura and Orca all import it.
import { zipSync, strToU8 } from 'fflate';

const CONTENT_TYPES = `<?xml version="1.0" encoding="UTF-8"?>
<Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types">
  <Default Extension="rels" ContentType="application/vnd.openxmlformats-package.relationships+xml"/>
  <Default Extension="model" ContentType="application/vnd.ms-package.3dmanufacturing-3dmodel+xml"/>
</Types>`;

const RELS = `<?xml version="1.0" encoding="UTF-8"?>
<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships">
  <Relationship Target="/3D/3dmodel.model" Id="rel0" Type="http://schemas.microsoft.com/3dmanufacturing/2013/01/3dmodel"/>
</Relationships>`;

const esc = (s) => String(s).replace(/&/g, '&amp;').replace(/</g, '&lt;').replace(/>/g, '&gt;').replace(/"/g, '&quot;');
const num = (v) => {
  const s = v.toFixed(4);
  return s.includes('.') ? s.replace(/0+$/, '').replace(/\.$/, '') : s;
};

/**
 * meshes: Map<key, { name, positions, indices }>
 * items: [{ key, x, y, rot }] — x,y place the lower-left of the footprint;
 *        rot=1 rotates 90° CCW (footprint becomes d × w).
 * Each item references its mesh's footprint depth via meshes.get(key).d when rotated.
 */
export function build3MF(meshes, items, title = 'Gridfinity') {
  const ids = new Map();
  const parts = [];
  parts.push(`<?xml version="1.0" encoding="UTF-8"?>
<model unit="millimeter" xml:lang="en-US" xmlns="http://schemas.microsoft.com/3dmanufacturing/core/2015/02">
<metadata name="Title">${esc(title)}</metadata>
<metadata name="Application">gridfinity-util</metadata>
<resources>
`);
  // One object per distinct mesh; repeated pieces become build items (instances)
  // that point at the same object, which keeps files small.
  let id = 1;
  const usedKeys = new Set(items.map((i) => i.key));
  for (const key of usedKeys) {
    const m = meshes.get(key);
    ids.set(key, id);
    parts.push(`<object id="${id}" type="model" name="${esc(m.name)}"><mesh><vertices>\n`);
    const p = m.positions;
    const chunk = [];
    for (let i = 0; i < p.length; i += 3) {
      chunk.push(`<vertex x="${num(p[i])}" y="${num(p[i + 1])}" z="${num(p[i + 2])}"/>`);
      if (chunk.length >= 5000) {
        parts.push(chunk.join('\n'));
        chunk.length = 0;
      }
    }
    parts.push(chunk.join('\n'));
    chunk.length = 0;
    parts.push('\n</vertices><triangles>\n');
    const t = m.indices;
    for (let i = 0; i < t.length; i += 3) {
      chunk.push(`<triangle v1="${t[i]}" v2="${t[i + 1]}" v3="${t[i + 2]}"/>`);
      if (chunk.length >= 5000) {
        parts.push(chunk.join('\n'));
        chunk.length = 0;
      }
    }
    parts.push(chunk.join('\n'));
    parts.push('\n</triangles></mesh></object>\n');
    id++;
  }
  parts.push('</resources>\n<build>\n');
  for (const it of items) {
    const m = meshes.get(it.key);
    let tf;
    if (it.rot) tf = `0 1 0 -1 0 0 0 0 1 ${num(it.x + m.d)} ${num(it.y)} 0`;
    else tf = `1 0 0 0 1 0 0 0 1 ${num(it.x)} ${num(it.y)} 0`;
    parts.push(`<item objectid="${ids.get(it.key)}" transform="${tf}"/>\n`);
  }
  parts.push('</build>\n</model>\n');

  return zipSync(
    {
      '[Content_Types].xml': strToU8(CONTENT_TYPES),
      '_rels/.rels': strToU8(RELS),
      '3D/3dmodel.model': strToU8(parts.join('')),
    },
    { level: 6 },
  );
}

export function zipFiles(files) {
  // files: { name: Uint8Array } — already-compressed 3MFs, so store them.
  return zipSync(files, { level: 0 });
}
