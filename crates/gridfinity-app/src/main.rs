//! Gridfinity Planner: desktop app for designing Gridfinity baseplates and bins.

#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod bambu;
mod view2d;
mod view3d;

use egui::{Color32, ComboBox, DragValue, RichText, Ui};
use gridfinity_core::geometry::{BinSpec, Mesh};
use gridfinity_core::layout::Align;
use gridfinity_core::plan::{make_plan, BinEntry, ObjectDef, Plan, Printer, Settings};
use gridfinity_core::threemf;
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::mpsc::{channel, Receiver, Sender};
use std::sync::{Arc, Mutex};
use view3d::{Instance, Viewer};

const SETTINGS_KEY: &str = "settings";

fn main() -> eframe::Result {
    let run = |multisampling: u16| {
        let options = eframe::NativeOptions {
            viewport: egui::ViewportBuilder::default()
                .with_title("Gridfinity Planner")
                .with_inner_size([1400.0, 900.0])
                .with_min_inner_size([800.0, 500.0]),
            depth_buffer: 24,
            multisampling,
            ..Default::default()
        };
        eframe::run_native("Gridfinity Planner", options, Box::new(|cc| Ok(Box::new(App::new(cc)))))
    };
    // The anti-aliased framebuffer covers the whole window, so its memory grows
    // with the sample count (4× at Retina size is well over 100 MB). 2× keeps the
    // 3D edges smooth for half that; GRIDFINITY_MSAA=0, 4 or 8 overrides it.
    let samples = std::env::var("GRIDFINITY_MSAA").ok().and_then(|v| v.parse().ok()).unwrap_or(2);
    // Some GPUs/drivers (and virtual displays) have no anti-aliased config; fall back to none.
    match run(samples) {
        Err(eframe::Error::NoGlutinConfigs(..)) => run(0),
        r => r,
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Tab {
    Layout,
    Plates,
    Preview,
}

/// What the 3D tab shows.
#[derive(Clone, PartialEq, Eq)]
enum View3d {
    Assembled,
    Plate(usize),
    Object(String),
}

struct App {
    settings: Settings,
    plan: Plan,
    tab: Tab,
    view3d: View3d,
    meshes: HashMap<String, Arc<Mesh>>,
    pending: HashSet<String>,
    jobs: Sender<ObjectDef>,
    /// Keys of the current plan's objects; the builder skips queued jobs not in it.
    wanted: Arc<Mutex<HashSet<String>>>,
    done: Receiver<(String, Arc<Mesh>)>,
    viewer: Viewer,
    status: String,
    shots: Option<ScreenshotRun>,
}

impl App {
    fn new(cc: &eframe::CreationContext) -> Self {
        let settings: Settings = cc.storage.and_then(|s| eframe::get_value(s, SETTINGS_KEY)).unwrap_or_default();
        let settings = if std::env::var_os("GRIDFINITY_SCREENSHOTS").is_some() { Settings::default() } else { settings };
        cc.egui_ctx.set_visuals(egui::Visuals::light());

        // Geometry is built on a background thread so the UI stays responsive.
        let (jobs, job_rx) = channel::<ObjectDef>();
        let (done_tx, done) = channel();
        let ctx = cc.egui_ctx.clone();
        let plan = make_plan(&settings);
        let wanted = Arc::new(Mutex::new(plan.objects.keys().cloned().collect::<HashSet<_>>()));
        let still_wanted = wanted.clone();
        std::thread::spawn(move || {
            for obj in job_rx {
                // Dragging a value queues a build for every step; skip the ones already gone.
                if !still_wanted.lock().unwrap().contains(&obj.key) {
                    continue;
                }
                let mesh = Arc::new(obj.build_mesh());
                if done_tx.send((obj.key, mesh)).is_err() {
                    break;
                }
                ctx.request_repaint();
            }
        });

        App {
            settings,
            plan,
            tab: Tab::Layout,
            view3d: View3d::Assembled,
            meshes: HashMap::new(),
            pending: HashSet::new(),
            jobs,
            wanted,
            done,
            viewer: Viewer::default(),
            status: String::new(),
            shots: std::env::var_os("GRIDFINITY_SCREENSHOTS").map(|d| ScreenshotRun::new(PathBuf::from(d))),
        }
    }

    /// Switch to a new plan and drop meshes it doesn't use, here and on the GPU.
    fn set_plan(&mut self, plan: Plan) {
        self.plan = plan;
        let keys: HashSet<String> = self.plan.objects.keys().cloned().collect();
        self.meshes.retain(|k, _| keys.contains(k));
        self.pending.retain(|k| keys.contains(k));
        self.viewer.retain(keys.iter().filter(|k| self.meshes.contains_key(*k)).cloned().collect());
        *self.wanted.lock().unwrap() = keys;
    }

    /// Queue any of `keys` not yet built. Returns true when all are ready.
    fn request_meshes<'a>(&mut self, keys: impl IntoIterator<Item = &'a String>) -> bool {
        let mut ready = true;
        for k in keys {
            if self.meshes.contains_key(k) {
                continue;
            }
            ready = false;
            if self.pending.insert(k.clone()) {
                if let Some(obj) = self.plan.objects.get(k) {
                    let _ = self.jobs.send(obj.clone());
                }
            }
        }
        ready
    }

    /// Build any missing meshes right now (used for export).
    fn ensure_meshes_now(&mut self, keys: &[String]) {
        for k in keys {
            if !self.meshes.contains_key(k) {
                if let Some(obj) = self.plan.objects.get(k) {
                    self.meshes.insert(k.clone(), Arc::new(obj.build_mesh()));
                }
            }
        }
    }

    /// The 3MF items for plate `i`. Its meshes must already be built.
    fn plate_items(&self, i: usize) -> Vec<threemf::Item<'_>> {
        self.plan.plates[i]
            .items
            .iter()
            .map(|it| {
                let obj = &self.plan.objects[&it.data.key];
                threemf::Item {
                    name: &obj.name,
                    mesh: &self.meshes[&it.data.key],
                    key: &it.data.key,
                    x: it.x,
                    y: it.y,
                    rot: it.rot,
                    depth: obj.d,
                }
            })
            .collect()
    }

    fn plate_3mf(&mut self, i: usize) -> std::io::Result<Vec<u8>> {
        let keys: Vec<String> = self.plan.plates[i].items.iter().map(|it| it.data.key.clone()).collect();
        self.ensure_meshes_now(&keys);
        threemf::write_3mf(&self.plate_items(i), &self.plan.plates[i].name)
    }

    /// Every plate in one 3MF.
    fn project_3mf(&mut self) -> std::io::Result<Vec<u8>> {
        let keys: Vec<String> = self.plan.plates.iter().flat_map(|p| &p.items).map(|it| it.data.key.clone()).collect();
        self.ensure_meshes_now(&keys);
        let plates: Vec<threemf::PlateItems> =
            (0..self.plan.plates.len()).map(|i| threemf::PlateItems { name: &self.plan.plates[i].name, items: self.plate_items(i) }).collect();
        threemf::write_project_3mf(&plates, self.plan.bed, "Gridfinity")
    }

    fn save_project(&mut self) {
        let Some(path) = rfd::FileDialog::new().set_file_name("gridfinity.3mf").add_filter("3MF", &["3mf"]).save_file() else { return };
        self.status = match self.project_3mf().and_then(|d| std::fs::write(&path, d)) {
            Ok(()) => format!("Saved {}", path.display()),
            Err(e) => format!("Couldn't save: {e}"),
        };
    }

    /// Write every plate to one 3MF in the temp folder and open it in Bambu Studio.
    fn open_in_bambu(&mut self) {
        let dir = std::env::temp_dir().join("gridfinity-planner");
        // A new name each time: the slicer may still have the last one open.
        let stamp = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0);
        let path = dir.join(format!("gridfinity-{stamp}.3mf"));
        let written = std::fs::create_dir_all(&dir).and_then(|_| self.project_3mf()).and_then(|d| std::fs::write(&path, d));
        self.status = match written {
            Err(e) => format!("Couldn't write the 3MF: {e}"),
            Ok(()) => match bambu::open(&path) {
                Ok(msg) => msg,
                Err(e) => format!("{e}. The file is at {}", path.display()),
            },
        };
    }

    fn file_name(&self, i: usize) -> String {
        let name: String = self.plan.plates[i]
            .name
            .to_lowercase()
            .chars()
            .map(|c| if c.is_ascii_alphanumeric() { c } else { '-' })
            .collect();
        let name = name.split('-').filter(|s| !s.is_empty()).collect::<Vec<_>>().join("-");
        format!("gridfinity-{name}.3mf")
    }

    fn export_plate(&mut self, i: usize) {
        let Some(path) = rfd::FileDialog::new().set_file_name(self.file_name(i)).add_filter("3MF", &["3mf"]).save_file() else { return };
        self.status = match self.plate_3mf(i).and_then(|d| std::fs::write(&path, d)) {
            Ok(()) => format!("Saved {}", path.display()),
            Err(e) => format!("Couldn't save: {e}"),
        };
    }

    fn export_all_to(&mut self, dir: &Path) -> std::io::Result<usize> {
        for i in 0..self.plan.plates.len() {
            let data = self.plate_3mf(i)?;
            std::fs::write(dir.join(self.file_name(i)), data)?;
        }
        Ok(self.plan.plates.len())
    }

    fn export_all(&mut self) {
        let Some(dir) = rfd::FileDialog::new().set_title("Choose a folder for the 3MF files").pick_folder() else { return };
        self.status = match self.export_all_to(&dir) {
            Ok(n) => format!("Saved {n} plate file{} to {}", if n == 1 { "" } else { "s" }, dir.display()),
            Err(e) => format!("Couldn't save: {e}"),
        };
    }

    // ------------------------------------------------------------------ settings panel

    fn settings_panel(&mut self, ui: &mut Ui) -> bool {
        let before = self.settings.clone();
        let s = &mut self.settings;
        fn mm(v: &mut f64, lo: f64, hi: f64) -> DragValue<'_> {
            DragValue::new(v).range(lo..=hi).speed(1.0).suffix(" mm")
        }

        section(ui, "Drawer");
        egui::Grid::new("drawer").num_columns(2).spacing([12.0, 6.0]).show(ui, |ui| {
            ui.label("Width (left–right)");
            ui.add(mm(&mut s.drawer_w, 42.0, 5000.0));
            ui.end_row();
            ui.label("Depth (front–back)");
            ui.add(mm(&mut s.drawer_d, 42.0, 5000.0));
            ui.end_row();
            ui.label("Fit tolerance").on_hover_text("Total clearance per axis, so the baseplate drops in easily");
            ui.add(DragValue::new(&mut s.tolerance).range(0.0..=20.0).speed(0.1).suffix(" mm"));
            ui.end_row();
        });

        section(ui, "Grid");
        egui::Grid::new("grid").num_columns(2).spacing([12.0, 6.0]).show(ui, |ui| {
            ui.label("Units across");
            units(ui, &mut s.units_x);
            ui.end_row();
            ui.label("Units deep");
            units(ui, &mut s.units_y);
            ui.end_row();
        });
        let l = &self.plan.layout;
        if !l.ax.segs.is_empty() {
            let f = |a: &gridfinity_core::layout::Axis| format!("{}{}", a.units, if a.half { "½" } else { "" });
            ui.label(
                RichText::new(format!(
                    "{} × {} units · baseplate {:.1} × {:.1} mm · {} piece{}",
                    f(&l.ax),
                    f(&l.ay),
                    l.width,
                    l.depth,
                    l.pieces.len(),
                    if l.pieces.len() == 1 { "" } else { "s" }
                ))
                .weak(),
            );
        }

        section(ui, "Leftover space");
        egui::Grid::new("pad").num_columns(2).spacing([12.0, 6.0]).show(ui, |ui| {
            ui.label("Grid sits at");
            align_combo(ui, "ax", &mut s.align_x, ["Left (pad right)", "Centre (pad both)", "Right (pad left)"]);
            ui.end_row();
            ui.label("");
            align_combo(ui, "ay", &mut s.align_y, ["Front (pad back)", "Centre (pad both)", "Back (pad front)"]);
            ui.end_row();
            ui.label("Skip padding under").on_hover_text("Strips thinner than this aren't worth printing; they are left as a gap");
            ui.add(DragValue::new(&mut s.min_pad).range(0.0..=40.0).speed(0.1).suffix(" mm"));
            ui.end_row();
        });
        ui.checkbox(&mut s.half_cells, "Fill gaps ≥ 21 mm with half-size cells");
        ui.label(RichText::new("Padding is printed as solid strips joined to the edge pieces, so the baseplate fills the drawer and can't slide around.").weak().small());

        section(ui, "Baseplate");
        egui::Grid::new("bp").num_columns(2).spacing([12.0, 6.0]).show(ui, |ui| {
            ui.label("Style");
            ComboBox::from_id_salt("floor")
                .selected_text(match s.bp_floor as i32 {
                    0 => "Light (open frame)",
                    1 => "Solid floor +1 mm",
                    _ => "Solid floor +2 mm",
                })
                .show_ui(ui, |ui| {
                    ui.selectable_value(&mut s.bp_floor, 0.0, "Light (open frame)");
                    ui.selectable_value(&mut s.bp_floor, 1.0, "Solid floor +1 mm");
                    ui.selectable_value(&mut s.bp_floor, 2.0, "Solid floor +2 mm");
                });
            ui.end_row();
        });
        ui.checkbox(&mut s.include_baseplate, "Include baseplate in output");

        section(ui, "Printer");
        egui::Grid::new("printer").num_columns(2).spacing([12.0, 6.0]).show(ui, |ui| {
            ui.label("Model");
            ComboBox::from_id_salt("printer").selected_text(s.printer.name()).width(220.0).show_ui(ui, |ui| {
                for p in Printer::ALL {
                    ui.selectable_value(&mut s.printer, p, p.name());
                }
            });
            ui.end_row();
            let custom = s.printer == Printer::Custom;
            ui.label("Bed size");
            ui.add_enabled_ui(custom, |ui| {
                ui.horizontal(|ui| {
                    if !custom {
                        (s.bed_w, s.bed_d) = s.printer.bed().unwrap();
                    }
                    ui.add(mm(&mut s.bed_w, 50.0, 2000.0));
                    ui.label("×");
                    ui.add(mm(&mut s.bed_d, 50.0, 2000.0));
                });
            });
            ui.end_row();
            ui.label("Edge margin");
            ui.add(mm(&mut s.bed_margin, 0.0, 50.0));
            ui.end_row();
        });

        section(ui, "Bins");
        let mut remove = None;
        egui::Grid::new("bins").num_columns(8).spacing([3.0, 4.0]).striped(true).show(ui, |ui| {
            for h in ["W", "D", "H", "Split", "Lip", "Mag", "Qty", ""] {
                ui.label(RichText::new(h).strong());
            }
            ui.end_row();
            for (i, e) in s.bins.iter_mut().enumerate() {
                let b = &mut e.spec;
                ui.spacing_mut().interact_size.x = 30.0;
                ui.add(DragValue::new(&mut b.ux).range(1..=20)).on_hover_text("Width in grid units");
                ui.add(DragValue::new(&mut b.uy).range(1..=20)).on_hover_text("Depth in grid units");
                ui.add(DragValue::new(&mut b.uz).range(1..=30)).on_hover_text("Height in 7 mm units");
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 2.0;
                    ui.add(DragValue::new(&mut b.div_x).range(1..=20));
                    ui.label("×");
                    ui.add(DragValue::new(&mut b.div_y).range(1..=20));
                })
                .response
                .on_hover_text("Compartments across × deep");
                ui.checkbox(&mut b.lip, "").on_hover_text("Stacking lip");
                ui.checkbox(&mut b.magnets, "").on_hover_text("6 × 2 mm magnet holes");
                ui.add(DragValue::new(&mut e.qty).range(0..=200));
                if ui.small_button("x").on_hover_text("Remove").clicked() {
                    remove = Some(i);
                }
                ui.end_row();
            }
        });
        if let Some(i) = remove {
            s.bins.remove(i);
        }
        if ui.button("+ Add bin").clicked() {
            let next = s.bins.last().copied().unwrap_or(BinEntry {
                spec: BinSpec { ux: 1, uy: 1, uz: 3, div_x: 1, div_y: 1, lip: true, magnets: false },
                qty: 1,
            });
            s.bins.push(next);
        }
        ui.checkbox(&mut s.separate_plates, "Keep bins and baseplates on separate plates");
        ui.add_space(12.0);
        if ui.button("Reset to defaults").clicked() {
            *s = Settings::default();
        }
        self.settings != before
    }

    // ------------------------------------------------------------------ main views

    fn layout_tab(&mut self, ui: &mut Ui) {
        let h = (ui.available_height() - 200.0).max(300.0);
        view2d::drawer_layout(ui, &self.plan, (self.settings.drawer_w, self.settings.drawer_d), h);
        ui.add_space(8.0);
        egui::Grid::new("pieces").num_columns(4).spacing([24.0, 4.0]).striped(true).show(ui, |ui| {
            for h in ["Piece", "Size", "Cells", "Padding"] {
                ui.label(RichText::new(h).strong());
            }
            ui.end_row();
            for (i, p) in self.plan.layout.pieces.iter().enumerate() {
                ui.label(RichText::new(&p.label).strong().color(view2d::piece_colour(i)));
                ui.label(format!("{:.1} × {:.1} mm", p.w, p.d));
                ui.label(p.cell_count().to_string());
                let pads: Vec<String> = p.cols.iter().chain(&p.rows).filter(|s| s.is_pad()).map(|s| format!("{:.1} mm", s.size)).collect();
                ui.label(if pads.is_empty() { "–".to_string() } else { pads.join(", ") });
                ui.end_row();
            }
        });
        let (ax, ay) = (&self.plan.layout.ax, &self.plan.layout.ay);
        if ax.gap > 0.01 || ay.gap > 0.01 {
            ui.label(RichText::new(format!("Unfilled gap: {:.1} mm across, {:.1} mm deep (plus the fit tolerance).", ax.gap, ay.gap)).weak());
        }
    }

    fn plates_tab(&mut self, ui: &mut Ui) {
        if self.plan.plates.is_empty() {
            ui.label("Nothing to print yet.");
            return;
        }
        let card_w = 300.0;
        let cols = ((ui.available_width() / (card_w + 40.0)).floor() as usize).max(1);
        let mut export = None;
        egui::Grid::new("plates").spacing([16.0, 16.0]).show(ui, |ui| {
            for (i, plate) in self.plan.plates.iter().enumerate() {
                egui::Frame::group(ui.style()).inner_margin(10.0).show(ui, |ui| ui.vertical(|ui| {
                    ui.set_width(card_w);
                    ui.horizontal(|ui| {
                        ui.label(RichText::new(&plate.name).strong());
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            if ui.button("Save 3MF…").clicked() {
                                export = Some(i);
                            }
                        });
                    });
                    view2d::plate(ui, &self.plan, plate, card_w);
                    let mut counts: Vec<(String, usize)> = Vec::new();
                    for it in &plate.items {
                        let n = &self.plan.objects[&it.data.key].name;
                        match counts.iter_mut().find(|(k, _)| k == n) {
                            Some(c) => c.1 += 1,
                            None => counts.push((n.clone(), 1)),
                        }
                    }
                    for (n, c) in counts {
                        ui.label(RichText::new(format!("{c} × {n}")).small().weak());
                    }
                }));
                if (i + 1) % cols == 0 {
                    ui.end_row();
                }
            }
        });
        if let Some(i) = export {
            self.export_plate(i);
        }
    }

    fn preview_tab(&mut self, ui: &mut Ui) {
        let mut choices: Vec<(View3d, String)> = Vec::new();
        if self.settings.include_baseplate && !self.plan.layout.pieces.is_empty() {
            choices.push((View3d::Assembled, "Assembled baseplate".into()));
        }
        for (i, p) in self.plan.plates.iter().enumerate() {
            choices.push((View3d::Plate(i), p.name.clone()));
        }
        for o in self.plan.objects.values().filter(|o| o.is_bin()) {
            choices.push((View3d::Object(o.key.clone()), o.name.clone()));
        }
        if !choices.iter().any(|(v, _)| *v == self.view3d) {
            if let Some((v, _)) = choices.first() {
                self.view3d = v.clone();
            }
        }
        ui.horizontal(|ui| {
            ui.label("Show");
            let current = choices.iter().find(|(v, _)| *v == self.view3d).map(|(_, n)| n.clone()).unwrap_or_default();
            ComboBox::from_id_salt("view3d").selected_text(current).width(260.0).show_ui(ui, |ui| {
                for (v, n) in &choices {
                    ui.selectable_value(&mut self.view3d, v.clone(), n);
                }
            });
        });

        // Work out what to draw.
        struct Want {
            key: String,
            x: f64,
            y: f64,
            rot: bool,
            colour: Color32,
        }
        let mut want = Vec::new();
        let mut floor = None;
        let frame_key;
        match &self.view3d {
            View3d::Assembled => {
                frame_key = "assembled".to_string();
                let gap = 1.5; // exploded slightly so the split lines show
                let (ox, oy) = self.plan.offset;
                for (i, p) in self.plan.layout.pieces.iter().enumerate() {
                    let key = format!("{}|f{}", p.key(), self.settings.bp_floor);
                    want.push(Want { key, x: ox + p.x + p.ci as f64 * gap, y: oy + p.y + p.ri as f64 * gap, rot: false, colour: view2d::piece_colour(i) });
                }
            }
            View3d::Plate(i) => {
                frame_key = format!("plate{i}");
                let (bw, bd) = self.plan.bed;
                floor = Some((egui::Rect::from_min_size(egui::pos2(0.0, 0.0), egui::vec2(bw as f32, bd as f32)), [0.86, 0.85, 0.82]));
                if let Some(pl) = self.plan.plates.get(*i) {
                    for it in &pl.items {
                        let colour = if it.data.is_bin {
                            view2d::BIN_COLOUR
                        } else {
                            view2d::piece_colour(self.plan.layout.pieces.iter().position(|p| p.label == it.data.label).unwrap_or(0))
                        };
                        want.push(Want { key: it.data.key.clone(), x: it.x, y: it.y, rot: it.rot, colour });
                    }
                }
            }
            View3d::Object(k) => {
                frame_key = format!("obj{k}");
                want.push(Want { key: k.clone(), x: 0.0, y: 0.0, rot: false, colour: view2d::BIN_COLOUR });
            }
        }
        let keys: Vec<String> = want.iter().map(|w| w.key.clone()).collect();
        if !self.request_meshes(&keys) {
            let done = keys.iter().filter(|k| self.meshes.contains_key(*k)).count();
            ui.centered_and_justified(|ui| {
                ui.horizontal(|ui| {
                    ui.spinner();
                    ui.label(format!("Building models… {done} of {}", keys.len()));
                });
            });
            return;
        }
        let instances = want
            .into_iter()
            .map(|w| {
                let obj = &self.plan.objects[&w.key];
                let c = w.colour;
                Instance {
                    mesh: self.meshes[&w.key].clone(),
                    x: w.x as f32,
                    y: w.y as f32,
                    rot: w.rot,
                    depth: obj.d as f32,
                    colour: [c.r() as f32 / 255.0, c.g() as f32 / 255.0, c.b() as f32 / 255.0],
                    key: w.key,
                }
            })
            .collect();
        self.viewer.show(ui, &frame_key, instances, floor);
    }
}

