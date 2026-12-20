//! 3D preview: an orbit camera and a small OpenGL renderer drawn inside egui.

use eframe::egui_glow;
use eframe::glow::{self, HasContext};
use egui::{Rect, Sense, Ui};
use glam::{Mat4, Vec3};
use gridfinity_core::geometry::Mesh;
use std::collections::{HashMap, HashSet};
use std::sync::{Arc, Mutex};

/// One mesh placed in the scene.
#[derive(Clone)]
pub struct Instance {
    pub key: String,
    pub mesh: Arc<Mesh>,
    pub x: f32,
    pub y: f32,
    pub rot: bool,
    /// Unrotated depth, used to place a rotated mesh.
    pub depth: f32,
    pub colour: [f32; 3],
}

#[derive(Clone, Copy)]
pub struct Camera {
    pub target: Vec3,
    pub yaw: f32,
    pub pitch: f32,
    pub dist: f32,
}

impl Camera {
    pub fn frame(bounds_min: Vec3, bounds_max: Vec3) -> Self {
        let size = bounds_max - bounds_min;
        let r = size.x.max(size.y).max(size.z * 3.0).max(40.0);
        Camera { target: (bounds_min + bounds_max) * 0.5, yaw: -0.25, pitch: 0.75, dist: r * 1.6 }
    }

    fn eye(&self) -> Vec3 {
        let (sy, cy) = self.yaw.sin_cos();
        let (sp, cp) = self.pitch.sin_cos();
        self.target + Vec3::new(sy * cp, -cy * cp, sp) * self.dist
    }

    fn view_proj(&self, aspect: f32) -> (Mat4, Vec3) {
        let eye = self.eye();
        let view = look_at(eye, self.target, Vec3::Z);
        let proj = perspective(35f32.to_radians(), aspect, self.dist * 0.01, self.dist * 20.0);
        (proj * view, eye)
    }
}

/// GPU state, created lazily on the GL thread.
struct Gpu {
    program: glow::Program,
    /// mesh key -> (vertex array, buffer, vertex count)
    meshes: HashMap<String, (glow::VertexArray, glow::Buffer, i32)>,
}

pub struct Viewer {
    gpu: Arc<Mutex<Option<Gpu>>>,
    /// Mesh keys still in use; the GPU drops other buffers at its next paint.
    keep: Arc<Mutex<Option<HashSet<String>>>>,
    pub camera: Option<Camera>,
    /// What the camera was last framed on; reframe when this changes.
    pub framed_for: String,
}

impl Default for Viewer {
    fn default() -> Self {
        Viewer { gpu: Arc::new(Mutex::new(None)), keep: Arc::new(Mutex::new(None)), camera: None, framed_for: String::new() }
    }
}

impl Viewer {
    /// Free GPU buffers for meshes not in `keys` (done on the GL thread at the next paint).
    pub fn retain(&self, keys: HashSet<String>) {
        *self.keep.lock().unwrap() = Some(keys);
    }

