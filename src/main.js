import Module from 'manifold-3d';
import wasmUrl from 'manifold-3d/manifold.wasm?url';
import { PRINTERS, GRID } from './layout.js';
import { buildBaseplatePiece, buildBin, toMesh } from './geometry.js';
import { makePlan, DEFAULTS, binName } from './plan.js';
import { build3MF, zipFiles } from './threemf.js';
import { Preview } from './preview.js';

const $ = (id) => document.getElementById(id);
const STORAGE = 'gridfinity-planner-v1';
const PIECE_FILL = ['#4f8f7a', '#6f9fd0', '#d09a4f', '#a070c0', '#c0606a', '#7aa84f', '#5fb0b0', '#b08a60'];

let wasm = null;
let plan = null;
let preview = null;
const meshCache = new Map(); // key -> { name, positions, indices, w, d }

// ---------------------------------------------------------------- settings

const FIELDS = ['drawerW', 'drawerD', 'tolerance', 'unitsX', 'unitsY', 'alignX', 'alignY', 'halfCells', 'minPad', 'bpStyle', 'includeBaseplate', 'printer', 'bedW', 'bedD', 'bedMargin', 'separatePlates'];

function loadSettings() {
  try {
    const s = JSON.parse(localStorage.getItem(STORAGE));
    if (s) return { ...structuredClone(DEFAULTS), ...s };
  } catch {
    /* ignore */
  }
  return structuredClone(DEFAULTS);
}

let settings = loadSettings();

function writeForm() {
  for (const f of FIELDS) {
    const el = $(f);
    if (el.type === 'checkbox') el.checked = !!settings[f];
    else el.value = settings[f];
  }
  syncBedInputs();
  renderBinRows();
}

function readForm() {
  for (const f of FIELDS) {
    const el = $(f);
    settings[f] = el.type === 'checkbox' ? el.checked : el.value;
  }
  try {
    localStorage.setItem(STORAGE, JSON.stringify(settings));
  } catch {
    /* ignore */
  }
}

function syncBedInputs() {
  const custom = settings.printer === 'custom';
  $('bedW').disabled = !custom;
  $('bedD').disabled = !custom;
  if (!custom) {
    const p = PRINTERS[settings.printer] || PRINTERS['bambu-x1'];
    $('bedW').value = settings.bedW = p.w;
    $('bedD').value = settings.bedD = p.d;
  }
}

function renderBinRows() {
  const tbody = document.querySelector('#bins tbody');
  tbody.innerHTML = '';
  settings.bins.forEach((b, i) => {
    const tr = document.createElement('tr');
    const n = (k, min, max) => `<input type="number" data-k="${k}" min="${min}" max="${max}" step="1" value="${b[k]}">`;
    tr.innerHTML = `
      <td>${n('ux', 1, 20)}</td><td>${n('uy', 1, 20)}</td><td>${n('uz', 1, 30)}</td>
      <td><div class="split">${n('divX', 1, 20)}×${n('divY', 1, 20)}</div></td>
      <td class="c"><input type="checkbox" data-k="lip" ${b.lip ? 'checked' : ''}></td>
      <td class="c"><input type="checkbox" data-k="magnets" ${b.magnets ? 'checked' : ''}></td>
      <td>${n('qty', 0, 200)}</td>
      <td><button type="button" title="Remove">×</button></td>`;
    tr.querySelectorAll('input').forEach((inp) =>
      inp.addEventListener('input', () => {
        b[inp.dataset.k] = inp.type === 'checkbox' ? inp.checked : inp.value;
        schedule();
      }),
    );
    tr.querySelector('button').addEventListener('click', () => {
      settings.bins.splice(i, 1);
      renderBinRows();
      schedule();
    });
    tbody.appendChild(tr);
  });
}

// ---------------------------------------------------------------- planning & drawing

let timer = null;
function schedule() {
  clearTimeout(timer);
  timer = setTimeout(update, 150);
}

function update() {
  readForm();
  plan = makePlan(settings);
  const { layout } = plan;
  const ax = layout.ax;
  const ay = layout.ay;
  const fmt = (a) => `${a.units}${a.half ? '½' : ''}`;
  $('gridSummary').textContent = ax.segs.length
    ? `${fmt(ax)} × ${fmt(ay)} units · baseplate ${layout.width.toFixed(1)} × ${layout.depth.toFixed(1)} mm · ${layout.pieces.length} piece${layout.pieces.length === 1 ? '' : 's'}`
    : '';
  $('warnings').innerHTML = plan.warnings.map(esc).join('<br>');
  drawLayout();
  drawPlates();
  updateViewSelect();
  refresh3D();
}