fn section(ui: &mut Ui, title: &str) {
    ui.add_space(14.0);
    ui.label(RichText::new(title).strong().size(15.0));
    ui.add_space(2.0);
}

fn units(ui: &mut Ui, v: &mut u32) {
    ui.horizontal(|ui| {
        let mut auto = *v == 0;
        if ui.checkbox(&mut auto, "max").changed() {
            *v = if auto { 0 } else { 1 };
        }
        if *v > 0 {
            ui.add(DragValue::new(v).range(1..=100));
        }
    });
}

fn align_combo(ui: &mut Ui, id: &str, v: &mut Align, labels: [&str; 3]) {
    let opts = [Align::Start, Align::Center, Align::End];
    let idx = opts.iter().position(|a| a == v).unwrap_or(0);
    ComboBox::from_id_salt(id).selected_text(labels[idx]).width(180.0).show_ui(ui, |ui| {
        for (a, l) in opts.iter().zip(labels) {
            ui.selectable_value(v, *a, l);
        }
    });
}

impl eframe::App for App {
    fn ui(&mut self, ui: &mut Ui, _frame: &mut eframe::Frame) {
        let ctx = &ui.ctx().clone();
        while let Ok((key, mesh)) = self.done.try_recv() {
            self.pending.remove(&key);
            // A build that finished after the plan moved on isn't needed.
            if self.plan.objects.contains_key(&key) {
                self.meshes.insert(key, mesh);
            }
        }
        if let Some(mut run) = self.shots.take() {
            run.step(self, ctx);
            self.shots = Some(run);
        }

        egui::Panel::bottom("footer").show(ui, |ui| {
            ui.add_space(6.0);
            ui.horizontal(|ui| {
                let n = self.plan.plates.len();
                if ui
                    .add_enabled(n > 0, egui::Button::new(RichText::new("Open in Bambu Studio").strong()))
                    .on_hover_text("Puts every plate in one 3MF and opens it in Bambu Studio")
                    .clicked()
                {
                    self.open_in_bambu();
                }
                if ui
                    .add_enabled(n > 0, egui::Button::new("Save as one 3MF…"))
                    .on_hover_text("Saves every plate, laid out side by side, in a single 3MF file")
                    .clicked()
                {
                    self.save_project();
                }
                if ui
                    .add_enabled(n > 0, egui::Button::new(format!("Export {n} plate files…")))
                    .on_hover_text("Saves one 3MF per print plate into a folder you choose")
                    .clicked()
                {
                    self.export_all();
                }
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    ui.label(&self.status);
                });
            });
            ui.add_space(4.0);
        });

        let mut changed = false;
        egui::Panel::left("settings").resizable(false).exact_size(410.0).show(ui, |ui| {
            egui::ScrollArea::vertical().show(ui, |ui| {
                changed = self.settings_panel(ui);
                ui.add_space(20.0);
            });
        });
        if changed {
            self.set_plan(make_plan(&self.settings));
            self.status.clear();
        }

        egui::CentralPanel::default().show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.selectable_value(&mut self.tab, Tab::Layout, RichText::new("Drawer layout").size(15.0));
                ui.selectable_value(&mut self.tab, Tab::Plates, RichText::new("Print plates").size(15.0));
                ui.selectable_value(&mut self.tab, Tab::Preview, RichText::new("3D preview").size(15.0));
            });
            ui.separator();
            for w in &self.plan.warnings {
                ui.colored_label(Color32::from_rgb(0xa0, 0x50, 0x00), format!("⚠ {w}"));
            }
            match self.tab {
                Tab::Layout => {
                    egui::ScrollArea::vertical().show(ui, |ui| self.layout_tab(ui));
                }
                Tab::Plates => {
                    egui::ScrollArea::vertical().show(ui, |ui| self.plates_tab(ui));
                }
                Tab::Preview => self.preview_tab(ui),
            }
        });
    }

    fn save(&mut self, storage: &mut dyn eframe::Storage) {
        if self.shots.is_none() {
            eframe::set_value(storage, SETTINGS_KEY, &self.settings);
        }
    }
}