    /// Draw `instances` (plus an optional flat floor rectangle) into the remaining space of `ui`.
    pub fn show(&mut self, ui: &mut Ui, frame_key: &str, instances: Vec<Instance>, floor: Option<(Rect, [f32; 3])>) {
        let (rect, response) = ui.allocate_exact_size(ui.available_size(), Sense::click_and_drag());

        if self.camera.is_none() || self.framed_for != frame_key {
            let (mut lo, mut hi) = (Vec3::splat(f32::MAX), Vec3::splat(f32::MIN));
            for i in &instances {
                let (w, d, h) = extent(&i.mesh);
                let (fw, fd) = if i.rot { (d, w) } else { (w, d) };
                lo = lo.min(Vec3::new(i.x, i.y, 0.0));
                hi = hi.max(Vec3::new(i.x + fw, i.y + fd, h));
            }
            if let Some((r, _)) = floor {
                lo = lo.min(Vec3::new(r.min.x, r.min.y, 0.0));
                hi = hi.max(Vec3::new(r.max.x, r.max.y, 0.0));
            }
            if lo.x <= hi.x {
                self.camera = Some(Camera::frame(lo, hi));
                self.framed_for = frame_key.to_string();
            }
        }
        let Some(cam) = self.camera.as_mut() else { return };

        // Orbit with the primary button, pan with secondary/middle or shift-drag, zoom with the wheel.
        let delta = response.drag_delta();
        let pan = response.dragged_by(egui::PointerButton::Secondary)
            || response.dragged_by(egui::PointerButton::Middle)
            || (response.dragged_by(egui::PointerButton::Primary) && ui.input(|i| i.modifiers.shift));
        if pan {
            let (sy, cy) = cam.yaw.sin_cos();
            let right = Vec3::new(cy, sy, 0.0);
            let up = Vec3::new(-sy * cam.pitch.sin(), cy * cam.pitch.sin(), cam.pitch.cos());
            let k = cam.dist / rect.height().max(1.0) * 0.8;
            cam.target += (-right * delta.x + up * delta.y) * k;
        } else if response.dragged_by(egui::PointerButton::Primary) {
            cam.yaw -= delta.x * 0.008;
            cam.pitch = (cam.pitch + delta.y * 0.008).clamp(0.05, 1.55);
        }
        if response.hovered() {
            let scroll = ui.input(|i| i.smooth_scroll_delta.y);
            if scroll != 0.0 {
                cam.dist = (cam.dist * (-scroll * 0.002).exp()).clamp(10.0, 20000.0);
            }
        }
        if response.double_clicked() {
            self.framed_for.clear(); // reframe next frame
        }

        let cam = *cam;
        let gpu = self.gpu.clone();
        let keep = self.keep.clone();
        let floor_inst = floor.map(|(r, c)| {
            let mesh = Arc::new(Mesh {
                positions: vec![[0.0, 0.0, -0.3], [r.width(), 0.0, -0.3], [r.width(), r.height(), -0.3], [0.0, r.height(), -0.3]],
                triangles: vec![[0, 1, 2], [0, 2, 3]],
            });
            Instance { key: format!("__floor_{}x{}", r.width(), r.height()), mesh, x: r.min.x, y: r.min.y, rot: false, depth: 0.0, colour: c }
        });
        let mut all = instances;
        all.extend(floor_inst);

        let callback = egui::PaintCallback {
            rect,
            callback: Arc::new(egui_glow::CallbackFn::new(move |info, painter| {
                let gl = painter.gl();
                let mut guard = gpu.lock().unwrap();
                if guard.is_none() {
                    *guard = Some(unsafe { Gpu::new(gl) });
                }
                let g = guard.as_mut().unwrap();
                if let Some(keys) = keep.lock().unwrap().take() {
                    unsafe { g.retain(gl, &keys) };
                }
                let vp = info.viewport_in_pixels();
                let aspect = vp.width_px as f32 / vp.height_px.max(1) as f32;
                // Only touch pixels inside both the view and the clip rect.
                let c = info.clip_rect_in_pixels();
                let x0 = vp.left_px.max(c.left_px);
                let y0 = vp.from_bottom_px.max(c.from_bottom_px);
                let x1 = (vp.left_px + vp.width_px).min(c.left_px + c.width_px);
                let y1 = (vp.from_bottom_px + vp.height_px).min(c.from_bottom_px + c.height_px);
                if x1 > x0 && y1 > y0 {
                    unsafe { g.paint(gl, &all, &cam, aspect, [x0, y0, x1 - x0, y1 - y0]) };
                }
            })),
        };
        ui.painter().add(callback);
        ui.painter().text(
            rect.left_bottom() + egui::vec2(8.0, -8.0),
            egui::Align2::LEFT_BOTTOM,
            "Drag to orbit · right-drag or shift-drag to pan · scroll to zoom · double-click to reset",
            egui::FontId::proportional(12.0),
            ui.visuals().weak_text_color(),
        );
    }
}

/// Right-handed view matrix.
fn look_at(eye: Vec3, target: Vec3, up: Vec3) -> Mat4 {
    let f = (target - eye).normalize();
    let s = f.cross(up).normalize();
    let u = s.cross(f);
    Mat4::from_cols_array(&[
        s.x, u.x, -f.x, 0.0,
        s.y, u.y, -f.y, 0.0,
        s.z, u.z, -f.z, 0.0,
        -s.dot(eye), -u.dot(eye), f.dot(eye), 1.0,
    ])
}

/// OpenGL perspective projection (depth -1..1).
fn perspective(fov_y: f32, aspect: f32, near: f32, far: f32) -> Mat4 {
    let f = 1.0 / (fov_y / 2.0).tan();
    Mat4::from_cols_array(&[
        f / aspect, 0.0, 0.0, 0.0,
        0.0, f, 0.0, 0.0,
        0.0, 0.0, (far + near) / (near - far), -1.0,
        0.0, 0.0, 2.0 * far * near / (near - far), 0.0,
    ])
}

fn extent(m: &Mesh) -> (f32, f32, f32) {
    let mut hi = [f32::MIN; 3];
    for p in &m.positions {
        for k in 0..3 {
            hi[k] = hi[k].max(p[k]);
        }
    }
    (hi[0], hi[1], hi[2])
}

const VS: &str = r#"
in vec3 a_pos;
in vec3 a_normal;
uniform mat4 u_mvp;
uniform mat4 u_model;
out vec3 v_normal;
void main() {
    v_normal = mat3(u_model) * a_normal;
    gl_Position = u_mvp * vec4(a_pos, 1.0);
}
"#;

const FS: &str = r#"
precision mediump float;
in vec3 v_normal;
uniform vec3 u_colour;
out vec4 out_colour;
void main() {
    vec3 n = normalize(v_normal);
    vec3 sun = normalize(vec3(-0.4, -0.7, 1.0));
    float diffuse = max(dot(n, sun), 0.0);
    float sky = 0.5 + 0.5 * n.z;
    vec3 c = u_colour * (0.35 + 0.25 * sky + 0.55 * diffuse);
    out_colour = vec4(c, 1.0);
}
"#;

