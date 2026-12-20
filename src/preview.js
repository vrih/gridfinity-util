// three.js 3D preview.
import * as THREE from 'three';
import { OrbitControls } from 'three/examples/jsm/controls/OrbitControls.js';

const PIECE_COLOURS = [0x4f8f7a, 0x6f9fd0, 0xd09a4f, 0xa070c0, 0xc0606a, 0x7aa84f, 0x5fb0b0, 0xb08a60];
const BIN_COLOUR = 0xe8b04a;

export class Preview {
  constructor(el) {
    this.el = el;
    this.renderer = new THREE.WebGLRenderer({ antialias: true });
    this.renderer.setPixelRatio(window.devicePixelRatio);
    this.renderer.setClearColor(0xf6f5f2);
    el.appendChild(this.renderer.domElement);
    this.scene = new THREE.Scene();
    this.camera = new THREE.PerspectiveCamera(35, 1, 1, 10000);
    this.camera.up.set(0, 0, 1);
    this.controls = new OrbitControls(this.camera, this.renderer.domElement);
    this.controls.enableDamping = true;
    this.scene.add(new THREE.HemisphereLight(0xffffff, 0x777788, 2.2));
    const sun = new THREE.DirectionalLight(0xffffff, 1.8);
    sun.position.set(-1, -2, 3);
    this.scene.add(sun);
    this.group = new THREE.Group();
    this.scene.add(this.group);
    this.geoms = new Map();
    this.lastFrameKey = null;
    new ResizeObserver(() => this.resize()).observe(el);
    const loop = () => {
      requestAnimationFrame(loop);
      if (!this.el.offsetParent) return; // hidden tab
      this.controls.update();
      this.renderer.render(this.scene, this.camera);
    };
    loop();
  }

  resize() {
    const w = this.el.clientWidth;
    const h = this.el.clientHeight;
    if (!w || !h) return;
    this.renderer.setSize(w, h);
    this.camera.aspect = w / h;
    this.camera.updateProjectionMatrix();
  }

  geometry(key, mesh) {
    if (!this.geoms.has(key)) {
      const g = new THREE.BufferGeometry();
      g.setAttribute('position', new THREE.BufferAttribute(mesh.positions, 3));
      g.setIndex(new THREE.BufferAttribute(mesh.indices, 1));
      const flat = g.toNonIndexed();
      flat.computeVertexNormals();
      this.geoms.set(key, flat);
    }
    return this.geoms.get(key);
  }

  clear() {
    for (const c of [...this.group.children]) {
      this.group.remove(c);
      if (c.material) c.material.dispose();
      if (c.userData.ownGeometry) c.geometry.dispose();
    }
  }

  /**
   * placements: [{ key, mesh, x, y, rot, colourIndex, kind }]
   * outlines: [{ x, y, w, d, colour }] drawn as flat rectangles (beds / drawer).
   */
  show(placements, outlines, frameKey) {
    this.clear();
    const box = new THREE.Box3();
    for (const p of placements) {
      const g = this.geometry(p.key, p.mesh);
      const colour = p.kind === 'bin' ? BIN_COLOUR : PIECE_COLOURS[p.colourIndex % PIECE_COLOURS.length];
      const mat = new THREE.MeshStandardMaterial({ color: colour, roughness: 0.75, metalness: 0.0, flatShading: true });
      const m = new THREE.Mesh(g, mat);
      if (p.rot) {
        m.rotation.z = Math.PI / 2;
        m.position.set(p.x + p.d, p.y, 0);
      } else m.position.set(p.x, p.y, 0);
      this.group.add(m);
      m.updateMatrixWorld();
      box.expandByObject(m);
    }
    for (const o of outlines) {
      const pts = [
        [o.x, o.y],
        [o.x + o.w, o.y],
        [o.x + o.w, o.y + o.d],
        [o.x, o.y + o.d],
        [o.x, o.y],
      ].map(([x, y]) => new THREE.Vector3(x, y, -0.2));
      const line = new THREE.Line(new THREE.BufferGeometry().setFromPoints(pts), new THREE.LineBasicMaterial({ color: o.colour ?? 0x888888 }));
      line.userData.ownGeometry = true;
      this.group.add(line);
      box.expandByPoint(pts[0]).expandByPoint(pts[2]);
      if (o.fill) {
        const plane = new THREE.Mesh(new THREE.PlaneGeometry(o.w, o.d), new THREE.MeshBasicMaterial({ color: o.fill }));
        plane.position.set(o.x + o.w / 2, o.y + o.d / 2, -0.3);
        plane.userData.ownGeometry = true;
        this.group.add(plane);
      }
    }
    if (box.isEmpty()) return;
    // Keep the camera if we're showing the same thing again (e.g. after an edit).
    if (frameKey !== this.lastFrameKey) {
      this.lastFrameKey = frameKey;
      const c = box.getCenter(new THREE.Vector3());
      const size = box.getSize(new THREE.Vector3());
      const r = Math.max(size.x, size.y, size.z * 3) * 0.9;
      this.controls.target.copy(c);
      this.camera.position.set(c.x - r * 0.2, c.y - r * 1.3, c.z + r * 1.1);
      this.camera.far = r * 20;
      this.camera.updateProjectionMatrix();
    }
  }
}