// ---------------------------------------------------------------------- screenshots

/// With GRIDFINITY_SCREENSHOTS=<dir>, steps through the views, saves a PNG of
/// each and exports every plate's 3MF into <dir>, then quits. Used for checks.
struct ScreenshotRun {
    dir: PathBuf,
    step: usize,
    frames: u32,
    waiting: Option<Arc<Mutex<Option<Arc<egui::ColorImage>>>>>,
}

impl ScreenshotRun {
    fn new(dir: PathBuf) -> Self {
        let _ = std::fs::create_dir_all(&dir);
        ScreenshotRun { dir, step: 0, frames: 0, waiting: None }
    }

    fn step(&mut self, app: &mut App, ctx: &egui::Context) {
        let last_plate = app.plan.plates.len().saturating_sub(1);
        let first_bin = app.plan.objects.values().find(|o| o.is_bin()).map(|o| o.key.clone());
        let steps: Vec<(&str, Tab, View3d)> = vec![
            ("layout", Tab::Layout, View3d::Assembled),
            ("plates", Tab::Plates, View3d::Assembled),
            ("3d-assembled", Tab::Preview, View3d::Assembled),
            ("3d-plate", Tab::Preview, View3d::Plate(last_plate)),
            ("3d-bin", Tab::Preview, first_bin.map(View3d::Object).unwrap_or(View3d::Assembled)),
        ];
        ctx.request_repaint();
        if let Some(slot) = &self.waiting {
            let img = slot.lock().unwrap().take();
            if let Some(img) = img {
                let path = self.dir.join(format!("{}.png", steps[self.step].0));
                let buf: Vec<u8> = img.pixels().iter().flat_map(|c| c.to_array()).collect();
                let _ = image::save_buffer(&path, &buf, img.resolution()[0] as u32, img.resolution()[1] as u32, image::ColorType::Rgba8);
                self.waiting = None;
                self.step += 1;
                self.frames = 0;
            }
            return;
        }
        if self.step >= steps.len() {
            if self.step > steps.len() {
                return;
            }
            self.step += 1;
            match app.export_all_to(&self.dir) {
                Ok(n) => eprintln!("exported {n} plates"),
                Err(e) => eprintln!("export failed: {e}"),
            }
            match app.project_3mf().and_then(|d| std::fs::write(self.dir.join("gridfinity-all-plates.3mf"), d)) {
                Ok(()) => eprintln!("exported all plates as one 3MF"),
                Err(e) => eprintln!("single-file export failed: {e}"),
            }
            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
            return;
        }
        let (_, tab, view) = &steps[self.step];
        app.tab = *tab;
        app.view3d = view.clone();
        self.frames += 1;
        if app.pending.is_empty() && self.frames > 8 {
            let slot = Arc::new(Mutex::new(None));
            let s2 = slot.clone();
            ctx.request_screenshot(move |img| *s2.lock().unwrap() = Some(img));
            self.waiting = Some(slot);
        }
    }
}