impl Gpu {
    unsafe fn new(gl: &glow::Context) -> Self {
        let version = egui_glow::ShaderVersion::get(gl);
        let header = version.version_declaration();
        let program = gl.create_program().expect("create program");
        let mut shaders = Vec::new();
        for (kind, src) in [(glow::VERTEX_SHADER, VS), (glow::FRAGMENT_SHADER, FS)] {
            let s = gl.create_shader(kind).expect("create shader");
            gl.shader_source(s, &format!("{header}\n{src}"));
            gl.compile_shader(s);
            assert!(gl.get_shader_compile_status(s), "shader: {}", gl.get_shader_info_log(s));
            gl.attach_shader(program, s);
            shaders.push(s);
        }
        gl.bind_attrib_location(program, 0, "a_pos");
        gl.bind_attrib_location(program, 1, "a_normal");
        gl.link_program(program);
        assert!(gl.get_program_link_status(program), "link: {}", gl.get_program_info_log(program));
        for s in shaders {
            gl.detach_shader(program, s);
            gl.delete_shader(s);
        }
        Gpu { program, meshes: HashMap::new() }
    }

    unsafe fn retain(&mut self, gl: &glow::Context, keys: &HashSet<String>) {
        self.meshes.retain(|k, &mut (vao, vbo, _)| {
            let keep = keys.contains(k);
            if !keep {
                gl.delete_vertex_array(vao);
                gl.delete_buffer(vbo);
            }
            keep
        });
    }

    unsafe fn upload(&mut self, gl: &glow::Context, key: &str, mesh: &Mesh) {
        if self.meshes.contains_key(key) {
            return;
        }
        // Flat shading: expand to one vertex per triangle corner, with the face normal.
        let mut data: Vec<f32> = Vec::with_capacity(mesh.triangles.len() * 18);
        for t in &mesh.triangles {
            let p = t.map(|i| Vec3::from(mesh.positions[i as usize]));
            let n = (p[1] - p[0]).cross(p[2] - p[0]).normalize_or_zero();
            for v in p {
                data.extend_from_slice(&[v.x, v.y, v.z, n.x, n.y, n.z]);
            }
        }
        let vao = gl.create_vertex_array().unwrap();
        let vbo = gl.create_buffer().unwrap();
        gl.bind_vertex_array(Some(vao));
        gl.bind_buffer(glow::ARRAY_BUFFER, Some(vbo));
        let bytes = std::slice::from_raw_parts(data.as_ptr() as *const u8, data.len() * 4);
        gl.buffer_data_u8_slice(glow::ARRAY_BUFFER, bytes, glow::STATIC_DRAW);
        gl.enable_vertex_attrib_array(0);
        gl.vertex_attrib_pointer_f32(0, 3, glow::FLOAT, false, 24, 0);
        gl.enable_vertex_attrib_array(1);
        gl.vertex_attrib_pointer_f32(1, 3, glow::FLOAT, false, 24, 12);
        gl.bind_vertex_array(None);
        self.meshes.insert(key.to_string(), (vao, vbo, (data.len() / 6) as i32));
    }

    unsafe fn paint(&mut self, gl: &glow::Context, insts: &[Instance], cam: &Camera, aspect: f32, scissor: [i32; 4]) {
        for i in insts {
            self.upload(gl, &i.key, &i.mesh);
        }
        let (vp, _) = cam.view_proj(aspect);

        gl.enable(glow::SCISSOR_TEST);
        gl.scissor(scissor[0], scissor[1], scissor[2], scissor[3]);
        gl.clear_color(0.95, 0.95, 0.93, 1.0);
        gl.clear_depth_f32(1.0);
        gl.clear(glow::COLOR_BUFFER_BIT | glow::DEPTH_BUFFER_BIT);
        gl.enable(glow::DEPTH_TEST);
        gl.depth_func(glow::LEQUAL);
        gl.depth_mask(true);
        gl.disable(glow::BLEND);
        gl.disable(glow::CULL_FACE);

        gl.use_program(Some(self.program));
        let u_mvp = gl.get_uniform_location(self.program, "u_mvp");
        let u_model = gl.get_uniform_location(self.program, "u_model");
        let u_colour = gl.get_uniform_location(self.program, "u_colour");
        for i in insts {
            let model = if i.rot {
                Mat4::from_translation(Vec3::new(i.x + i.depth, i.y, 0.0)) * Mat4::from_rotation_z(std::f32::consts::FRAC_PI_2)
            } else {
                Mat4::from_translation(Vec3::new(i.x, i.y, 0.0))
            };
            let mvp = vp * model;
            gl.uniform_matrix_4_f32_slice(u_mvp.as_ref(), false, &mvp.to_cols_array());
            gl.uniform_matrix_4_f32_slice(u_model.as_ref(), false, &model.to_cols_array());
            gl.uniform_3_f32_slice(u_colour.as_ref(), &i.colour);
            let (vao, _, n) = self.meshes[&i.key];
            gl.bind_vertex_array(Some(vao));
            gl.draw_arrays(glow::TRIANGLES, 0, n);
        }
        gl.bind_vertex_array(None);
        gl.use_program(None);
        gl.disable(glow::DEPTH_TEST);
        gl.enable(glow::BLEND);
    }
}