function esc(s) {
  return String(s).replace(/[&<>"]/g, (c) => ({ '&': '&amp;', '<': '&lt;', '>': '&gt;', '"': '&quot;' })[c]);
}

/** Where the baseplate sits inside the drawer (front-left offset). */
function baseplateOffset() {
  const L = plan.layout;
  const tol = Number(settings.tolerance) || 0;
  const off = (align, gap) => tol / 2 + (align === 'start' ? 0 : align === 'end' ? gap : gap / 2);
  return { x: off(settings.alignX, L.ax.gap), y: off(settings.alignY, L.ay.gap) };
}

function drawLayout() {
  const L = plan.layout;
  const W = Number(settings.drawerW);
  const D = Number(settings.drawerD);
  const m = 40;
  const o = baseplateOffset();
  const Y = (y) => D - y; // SVG y grows down; we want front at the bottom
  const parts = [];
  parts.push(`<svg viewBox="${-m} ${-m} ${W + 2 * m} ${D + 2 * m}" xmlns="http://www.w3.org/2000/svg" font-family="system-ui, sans-serif">`);
  parts.push(`<defs><pattern id="hatch" width="6" height="6" patternUnits="userSpaceOnUse" patternTransform="rotate(45)"><rect width="6" height="6" fill="#ecebe6"/><line x1="0" y1="0" x2="0" y2="6" stroke="#c9c6bd" stroke-width="2"/></pattern></defs>`);
  parts.push(`<rect x="0" y="0" width="${W}" height="${D}" fill="#fff" stroke="#999" stroke-width="1.5" stroke-dasharray="6 4"/>`);
  parts.push(`<text x="${W / 2}" y="${-12}" text-anchor="middle" font-size="14" fill="#555">Drawer ${W} mm</text>`);
  parts.push(`<text x="${-14}" y="${D / 2}" text-anchor="middle" font-size="14" fill="#555" transform="rotate(-90 ${-14} ${D / 2})">${D} mm</text>`);
  parts.push(`<text x="${W / 2}" y="${D + 26}" text-anchor="middle" font-size="12" fill="#888">FRONT</text>`);

  L.pieces.forEach((p, pi) => {
    const px = o.x + p.x;
    const py = o.y + p.y;
    let y = py;
    for (const row of p.rows) {
      let x = px;
      for (const col of p.cols) {
        if (row.type === 'pad' || col.type === 'pad') {
          parts.push(`<rect x="${x}" y="${Y(y + row.size)}" width="${col.size}" height="${row.size}" fill="url(#hatch)"/>`);
        } else {
          parts.push(`<rect x="${x + 2.5}" y="${Y(y + row.size) + 2.5}" width="${col.size - 5}" height="${row.size - 5}" rx="3" fill="${PIECE_FILL[pi % PIECE_FILL.length]}" fill-opacity="0.22"/>`);
        }
        x += col.size;
      }
      y += row.size;
    }
    const c = PIECE_FILL[pi % PIECE_FILL.length];
    parts.push(`<rect x="${px}" y="${Y(py + p.d)}" width="${p.w}" height="${p.d}" fill="none" stroke="${c}" stroke-width="2.5"/>`);
    parts.push(`<text x="${px + p.w / 2}" y="${Y(py + p.d / 2) - 4}" text-anchor="middle" font-size="22" font-weight="700" fill="${c}">${p.label}</text>`);
    parts.push(`<text x="${px + p.w / 2}" y="${Y(py + p.d / 2) + 16}" text-anchor="middle" font-size="12" fill="#333">${p.w.toFixed(1)} × ${p.d.toFixed(1)}</text>`);
  });
  parts.push('</svg>');
  $('layoutSvg').innerHTML = parts.join('');

  const rows = L.pieces
    .map((p, i) => {
      const cells = p.cols.filter((c) => c.type !== 'pad').length * p.rows.filter((r) => r.type !== 'pad').length;
      const pads = [...p.cols, ...p.rows].filter((s) => s.type === 'pad').map((s) => s.size.toFixed(1) + ' mm');
      return `<tr><td style="color:${PIECE_FILL[i % PIECE_FILL.length]};font-weight:700">${p.label}</td><td>${p.w.toFixed(1)} × ${p.d.toFixed(1)} mm</td><td>${cells}</td><td>${pads.length ? 'padding ' + pads.join(', ') : '–'}</td></tr>`;
    })
    .join('');
  const ax = L.ax;
  const ay = L.ay;
  const gapNote = [];
  if (ax.gap > 0.01 || ay.gap > 0.01) gapNote.push(`Unfilled gap: ${ax.gap.toFixed(1)} mm across, ${ay.gap.toFixed(1)} mm deep (plus ${Number(settings.tolerance) || 0} mm tolerance).`);
  $('pieceList').innerHTML = L.pieces.length
    ? `<table class="piece-table"><tr><th>Piece</th><th>Size</th><th>Cells</th><th>Extras</th></tr>${rows}</table><p class="hint">${gapNote.join(' ')}</p>`
    : '';
}

function drawPlates() {
  const { plates, bed, objects } = plan;
  if (!plates.length) {
    $('platesList').innerHTML = '<p class="hint">Nothing to print yet.</p>';
    return;
  }
  const html = plates.map((p, i) => {
    const svg = [`<svg viewBox="-4 -4 ${bed.w + 8} ${bed.d + 8}" xmlns="http://www.w3.org/2000/svg" font-family="system-ui, sans-serif">`];
    svg.push(`<rect x="0" y="0" width="${bed.w}" height="${bed.d}" rx="4" fill="#f0efea" stroke="#bbb"/>`);
    p.items.forEach((it) => {
      const fill = it.kind === 'bin' ? '#e8b04a' : PIECE_FILL[pieceIndex(it.label) % PIECE_FILL.length];
      const y = bed.d - it.y - it.fd;
      svg.push(`<rect x="${it.x}" y="${y}" width="${it.fw}" height="${it.fd}" rx="3" fill="${fill}" fill-opacity="0.8" stroke="#333" stroke-width="0.6"/>`);
      const short = it.kind === 'bin' ? it.label.replace(/^Bin /, '').replace(/ .*/, '') : it.label;
      svg.push(`<text x="${it.x + it.fw / 2}" y="${y + it.fd / 2 + 4}" text-anchor="middle" font-size="${Math.min(14, it.fw / 4)}" fill="#111">${esc(short)}</text>`);
    });
    svg.push('</svg>');
    const counts = new Map();
    p.items.forEach((it) => counts.set(objects.get(it.key).name, (counts.get(objects.get(it.key).name) || 0) + 1));
    const list = [...counts].map(([n, c]) => `<li>${c} × ${esc(n)}</li>`).join('');
    return `<div class="plate"><h3>${esc(p.name)} <button type="button" data-plate="${i}">Download 3MF</button></h3>${svg.join('')}<ul>${list}</ul></div>`;
  });
  $('platesList').innerHTML = `<div class="plates">${html.join('')}</div>`;
  $('platesList')
    .querySelectorAll('button[data-plate]')
    .forEach((b) => b.addEventListener('click', () => downloadPlate(Number(b.dataset.plate))));
}

function pieceIndex(label) {
  return Math.max(0, plan.layout.pieces.findIndex((p) => p.label === label));
}

// ---------------------------------------------------------------- geometry

async function ensureMeshes(keys) {
  await wasmReady;
  const missing = [...new Set(keys)].filter((k) => !meshCache.has(k));
  let n = 0;
  for (const key of missing) {
    n++;
    setStatus(`Building model ${n} of ${missing.length}…`);
    await new Promise((r) => setTimeout(r, 0)); // let the status paint
    const obj = plan.objects.get(key);
    if (!obj) continue;
    const solid = obj.kind === 'baseplate' ? buildBaseplatePiece(wasm, obj.piece, { bottom: obj.bottom }) : buildBin(wasm, obj.bin);
    const mesh = toMesh(solid);
    solid.delete();
    meshCache.set(key, { ...mesh, name: obj.name, w: obj.w, d: obj.d });
  }
  setStatus('Ready');
}

function setStatus(t) {
  $('status').textContent = t;
}

// ---------------------------------------------------------------- 3D view

function updateViewSelect() {
  const sel = $('viewSelect');
  const prev = sel.value;
  const opts = [];
  if (plan.layout.pieces.length && settings.includeBaseplate) opts.push(['assembled', 'Assembled baseplate']);
  plan.plates.forEach((p, i) => opts.push([`plate-${i}`, p.name]));
  for (const o of plan.objects.values()) if (o.kind === 'bin') opts.push([`obj-${o.key}`, o.name]);
  sel.innerHTML = opts.map(([v, t]) => `<option value="${esc(v)}">${esc(t)}</option>`).join('');
  if (opts.some(([v]) => v === prev)) sel.value = prev;
}

let refreshToken = 0;
async function refresh3D() {
  if ($('tab-3d').classList.contains('hidden') || !wasm) return;
  const token = ++refreshToken;
  const v = $('viewSelect').value;
  let placements = [];
  let outlines = [];
  if (v === 'assembled') {
    const o = baseplateOffset();
    const gap = 1.5; // exploded slightly so the split lines are visible
    placements = plan.layout.pieces.map((p, i) => {
      return { key: `${p.key}|b${plan.bottom}`, x: o.x + p.x + p.ci * gap, y: o.y + p.y + p.ri * gap, rot: 0, colourIndex: i, kind: 'baseplate' };
    });
    outlines = [{ x: 0, y: 0, w: Number(settings.drawerW) + gap * (plan.layout.colGroups.length - 1), d: Number(settings.drawerD) + gap * (plan.layout.rowGroups.length - 1), colour: 0x999999 }];
  } else if (v.startsWith('plate-')) {
    const p = plan.plates[Number(v.slice(6))];
    if (p) {
      placements = p.items.map((it) => ({ key: it.key, x: it.x, y: it.y, rot: it.rot, colourIndex: pieceIndex(it.label), kind: it.kind }));
      outlines = [{ x: 0, y: 0, w: plan.bed.w, d: plan.bed.d, colour: 0x999999, fill: 0xe4e2dc }];
    }
  } else if (v.startsWith('obj-')) {
    const key = v.slice(4);
    placements = [{ key, x: 0, y: 0, rot: 0, colourIndex: 0, kind: 'bin' }];
  }
  await ensureMeshes(placements.map((p) => p.key));
  if (token !== refreshToken) return;
  for (const p of placements) {
    const mesh = meshCache.get(p.key);
    p.mesh = mesh;
    p.d = mesh.d;
  }
  preview.show(placements, outlines, v);
}

// ---------------------------------------------------------------- downloads

async function plateFile(i) {
  const p = plan.plates[i];
  await ensureMeshes(p.items.map((it) => it.key));
  return build3MF(
    meshCache,
    p.items.map((it) => ({ key: it.key, x: it.x, y: it.y, rot: it.rot })),
    p.name,
  );
}

function fileName(p) {
  return `gridfinity-${p.name.toLowerCase().replace(/[^a-z0-9]+/g, '-')}.3mf`;
}

async function downloadPlate(i) {
  const data = await plateFile(i);
  save(new Blob([data], { type: 'model/3mf' }), fileName(plan.plates[i]));
}

async function downloadAll() {
  if (!plan.plates.length) return;
  const files = {};
  for (let i = 0; i < plan.plates.length; i++) {
    setStatus(`Writing plate ${i + 1} of ${plan.plates.length}…`);
    files[fileName(plan.plates[i])] = await plateFile(i);
  }
  setStatus('Ready');
  save(new Blob([zipFiles(files)], { type: 'application/zip' }), 'gridfinity-plates.zip');
}

// Inside a claude.ai artifact, downloads go through the platform's downloads
// capability; everywhere else a normal <a download> link is used.
const hostDownloads = window.claude?.use ? window.claude.use('downloads').catch(() => null) : Promise.resolve(null);

async function save(blob, name) {
  const dl = await hostDownloads;
  if (dl) {
    try {
      await dl.save({ filename: name, data: blob });
    } catch (e) {
      if (e?.code !== 'declined') setStatus(`Download failed: ${e?.message || e?.code || e}`);
    }
    return;
  }
  const a = document.createElement('a');
  a.href = URL.createObjectURL(blob);
  a.download = name;
  document.body.appendChild(a);
  a.click();
  a.remove();
  setTimeout(() => URL.revokeObjectURL(a.href), 10000);
}

// ---------------------------------------------------------------- wiring

function init() {
  $('printer').innerHTML = Object.entries(PRINTERS)
    .map(([k, p]) => `<option value="${k}">${esc(p.name)}</option>`)
    .join('');
  writeForm();
  for (const f of FIELDS) {
    $(f).addEventListener('input', () => {
      if (f === 'printer') {
        settings.printer = $('printer').value;
        syncBedInputs();
      }
      schedule();
    });
  }
  $('addBin').addEventListener('click', () => {
    const last = settings.bins[settings.bins.length - 1];
    settings.bins.push(last ? { ...last } : { ux: 1, uy: 1, uz: 3, divX: 1, divY: 1, lip: true, magnets: false, qty: 1 });
    renderBinRows();
    schedule();
  });
  document.querySelectorAll('.tabs button').forEach((b) =>
    b.addEventListener('click', () => {
      document.querySelectorAll('.tabs button').forEach((x) => x.classList.toggle('active', x === b));
      document.querySelectorAll('.tab').forEach((t) => t.classList.toggle('hidden', t.id !== `tab-${b.dataset.tab}`));
      if (b.dataset.tab === '3d') {
        preview.resize();
        refresh3D();
      }
    }),
  );
  $('viewSelect').addEventListener('change', refresh3D);
  $('downloadAll').addEventListener('click', downloadAll);
  preview = new Preview($('three'));
  update();
}

const wasmReady = Module({ locateFile: () => wasmUrl }).then((m) => {
  m.setup();
  wasm = m;
  setStatus('Ready');
});
wasmReady.catch((e) => setStatus('Could not load the geometry engine: ' + e.message));
init();
wasmReady.then(refresh3D);

// Exposed for debugging in the console.
window.gridfinity = { get plan() { return plan; }, GRID, binName };
