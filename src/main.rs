#![windows_subsystem = "windows"]
mod assay;
mod column;
mod drawing;
mod dynamics;
mod energy;
mod inspector;
mod materials;
mod pdf;
mod ribbon;
mod studies;
mod workbench;
mod ui {
    #[cfg(feature = "ui-check")]
    pub mod check;
    pub mod theme;
}
use ui::theme::{self, *};
use workbench::{LayoutState, Pane};

use drawing::*;
use eframe::egui::*;
use flowsim::*;
use std::{
    io::Write,
    path::{Path, PathBuf},
    time::SystemTime,
};

fn app_icon() -> IconData {
    eframe::icon_data::from_png_bytes(include_bytes!("../app_icon.png")).expect("app icon")
}

fn main() -> eframe::Result {
    let viewport = ViewportBuilder::default()
        .with_icon(app_icon())
        .with_inner_size([1280., 720.])
        .with_min_inner_size([980., 660.])
        .with_title(concat!("OpenFLOSIM   v", env!("CARGO_PKG_VERSION")));
    #[cfg(feature = "ui-check")]
    let viewport = if let Some(size) = ui::check::size() {
        viewport
            .with_decorations(false)
            .with_inner_size(size)
            .with_position([0., 0.])
    } else {
        viewport
    };
    eframe::run_native(
        "OpenFLOSIM",
        eframe::NativeOptions {
            viewport,
            // Keep at most one queued frame during resize and disclosure animations.
            // AutoNoVsync prefers mailbox and falls back on unsupported devices.
            wgpu_options: eframe::egui_wgpu::WgpuConfiguration {
                surface: eframe::egui_wgpu::SurfaceConfig {
                    present_mode: eframe::wgpu::PresentMode::AutoNoVsync,
                    ..eframe::egui_wgpu::SurfaceConfig::LOW_LATENCY
                },
                ..Default::default()
            },
            ..Default::default()
        },
        Box::new(|cc| {
            theme::install(&cc.egui_ctx);
            let mut app = App::default();
            #[cfg(feature = "ui-check")]
            if ui::check::size().is_some() {
                app.start(Project::air_example(), None);
                app.run(true);
                app.snapshot.clone_from(&app.p);
                return Ok(Box::new(app));
            }
            if let Some(arg) = std::env::args_os().nth(1) {
                app.open(arg.into());
            }
            Ok(Box::new(app))
        }),
    )
}
const HOME: [&str; 12] = [
    "New flowsheet",
    "Open project…",
    "Example   /   Water mixer",
    "Example   /   Pump and valve",
    "Example   /   Distillation",
    "Worksheet   /   Methanol",
    "Example   /   Recycle & purge",
    "Example   /   Membrane solids",
    "Example   /   Tank dynamics",
    "Example   /   Humid air recycle",
    "Example   /   Hydrocarbon flash",
    "Example   /   Cooling water P&ID",
];
struct Preview {
    index: usize,
    project: Project,
    drawing: [Drawing; 3],
}
impl Preview {
    fn build(i: usize) -> Self {
        let mut p = match i {
            3 => Project::pump_example(),
            4 => Project::column_example(),
            5 => Project::worksheet(),
            6 => Project::loop_example(),
            7 => Project::membrane_example(),
            8 => dynamics::example(),
            9 => Project::air_example(),
            10 => Project::flash_example(),
            11 => serde_json::from_slice(include_bytes!("../examples/CW-001.ofsim"))
                .expect("Cooling water example"),
            _ => Project::example(),
        };
        sync_geometry(&mut p, 0);
        let result = solve(&p);
        let drawing = std::array::from_fn(|view| diagram(&p, &result, view, true));
        Self {
            index: i,
            project: p,
            drawing,
        }
    }
}
#[derive(Default)]
struct App {
    preview: Option<Box<Preview>>,
    preview_view: usize,
    #[cfg(feature = "ui-check")]
    probe: ui::check::Check,
    dynamics: dynamics::Panel,
    advanced: bool,
    studies: studies::Panel,
    energy: energy::Panel,
    assay: assay::Panel,
    column: column::Panel,
    paused: bool,
    ribbon: ribbon::Ribbon,
    restored: bool,
    p: Project,
    r: Solution,
    path: Option<PathBuf>,
    active: bool,
    dirty: bool,
    running: bool,
    selected: Option<Item>,
    place: Option<Kind>,
    place_variant: Variant,
    equipment_search: String,
    equipment_family: Option<Kind>,
    drag: Option<Drag>,
    wire: Option<Drag>,
    view: usize,
    fluids: bool,
    dock: LayoutState,
    materials: materials::Panel,
    grid: bool,
    scale: bool,
    snap_grid: bool,
    no_focus: bool,
    focus: Option<Item>,
    no_level: bool,
    threshold: f32,

    fit: bool,
    origin: Vec2,
    z: f32,
    hide_values: bool,
    notice: String,
    stamp: String,
    history: Vec<String>,

    calc: bool,
    search: String,
    pending: Option<Action>,
    snapshot: Project,
    undo: Vec<Project>,
    redo: Vec<Project>,
    editing: bool,
}
#[derive(Clone, Copy)]
enum Drag {
    Move(usize, Vec2),
    Connect(usize, bool),
    Loose(usize),
    Bend(usize),
    Note(usize, Vec2),
    Pan,
}
enum Action {
    Home,
    Close,
}
fn heading(ui: &mut Ui, t: &str) {
    ui.add_space(4.);
    ui.label(theme::title(t));
    ui.separator();
}
fn button(ui: &mut Ui, t: &str, c: Color32) -> bool {
    ui.add(
        Button::new(RichText::new(t).strong().color(CANVAS))
            .fill(c)
            .min_size(vec2(68., 28.)),
    )
    .clicked()
}
fn recent_path() -> PathBuf {
    static PATH: std::sync::OnceLock<PathBuf> = std::sync::OnceLock::new();
    PATH.get_or_init(|| {
        #[cfg(feature = "ui-check")]
        if ui::check::size().is_some() {
            return std::env::current_exe()
                .unwrap()
                .with_file_name("recent.json");
        }
        let folder = std::env::var_os("LOCALAPPDATA")
            .map(PathBuf::from)
            .unwrap_or_else(std::env::temp_dir)
            .join("OpenFLOSIM");
        let _ = std::fs::create_dir_all(&folder);
        folder.join("recent.json")
    })
    .clone()
}
fn recent() -> Vec<PathBuf> {
    std::fs::read(recent_path())
        .ok()
        .and_then(|s| serde_json::from_slice(&s).ok())
        .unwrap_or_default()
}
fn remember(path: &Path) {
    let mut files = recent();
    files.retain(|p| p != path);
    files.insert(0, path.into());
    files.truncate(5);
    if let Ok(data) = serde_json::to_vec(&files) {
        let _ = write_file(&recent_path(), &data);
    }
}
fn write_file(path: &Path, data: &[u8]) -> std::io::Result<()> {
    let mut f = tempfile::NamedTempFile::new_in(path.parent().unwrap_or(Path::new(".")))?;
    f.write_all(data)?;
    f.as_file().sync_all()?;
    f.persist(path)?;
    Ok(())
}
impl App {
    fn title(&self) -> String {
        self.path
            .as_ref()
            .and_then(|p| p.file_stem())
            .map(|p| p.to_string_lossy().into_owned())
            .unwrap_or_else(|| "Untitled".into())
    }
    fn settings(&self) -> (bool, bool, f32, bool, bool, bool) {
        (
            self.no_focus,
            self.no_level,
            self.threshold,
            self.grid,
            self.snap_grid,
            self.scale,
        )
    }
    fn start(&mut self, mut p: Project, path: Option<PathBuf>) {
        sync_geometry(&mut p, 0);
        *self = Self {
            advanced: self.advanced,
            snapshot: p.clone(),
            p,
            path,
            active: true,
            fit: true,
            z: 1.,
            ..Self::default()
        };
        if let Ok(mode) = std::fs::read_to_string(recent_path().with_file_name("workspace.txt")) {
            self.advanced = mode == "advanced";
        }
        if let Some(value) = std::fs::read(recent_path().with_file_name("settings.json"))
            .ok()
            .and_then(|bytes| serde_json::from_slice(&bytes).ok())
        {
            (
                self.no_focus,
                self.no_level,
                self.threshold,
                self.grid,
                self.snap_grid,
                self.scale,
            ) = value;
        }
    }
    fn open(&mut self, path: PathBuf) {
        match std::fs::read(&path)
            .map_err(|e| e.to_string())
            .and_then(|b| serde_json::from_slice::<Project>(&b).map_err(|e| e.to_string()))
        {
            Ok(p) if p.valid() => {
                remember(&path);
                self.start(p, Some(path));
                let next = solve(&self.p);
                if !next.failed() {
                    self.accept_solution(next, true);
                    self.snapshot.clone_from(&self.p);
                }
            }
            Ok(_) => self.notice = "Invalid connection or position in file.".into(),
            Err(e) => self.notice = format!("Could not open project. {e}"),
        }
    }
    fn save(&mut self, copy: bool) -> bool {
        let Some(path) = self.path.clone().filter(|_| !copy).or_else(|| {
            rfd::FileDialog::new()
                .add_filter("OpenFLOSIM", &["ofsim"])
                .set_file_name(format!("{}.ofsim", self.title()))
                .save_file()
        }) else {
            return false;
        };
        match write_file(&path, &serde_json::to_vec_pretty(&self.p).unwrap()) {
            Ok(()) => {
                remember(&path);
                self.path = Some(path);
                self.dirty = false;
                self.notice = "Project saved".into();
                true
            }
            Err(e) => {
                self.notice = e.to_string();
                false
            }
        }
    }
    fn export(&mut self) {
        if let Some(path) = rfd::FileDialog::new()
            .add_filter("PDF", &["pdf"])
            .set_file_name(format!("{}-{}.pdf", self.title(), VIEWS[self.view]))
            .save_file()
        {
            let d = diagram(&self.p, &self.r, self.view, !self.hide_values);
            self.notice = match write_file(&path, &pdf::render(&d, self.view, &self.title())) {
                Ok(()) => format!("Exported {}", path.display()),
                Err(e) => e.to_string(),
            };
        }
    }
    fn home(&mut self, root: &mut Ui) {
        CentralPanel::default()
            .frame(Frame::new().fill(CHROME))
            .show(root, |ui| {
                let rect = ui.max_rect();
                let offset = (rect.width() - 1030.).max(40.) / 2.;
                ui.painter().rect_filled(
                    Rect::from_min_size(rect.min, vec2(rect.width(), 6.)),
                    0.,
                    BLUE,
                );
                ui.scope_builder(
                    UiBuilder::new().max_rect(
                        rect.shrink2(vec2(offset, ((rect.height() - 560.) / 2.).max(20.))),
                    ),
                    |ui| {
                        ui.label(RichText::new("OpenFLOSIM").size(36.).strong().color(INK));
                        ui.label(
                            RichText::new(concat!(
                                "Chemical process simulator    /    v",
                                env!("CARGO_PKG_VERSION")
                            ))
                            .size(17.)
                            .color(TEAL),
                        );
                        ui.add_space(24.);
                        ui.separator();
                        ui.add_space(14.);
                        ui.horizontal_top(|ui| {
                            ui.allocate_ui_with_layout(
                                vec2(277., 390.),
                                Layout::top_down(Align::Min),
                                |ui| {
                                    ui.set_width(264.);
                                    ScrollArea::vertical()
                                        .max_height(
                                            (ui.ctx().content_rect().height() - 180.).min(545.),
                                        )
                                        .show(ui, |ui| {
                                            for (i, t) in HOME.iter().enumerate() {
                                                if ui
                                                    .add_sized(
                                                        [251., 34.],
                                                        Button::new(
                                                            RichText::new(*t).size(15.).color(
                                                                if i == 0 {
                                                                    Color32::WHITE
                                                                } else {
                                                                    INK
                                                                },
                                                            ),
                                                        )
                                                        .fill(if i == 0 {
                                                            BUTTON
                                                        } else if i
                                                            == self
                                                                .preview
                                                                .as_ref()
                                                                .map_or(2, |p| p.index)
                                                        {
                                                            ACTIVE
                                                        } else {
                                                            PALE
                                                        }),
                                                    )
                                                    .clicked()
                                                {
                                                    match i {
                                                        0 => self.start(Project::default(), None),
                                                        1 => {
                                                            if let Some(path) =
                                                                rfd::FileDialog::new()
                                                                    .add_filter(
                                                                        "OpenFLOSIM",
                                                                        &["ofsim"],
                                                                    )
                                                                    .pick_file()
                                                            {
                                                                self.open(path)
                                                            }
                                                        }
                                                        _ => {
                                                            if i == 11 {
                                                                self.preview_view = 2;
                                                            }
                                                            self.preview =
                                                                Some(Box::new(Preview::build(i)))
                                                        }
                                                    }
                                                }
                                            }
                                            ui.add_space(6.);
                                            heading(ui, "Recent projects");
                                            let paths = recent();
                                            if paths.is_empty() {
                                                ui.weak("No recent files");
                                            }
                                            for path in paths.into_iter().take(3) {
                                                if ui
                                                    .link(
                                                        path.file_name()
                                                            .unwrap_or_default()
                                                            .to_string_lossy(),
                                                    )
                                                    .on_hover_text(path.display().to_string())
                                                    .clicked()
                                                {
                                                    self.open(path);
                                                }
                                            }
                                            ui.colored_label(RED, &self.notice);
                                        });
                                },
                            );
                            ui.add_space(25.);
                            ui.vertical(|ui| {
                                let preview = self
                                    .preview
                                    .get_or_insert_with(|| Box::new(Preview::build(2)));
                                let i = preview.index;
                                ui.label(RichText::new(HOME[i]).size(19.).strong());
                                ui.horizontal(|ui| {
                                    for (k, v) in VIEWS.iter().enumerate() {
                                        ui.selectable_value(&mut self.preview_view, k, *v);
                                    }
                                    ui.separator();
                                    ui.weak(format!(
                                        "{} units   /   {} streams",
                                        preview.project.units.len(),
                                        preview.project.streams.len()
                                    ));
                                });
                                let (rect, response) = ui.allocate_exact_size(
                                    vec2(ui.available_width(), 300.),
                                    Sense::click(),
                                );
                                ui.painter().rect_filled(rect, 3., CANVAS);
                                ui.painter().rect_stroke(
                                    rect,
                                    3.,
                                    Stroke::new(1., LINE),
                                    StrokeKind::Inside,
                                );
                                let d = &preview.drawing[self.preview_view];
                                let b = d.bounds();
                                let z = (rect.width() / b.width()).min(rect.height() / b.height());
                                d.paint(
                                    &ui.painter_at(rect),
                                    rect.center() - b.center().to_vec2() * z,
                                    z,
                                );
                                if ui
                                    .add_sized(
                                        [158., 32.],
                                        Button::new("Open example").fill(BUTTON),
                                    )
                                    .clicked()
                                    || response.clicked()
                                {
                                    let view = self.preview_view;
                                    let p = self.preview.take().unwrap().project;
                                    self.start(p, None);
                                    self.dock.reveal = Some(Pane::view(view));
                                    self.selected =
                                        Some(Item::Unit(if matches!(i, 2 | 8) { 2 } else { 1 }));
                                    self.calc = i == 7;
                                    self.run(true);
                                    if i == 8 {
                                        self.dynamics.open(&self.p, &self.r, self.selected);
                                    }
                                    self.snapshot.clone_from(&self.p);
                                }
                            });
                        });
                    },
                );
            });
    }
    fn tag(&self, i: Item) -> String {
        match i {
            Item::Unit(j) => self.p.units[j].tag.clone(),
            Item::Stream(j) => self.p.streams[j].tag.clone(),
        }
    }
    fn run(&mut self, live: bool) {
        self.accept_solution(solve(&self.p), live);
    }
    fn accept_solution(&mut self, next: Solution, live: bool) {
        self.running = live;
        if live {
            self.paused = false;
        }

        self.notice.clear();

        // Retain the last solved composition even if an edit later opens the graph.
        for (s, x) in self.p.streams.iter_mut().zip(&next.states) {
            if self.p.units[s.from].kind != Kind::Feed {
                if let Some(w) = x.mix {
                    s.mix = w;
                }
            }
        }
        for issue in &self.r.issues {
            if !next
                .issues
                .iter()
                .any(|new| new.message == issue.message && new.targets == issue.targets)
            {
                self.history
                    .push(format!("{}   {}", self.stamp, issue.message));
            }
        }
        self.r = next;
        let now = SystemTime::now()
            .duration_since(SystemTime::UNIX_EPOCH)
            .unwrap_or_default()
            .as_secs();
        self.stamp = format!(
            "{:02}:{:02}:{:02}",
            now / 3600 % 24,
            now / 60 % 60,
            now % 60
        );
    }
    fn select(&mut self, item: Item) {
        self.ribbon.active_note = None;
        self.ribbon.placing_note = false;
        self.selected = Some(item);
        if self.dock.full.is_none() || self.dock.full == Some(Pane::Project) {
            self.dock.reveal = Some(Pane::Properties);
        }
        self.calc = false;
        self.place = None;
    }
    fn remove(&mut self) {
        if let Some(item) = self.selected {
            let result = if self.r.states.is_empty() {
                solve(&self.p)
            } else {
                std::mem::take(&mut self.r)
            };
            for (j, s) in self.p.streams.iter().enumerate() {
                if item != Item::Stream(j)
                    && item != Item::Unit(s.from)
                    && s.to.map(Item::Unit) != Some(item)
                {
                    continue;
                }
                if self.p.units[s.from].kind == Kind::Feed {
                    self.p.units[s.from].detached = Some(s.clone());
                }
                if let Some(dest) = s.to.filter(|i| self.p.units[*i].kind == Kind::Outlet) {
                    let mut saved = s.clone();
                    if let Some(w) = result.states.get(j).and_then(|x| x.mix) {
                        saved.mix = w;
                    }
                    self.p.units[dest].detached = Some(saved);
                }
            }
        }
        self.r = Solution::default();
        self.focus = None;
        self.wire = None;
        self.editing = false;
        let mut indices = vec![None; self.p.streams.len()];
        let mut next = 0;
        for (j, s) in self.p.streams.iter().enumerate() {
            if self.selected == Some(Item::Stream(j))
                || self.selected == Some(Item::Unit(s.from))
                || s.to.is_some_and(|i| self.selected == Some(Item::Unit(i)))
            {
                continue;
            }
            indices[j] = Some(next);
            next += 1;
        }
        self.p.links.retain_mut(|link| {
            let (Some(source), Some(target)) = (indices[link.source], indices[link.target]) else {
                return false;
            };
            link.source = source;
            link.target = target;
            true
        });
        match self.selected.take() {
            Some(Item::Stream(j)) => {
                self.p.streams.remove(j);
            }
            Some(Item::Unit(i)) => {
                self.p.units.remove(i);
                self.p.streams.retain(|s| s.from != i && s.to != Some(i));
                for s in &mut self.p.streams {
                    if s.from > i {
                        s.from -= 1;
                    }
                    if let Some(j) = &mut s.to {
                        if *j > i {
                            *j -= 1;
                        }
                    }
                }
            }
            None => {}
        }
        self.drag = None;
    }
    fn palette(&mut self, ui: &mut Ui) {
        let expanded = self.advanced || self.view == 2;
        let kinds = [
            Kind::Feed,
            Kind::Mixer,
            Kind::Tank,
            Kind::HeatExchanger,
            Kind::Pump,
            Kind::Compressor,
            Kind::Reactor,
            Kind::Valve,
            Kind::Filter,
            Kind::Splitter,
            Kind::Separator,
            Kind::Column,
            Kind::Outlet,
        ];
        ui.add(
            TextEdit::singleline(&mut self.equipment_search)
                .desired_width(ui.available_width())
                .hint_text("Search equipment…"),
        );
        if expanded {
            let label = self
                .equipment_family
                .map(Kind::label)
                .unwrap_or_else(|| "All equipment".to_owned());
            ComboBox::from_id_salt("equipment_family")
                .width(ui.available_width())
                .selected_text(label)
                .show_ui(ui, |ui| {
                    ui.selectable_value(&mut self.equipment_family, None, "All equipment");
                    for k in kinds {
                        if !Variant::choices(k).is_empty() {
                            ui.selectable_value(&mut self.equipment_family, Some(k), k.label());
                        }
                    }
                });
        }
        let query = self.equipment_search.trim().to_lowercase();
        ScrollArea::vertical()
            .id_salt("palette")
            .auto_shrink([false, false])
            .show(ui, |ui| {
                let mut rows = 0;
                let basics = kinds.map(|kind| (kind, Variant::Standard));
                let variants = kinds.into_iter().flat_map(|kind| {
                    Variant::choices(kind)
                        .iter()
                        .map(move |&variant| (kind, variant))
                });
                for (k, variant) in basics.into_iter().chain(variants) {
                    if !expanded && query.is_empty() && variant != Variant::Standard {
                        continue;
                    }
                    let label = variant.label(k);
                    if (expanded && self.equipment_family.is_some_and(|family| family != k))
                        || !(label.to_lowercase().contains(&query)
                            || k.label().to_lowercase().contains(&query))
                    {
                        continue;
                    }
                    rows += 1;
                    let active = self.place == Some(k) && self.place_variant == variant;
                    let (r, resp) = ui.allocate_exact_size(
                        vec2(ui.available_width(), if expanded { 26. } else { 22. }),
                        Sense::click(),
                    );
                    if resp.hovered() || active {
                        ui.painter().rect_filled(r, 2., ACTIVE);
                    }
                    if !ui.is_rect_visible(r) {
                        continue;
                    }
                    let mut icon = Drawing::default();
                    icon.equipment_symbol(k, variant, Pos2::ZERO, false, INK);
                    icon.paint(
                        ui.painter(),
                        r.left_center() + vec2(22., 0.),
                        if expanded { 0.34 } else { 0.29 },
                    );
                    let font = if label.len() > 22 { 12. } else { 14. };
                    ui.painter().text(
                        r.left_center() + vec2(46., 0.),
                        Align2::LEFT_CENTER,
                        &label,
                        FontId::proportional(font),
                        INK,
                    );
                    if resp
                        .on_hover_text(format!("{label}  ·  {} model", k.label()))
                        .clicked()
                    {
                        self.wire = None;
                        self.ribbon.placing_note = false;
                        self.place = if active { None } else { Some(k) };
                        self.place_variant = variant;
                        if self.dock.full == Some(Pane::Equipment) && !active {
                            self.dock.full = None;
                            self.fit = true;
                        }
                    }
                }
                if rows == 0 {
                    ui.weak("No matches in this group.");
                }
            });
    }
    fn explorer(&mut self, ui: &mut Ui) {
        ScrollArea::vertical()
            .auto_shrink([false, false])
            .show(ui, |ui| {
                for (is_unit, n, name) in [
                    (true, self.p.units.len(), "Equipment"),
                    (false, self.p.streams.len(), "Streams"),
                ] {
                    let disclosure = CollapsingHeader::new(format!("{name}  ({n})"));
                    #[cfg(feature = "ui-check")]
                    let disclosure = disclosure.open(self.probe.disclosure);
                    disclosure.id_salt(name).default_open(true).show(ui, |ui| {
                        for j in 0..n {
                            let item = if is_unit {
                                Item::Unit(j)
                            } else {
                                Item::Stream(j)
                            };
                            let name = self.tag(item);
                            let label = if name.trim().is_empty() {
                                match item {
                                    Item::Unit(i) => self.p.units[i].kind.label(),
                                    Item::Stream(i) => format!("Stream {}", i + 1),
                                }
                            } else {
                                name
                            };
                            let mut t = RichText::new(label);
                            if self.r.issues.iter().any(|m| m.targets.contains(&item)) {
                                t = t.color(RED);
                            }
                            if ui
                                .add(
                                    Button::selectable(self.selected == Some(item), t)
                                        .truncate()
                                        .min_size(vec2(0., 23.)),
                                )
                                .clicked()
                            {
                                self.select(item);
                                if !self.no_focus {
                                    self.focus = Some(item);
                                }
                            }
                        }
                    });
                }
            });
    }
    fn bottom(&mut self, root: &mut Ui) {
        Panel::bottom("status").show(root, |ui| {
            ui.horizontal(|ui| {
                let (t, c) = if self.r.failed() {
                    ("Check errors", RED)
                } else if !self.r.issues.is_empty() {
                    ("Partial solution", BLUE)
                } else if self.running {
                    ("Live • Solved", TEAL)
                } else if self.paused {
                    ("Stopped", AMBER)
                } else if self.r.balance.is_some()
                    || (self.p.mass_only && !self.r.states.is_empty())
                {
                    ("Solved", TEAL)
                } else {
                    ("Ready", INK)
                };
                ui.colored_label(c, RichText::new(t).strong());
                ui.separator();
                ui.label(if self.ribbon.placing_note {
                    "Click to place a note   /   Esc to cancel".to_owned()
                } else if self.wire.is_some() {
                    "Click an inlet or empty space to finish the pipe. Esc cancels.".into()
                } else if !self.notice.is_empty() {
                    self.notice.clone()
                } else if let Some(k) = self.place {
                    format!(
                        "Click to place {}   •   Esc cancels",
                        self.place_variant.label(k)
                    )
                } else {
                    "Wheel to zoom    ·    Drag to pan    ·    Double-click a tab to maximise"
                        .into()
                });
            });
        });
    }
    fn console(&mut self, ui: &mut Ui, pane: Pane) {
        ScrollArea::both().auto_shrink([false,false]).show(ui, |ui| {
                if pane==Pane::History {
                    if self.history.is_empty(){ui.weak("No resolved messages.");}
                    for msg in self.history.iter().rev() {
                        ui.label(msg);
                    }
                    return;
                }
                if !self.r.failed() && !self.r.states.is_empty(){
                    let mut focus=None;
                    Grid::new("results").striped(true).spacing(vec2(17.,2.)).show(ui,|ui|{
                        let headers:&[&str]=if self.p.mass_only{&["Stream","Destination","Total flow","Component flows","Composition"]}else{&["Stream","Destination","Total flow","Temperature","Pressure","Enthalpy flow","Velocity","Composition"]};
                        for &t in headers{
                            ui.strong(t);
                        }
                        ui.strong("Mass concentration");ui.end_row();
                        for (j,s) in self.p.streams.iter().enumerate(){
                            let Some(dest)=s.to else{continue};
                            if pane!=Pane::Workbook && self.p.units[dest].kind!=Kind::Outlet {continue}
                            let Some(x)=self.r.states.get(j) else{continue};
                            if ui.link(&s.tag).clicked(){focus=Some(Item::Stream(j));}
                            ui.label(&self.p.units[dest].tag);
                            ui.label(RichText::new(x.mass.map(|m|s.phase_flow(self.p.data,x.mix,m,x.phase_density)).unwrap_or_default()).monospace().color(TEAL));
                            if self.p.mass_only{
                                let w=x.mix.unwrap();
                                ui.label((0..self.p.names.len()).filter(|k|w[*k]>0.).map(|k|format!("{} {}",self.p.names[k],component_flow(s,self.p.data,w,k,x.mass.unwrap()))).collect::<Vec<_>>().join(" / "));
                            }else{
                            ui.colored_label(TEAL,x.temp.map(|t|temperature(s,t)).unwrap_or_else(||"Unknown".into()));
                            ui.label(x.pressure.map(|p|format!("{} abs",quantity(PRESSURE,self.p.display.pressure,p))).unwrap_or_default());
                            ui.label(x.heat().map(|q|quantity(POWER,self.p.display.duty,q)).unwrap_or_default());
                            ui.label(if x.pressure.is_some()&&!x.gas{format!("{:.2} m/s",x.velocity)}else{"Unavailable".into()});}
                            if let Some(w)=x.mix{
                                let (fractions,basis) = if s.mole && self.p.data.molar(w) {
                                    (convert(w,true,self.p.data.mw),"mol")
                                } else {
                                    (w,"wt")
                                };
                                ui.label(self.p.names.iter().zip(fractions).filter(|(_,v)|*v>0.)
                                    .map(|(name,f)|format!("{name} {:.2} {basis}%",f*100.))
                                    .collect::<Vec<_>>().join(" / "));
                            }
                            if let Some(w) = x.mix {
                                if let Some(rho) = x.phase_density.or_else(||s.available_density(self.p.data,w)) {
                                    let values = self.p.names.iter().enumerate()
                                        .filter(|(k, _)| w[*k] > 0.)
                                        .map(|(k, name)| format!("{name} {}", quantity(DENSITY, self.p.display.density, w[k] * rho)))
                                        .collect::<Vec<_>>().join(" / ");
                                    ui.label(values);
                                } else {
                                    ui.weak("Density required");
                                }
                            }
                            ui.end_row();
                        }
                    });
                    if let Some(item)=focus{self.locate(item);}
                }
                if self.p.mass_only && !self.r.failed() && !self.r.states.is_empty(){
                    ui.colored_label(TEAL,"Component balance solved. Pressure and energy calculations are off.");
                }
                if let Some([m, q, w]) = self.r.balance {
                    ui.colored_label(
                        TEAL,
                        format!(
                            "{}     OK     Balance errors (zero means balanced)       Mass  {m:.3e} kg/s       Energy  {q:.3e} kW       Max component  {w:.3e} kg/s",
                            self.stamp
                        ),
                    );
                } else if self.r.issues.is_empty() && self.r.states.is_empty() {
                    ui.weak("Check the flowsheet or run the steady-state solver.");
                }
                let mut jump = None;
                for issue in &self.r.issues {
                    let tags = issue.targets.iter().map(|i| self.tag(*i)).collect::<Vec<_>>().join(", ");
                    let t = format!("{}     {}     {}     {}", self.stamp, if issue.warning { "Warning" } else { "Error" }, tags, issue.message);
                    if ui
                        .selectable_label(false, RichText::new(t).color(if issue.warning { AMBER } else { RED }))
                        .clicked()
                    {
                        jump = issue.targets.first().copied();
                    }
                }
                if let Some(item) = jump {
                    self.locate(item);
                }
            });
    }
    fn canvas(&mut self, ui: &mut Ui) {
        let ctx = &ui.ctx().clone();
        let (rect, resp) = ui.allocate_exact_size(ui.available_size(), Sense::click_and_drag());
        let painter = ui.painter_at(rect);
        painter.rect_filled(rect, 0., CANVAS);
        let v = self.view;
        let d = diagram(&self.p, &self.r, v, !self.hide_values);
        if self.fit {
            let b = d.bounds();
            self.z = (rect.width() / b.width())
                .min(rect.height() / b.height())
                .clamp(0.15, 1.6);
            self.origin = rect.size() * 0.5 - b.center().to_vec2() * self.z;
            self.fit = false;
        }
        if let Some(item) = self.focus.take() {
            let bounds = match item {
                Item::Unit(i) => {
                    Rect::from_center_size(self.p.units[i].pos[v].into(), vec2(280., 220.))
                }
                Item::Stream(j) => Rect::from_points(&route(&self.p, j, v)).expand(90.),
            };
            self.z = (rect.width() / bounds.width())
                .min(rect.height() / bounds.height())
                .clamp(0.15, 2.);
            self.origin = rect.size() / 2. - bounds.center().to_vec2() * self.z;
        }
        if resp.hovered() {
            let zoom = ui.input(|i| (i.smooth_scroll_delta.y * 0.002).exp());
            let cursor = resp.hover_pos().unwrap_or(rect.center()) - rect.min;
            let next = (self.z * zoom).clamp(0.15, 3.);
            self.origin = cursor + (self.origin - cursor) * (next / self.z);
            self.z = next;
        }
        let z = self.z;
        let offset = rect.min + self.origin;
        let screen = |p: Pos2| offset + p.to_vec2() * z;
        let world = |p: Pos2| ((p - offset) / z).to_pos2();
        let grid = self.snap_grid;
        let snap = |p: Pos2| {
            if grid {
                pos2((p.x / 20.).round() * 20., (p.y / 20.).round() * 20.)
            } else {
                p
            }
        };
        if self.grid {
            let step = if z < 0.5 { 100. * z } else { 20. * z };
            let mut x = rect.left() + self.origin.x.rem_euclid(step);
            while x < rect.right() {
                let mut y = rect.top() + self.origin.y.rem_euclid(step);
                while y < rect.bottom() {
                    painter.circle_filled(pos2(x, y), 1., LINE);
                    y += step;
                }
                x += step;
            }
        }
        if self.p.units.is_empty() && self.place.is_none() {
            painter.text(
                rect.center(),
                Align2::CENTER_CENTER,
                "Select equipment on the left, then click here to place it.",
                FontId::proportional(15.),
                BLUE,
            );
        }
        d.paint(&painter, offset, z);
        if self.scale {
            let start = rect.left_bottom() + vec2(18., -18.);
            let n = if z < 0.5 {
                20.
            } else if z < 1.5 {
                5.
            } else {
                2.
            };
            let end = start + vec2(20. * z * n, 0.);
            painter.add(Shape::line(
                vec![start - vec2(0., 7.), start, end, end - vec2(0., 7.)],
                Stroke::new(2_f32, INK),
            ));
            painter.text(
                start - vec2(0., 10.),
                Align2::LEFT_BOTTOM,
                format!("{n} grid cells"),
                FontId::proportional(12.),
                INK,
            );
        }
        let tolerance = if self.no_level || ui.input(|i| i.modifiers.alt) {
            0.
        } else {
            if self.threshold == 0. {
                12. / z
            } else {
                self.threshold / z
            }
        };
        let cursor = ui.input(|i| i.pointer.interact_pos()).unwrap_or(rect.min);
        let p = world(cursor);
        let mut hit = None;
        let mut drag = Drag::Pan;
        let mut inlet = None;
        for (j, s) in self.p.streams.iter().enumerate() {
            let path = route(&self.p, j, v);
            let item = Item::Stream(j);
            let selected = self.selected == Some(item);
            let bad = self
                .r
                .issues
                .iter()
                .any(|e| !e.warning && e.targets.contains(&item));
            if selected || bad {
                painter.add(Shape::line(
                    path.iter().map(|p| screen(*p)).collect(),
                    Stroke::new(2.6_f32, if bad { RED } else { BLUE }),
                ));
            }
            for pair in path.windows(2) {
                if Rect::from_two_pos(screen(pair[0]), screen(pair[1]))
                    .expand(6.)
                    .contains(cursor)
                {
                    hit = Some(item);
                }
            }
            if s.to.is_none() {
                let point = screen(*path.last().unwrap());
                painter.circle_filled(point, 5., BLUE);
                if point.distance(cursor) < 12. {
                    hit = Some(item);
                    drag = Drag::Loose(j);
                }
            } else if path.len() == 4 && selected {
                let point = screen(path[1].lerp(path[2], 0.5));
                painter.rect_filled(Rect::from_center_size(point, Vec2::splat(9.)), 1., BLUE);
                if point.distance(cursor) < 10. {
                    drag = Drag::Bend(j);
                    hit = Some(item);
                }
            }
        }
        for (i, u) in self.p.units.iter().enumerate() {
            let center = Pos2::from(u.pos[v]);
            let area = Rect::from_center_size(screen(center), vec2(98., 86.) * z);
            let item = Item::Unit(i);
            let bad = self
                .r
                .issues
                .iter()
                .any(|e| !e.warning && e.targets.contains(&item));
            if self.selected == Some(item) || bad {
                painter.rect_stroke(
                    area,
                    2.,
                    Stroke::new(1.4_f32, if bad { RED } else { BLUE }),
                    StrokeKind::Outside,
                );
            }
            if area.contains(cursor) {
                hit = Some(item);
                drag = Drag::Move(i, center - p);
            }
            let input_count = self.p.inputs(i).len();
            if u.kind.accepts(input_count) {
                let a = screen(port(&self.p, i, v, false));
                let over = a.distance(cursor) < 18. || area.contains(cursor);
                // A connected manifold's centre is only a target for adding another inlet.
                let connecting = matches!(
                    self.wire.or(self.drag),
                    Some(Drag::Connect(..) | Drag::Loose(_))
                );
                if input_count == 0 || connecting {
                    painter.circle_filled(a, if over { 6. } else { 4. }, TEAL);
                }
                if over {
                    inlet = Some(i);
                }
            }
            for index in 0..u.kind.products() {
                let lower = index == 1;
                if self
                    .p
                    .streams
                    .iter()
                    .any(|s| s.from == i && s.lower == lower)
                {
                    continue;
                }
                let b = screen(product_port(&self.p, i, v, lower));
                painter.circle_filled(b, 5., BLUE);
                if b.distance(cursor) < 13. {
                    drag = Drag::Connect(i, lower);
                    hit = Some(item);
                }
            }
        }
        let note = self
            .p
            .notes
            .iter()
            .enumerate()
            .rev()
            .find(|(_, n)| {
                n.view == v
                    && Rect::from_center_size(
                        screen(n.pos.into()),
                        vec2(n.text.len().max(3) as f32 * 8., 23.) * z,
                    )
                    .contains(cursor)
            })
            .map(|(i, _)| i);
        if let Some(i) = note {
            hit = None;
            drag = Drag::Note(i, Pos2::from(self.p.notes[i].pos) - p);
        }
        if resp.hovered() {
            if self.ribbon.placing_note {
                ctx.set_cursor_icon(CursorIcon::Crosshair);
                painter.text(
                    screen(snap(p)) + vec2(10., -10.),
                    Align2::LEFT_BOTTOM,
                    "Place note",
                    FontId::proportional(15.),
                    BLUE,
                );
            } else if let Some(k) = self.place {
                let mut ghost = Drawing::default();
                ghost.equipment_symbol(k, self.place_variant, snap(p), v == 1, BLUE);
                ghost.paint(&painter, offset, z);
                ctx.set_cursor_icon(CursorIcon::Crosshair);
            } else if hit.is_some() {
                ctx.set_cursor_icon(CursorIcon::PointingHand);
            }
        }
        let finish_click = resp.clicked() && self.wire.is_some();
        if resp.clicked() && !finish_click {
            if matches!(drag, Drag::Connect(..) | Drag::Loose(_))
                && self.place.is_none()
                && !self.ribbon.placing_note
            {
                self.wire = Some(drag);
            }
            self.ribbon.active_note = None;
            if self.ribbon.placing_note {
                self.ribbon.placing_note = false;
                self.selected = None;
                self.dock.reveal = Some(Pane::Properties);
                self.ribbon.active_note = Some(self.p.notes.len());
                self.p.notes.push(Note {
                    view: v,
                    pos: snap(p).into(),
                    text: "Note".into(),
                    leader: false,
                });
            } else if let Some(i) = note {
                self.selected = None;
                self.ribbon.active_note = Some(i);
            } else if let Some(k) = self.place.take() {
                let i = self.p.add(k, snap(p).into());
                self.p.units[i].equipment.variant = self.place_variant;
                self.select(Item::Unit(i));
            } else if let Some(item) = hit {
                self.select(item);
                if resp.double_clicked() && self.wire.is_none() {
                    self.dock.pop = Some(Pane::Properties);
                }
            } else {
                self.selected = None;
            }
        }
        if resp.secondary_clicked() {
            self.wire = None;
            self.place = None;
            self.drag = None;
        }
        if resp.is_pointer_button_down_on()
            && ui.input(|i| i.pointer.primary_pressed())
            && self.wire.is_none()
            && self.place.is_none()
            && !self.ribbon.placing_note
        {
            self.drag = Some(drag);
            if let Some(item) = hit {
                self.select(item);
            }
        }
        if self.wire.is_some() {
            ctx.set_cursor_icon(CursorIcon::Crosshair);
        }
        if resp.dragged() || resp.drag_stopped() || self.wire.is_some() {
            match self.wire.or(self.drag) {
                Some(Drag::Note(i, diff)) => self.p.notes[i].pos = snap(p + diff).into(),
                Some(Drag::Pan) => self.origin += resp.drag_delta(),
                Some(Drag::Move(i, diff)) => {
                    self.p.units[i].pos[v] = snap(p + diff).into();
                    level(&mut self.p, i, v, tolerance);
                }
                Some(Drag::Bend(j)) => self.p.streams[j].bend[v] = Some(snap(p).x),
                Some(Drag::Loose(_) | Drag::Connect(..)) => {
                    let (i, loose, lower) = match self.wire.or(self.drag).unwrap() {
                        Drag::Loose(j) => {
                            (self.p.streams[j].from, Some(j), self.p.streams[j].lower)
                        }
                        Drag::Connect(i, lower) => (i, None, lower),
                        _ => unreachable!(),
                    };
                    let a = screen(product_port(&self.p, i, v, lower));
                    painter.add(Shape::line(
                        vec![a, pos2(cursor.x, a.y), cursor],
                        Stroke::new(2_f32, BLUE),
                    ));
                    if resp.drag_stopped() || finish_click {
                        self.wire = None;
                        let end = snap(p);
                        let to = inlet.filter(|j| *j != i);
                        let j = if let Some(j) = loose {
                            self.p.streams[j].to = to;
                            self.p.restore_product(j);
                            self.p.streams[j].end[v] = end.into();
                            j
                        } else {
                            self.p.connect(i, to, end.into())
                        };
                        self.p.streams[j].lower = lower;
                        if let Some(dest) = to {
                            level(&mut self.p, dest, v, tolerance);
                        } else if (self.p.streams[j].end[v][1] - world(a).y).abs() <= tolerance {
                            self.p.streams[j].end[v][1] = world(a).y;
                        }
                        self.select(Item::Stream(j));
                    }
                }
                None => {}
            }
        }
        if !ui.input(|i| i.pointer.primary_down()) {
            self.drag = None;
        }
    }
    fn restore(&mut self, redo: bool) {
        let (src, dst) = if redo {
            (&mut self.redo, &mut self.undo)
        } else {
            (&mut self.undo, &mut self.redo)
        };
        if let Some(data) = src.pop() {
            dst.push(self.p.clone());
            self.p = data;
            self.materials = Default::default();
            self.ribbon.clipboard = None;
            self.restored = true;
            self.snapshot.clone_from(&self.p);
            self.wire = None;
            self.editing = false;
            self.place = None;
            self.ribbon.active_note = None;
            self.focus = None;
            self.selected = None;
            self.drag = None;
            self.dirty = true;
            if self.running {
                self.run(true)
            } else {
                self.r = Solution::default();
            }
        }
    }
}
impl eframe::App for App {
    fn ui(&mut self, root: &mut Ui, _frame: &mut eframe::Frame) {
        #[cfg(feature = "ui-check")]
        self.check_frame(root.ctx(), _frame);
        let ctx = &root.ctx().clone();
        if !self.active {
            self.home(root);
            return;
        }
        if ctx.input(|i| i.viewport().close_requested()) && self.dirty {
            ctx.send_viewport_cmd(ViewportCommand::CancelClose);
            self.pending = Some(Action::Close);
        }
        if self.pending.is_some() {
            let mut proceed = !self.dirty;
            if self.dirty {
                CentralPanel::default().show(root, |ui| {
                    let d = diagram(&self.p, &self.r, self.view, !self.hide_values);
                    d.paint(ui.painter(), ui.max_rect().min + self.origin, self.z);
                });
                Modal::new(Id::unique("unsaved")).show(ctx, |ui| {
                    ui.heading("Save changes to the flowsheet?");
                    ui.horizontal(|ui| {
                        if button(ui, "Save", BLUE) {
                            proceed = self.save(false);
                        }
                        if ui.button("Discard").clicked() {
                            proceed = true
                        }
                        if ui.button("Cancel").clicked() {
                            self.pending = None;
                        }
                    });
                    ui.label(&self.notice);
                });
            }
            if proceed {
                if matches!(self.pending, Some(Action::Close)) {
                    self.dirty = false;
                    self.pending = None;
                    ctx.send_viewport_cmd(ViewportCommand::Close);
                } else {
                    *self = Self {
                        advanced: self.advanced,
                        ..Self::default()
                    };
                }
            }
            ctx.request_repaint();
            return;
        }
        if ctx.input(|i| i.key_pressed(Key::Escape)) {
            self.wire = None;
            self.ribbon.placing_note = false;
            self.notice.clear();
            self.place = None;
            self.drag = None;
        }
        if ctx.input_mut(|i| i.consume_key(Modifiers::CTRL, Key::S)) {
            self.save(false);
        }
        let previous_settings = self.settings();

        self.restored = false;
        if !ctx.egui_wants_keyboard_input() {
            if ctx.input_mut(|i| {
                i.consume_key(Modifiers::CTRL | Modifiers::SHIFT, Key::Z)
                    || i.consume_key(Modifiers::CTRL, Key::Y)
            }) {
                self.restore(true);
            } else if ctx.input_mut(|i| i.consume_key(Modifiers::CTRL, Key::Z)) {
                self.restore(false);
            }
        }
        let old_mode = self.advanced;
        self.toolbar(root);
        if self.advanced != old_mode {
            self.fit = true;
            let _ = write_file(
                &recent_path().with_file_name("workspace.txt"),
                if self.advanced {
                    b"advanced"
                } else {
                    b"simple"
                },
            );
        }
        let settings = self.settings();
        if previous_settings != settings {
            let _ = write_file(
                &recent_path().with_file_name("settings.json"),
                &serde_json::to_vec(&settings).unwrap(),
            );
        }
        if self.restored {
            ctx.request_repaint();
            return;
        }
        if !ctx.egui_wants_keyboard_input() && ctx.input(|i| i.key_pressed(Key::Delete)) {
            if let Some(i) = self.ribbon.active_note.take() {
                self.p.notes.remove(i);
                self.drag = None;
            } else {
                self.remove();
            }
        }
        self.bottom(root);
        self.workbench(root);
        self.fluid_data(ctx);
        self.dynamics.show(ctx, &self.p, &self.r);
        self.studies.show(ctx, &mut self.p, &self.r, self.advanced);
        if let Some(item) = self.studies.jump.take() {
            self.studies.open = false;
            self.locate(item);
            ctx.request_repaint();
        }
        if self.advanced {
            self.energy.show(ctx, &self.p, &self.r);
            self.assay.show(ctx);
            self.column.show(ctx, &self.p, &self.r);
        }
        if self.dock.reveal.is_some() || self.dock.pop.is_some() {
            ctx.request_repaint();
        }
        if self.p != self.snapshot {
            sync_geometry(&mut self.p, self.view);
            if !self.editing {
                self.undo.push(std::mem::take(&mut self.snapshot));
                if self.undo.len() > 100 {
                    self.undo.remove(0);
                }
            }
            self.redo.clear();
            self.dirty = true;
            self.notice.clear();
            self.editing = ctx.input(|i| i.pointer.primary_down());
            if self.running {
                self.run(true);
            } else if !self.paused
                && !self.p.streams.is_empty()
                && self.p.streams.iter().all(|s| s.to.is_some())
            {
                let next = solve(&self.p);
                if next.failed() {
                    self.r = Solution::default();
                } else {
                    self.accept_solution(next, true);
                }
            } else {
                self.r = Solution::default();
            }
            self.snapshot.clone_from(&self.p);
            ctx.request_repaint();
        }
        if !ctx.input(|i| i.pointer.primary_down()) {
            self.editing = false;
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn linked_stream_history() {
        let mut p = Project::example();
        p.links.push(FlowLink {
            source: 1,
            target: 2,
            factor: 3.,
            offset: 0.,
        });
        let mut app = App {
            p,
            ..Default::default()
        };
        app.undo.push(app.p.clone());
        app.selected = Some(Item::Stream(0));
        app.remove();
        assert_eq!(app.p.links[0].source, 0);
        assert_eq!(app.p.links[0].target, 1);
        app.restore(false);
        assert_eq!(app.p.links[0].target, 2);
        app.restore(true);
        assert_eq!(app.p.links[0].target, 1);
        app.selected = Some(Item::Stream(1));
        app.remove();
        assert!(app.p.links.is_empty());
    }
    #[test]
    fn engineering_examples() {
        let mut kinetic = Project {
            mass_only: true,
            ..Project::default()
        };
        for name in ["A", "B"] {
            kinetic
                .add_material(&Material {
                    name: name.into(),
                    ..Default::default()
                })
                .unwrap();
        }
        kinetic.remove_material(0).unwrap();
        for (n, k) in [Kind::Feed, Kind::Reactor, Kind::Outlet]
            .into_iter()
            .enumerate()
        {
            kinetic.add(k, [100. + 320. * n as f32, 200.]);
        }
        kinetic.connect(0, Some(1), [0.; 2]);
        kinetic.connect(1, Some(2), [0.; 2]);
        kinetic.streams[0].mass = Some(1.);
        kinetic.units[1].equipment.variant = Variant::Cstr;
        kinetic.units[1].equipment.reaction = Reaction {
            reactant: Some(0),
            product: Some(1),
            rate_per_s: 0.1,
            residence_s: 10.,
            ..Default::default()
        };
        let mut energy = Project::default();
        for (i, y) in [140., 360.].into_iter().enumerate() {
            for (k, x) in [
                (Kind::Feed, 100.),
                (Kind::HeatExchanger, 430.),
                (Kind::Outlet, 760.),
            ] {
                energy.add(k, [x, y]);
            }
            let inlet = energy.connect(i * 3, Some(i * 3 + 1), [0.; 2]);
            energy.connect(i * 3 + 1, Some(i * 3 + 2), [0.; 2]);
            energy.streams[inlet].mass = Some(1.);
            energy.streams[inlet].temp = Some(if i == 0 { 80. } else { 20. });
            energy.units[i * 3 + 1].duty = if i == 0 { -167.2 } else { 209. };
        }
        for (name, p) in [
            ("Humid air recycle", Project::air_example()),
            ("Binary flash", Project::flash_example()),
            ("Tank dynamics", dynamics::example()),
            ("First order reactor", kinetic),
            ("Heat integration", energy),
        ] {
            let mut app = App {
                p,
                ..Default::default()
            };
            app.run(true);
            assert!(!app.r.failed(), "{name} {:?}", app.r.issues);
            let bytes = serde_json::to_vec_pretty(&app.p).unwrap();
            let round: Project = serde_json::from_slice(&bytes).unwrap();
            assert!(round.valid() && !solve(&round).failed());
            if let Some(dir) = std::env::var_os("OPENFLOSIM_EXPORT_EXAMPLES") {
                write_file(&PathBuf::from(dir).join(format!("{name}.ofsim")), &bytes).unwrap();
            }
        }
    }
    #[test]
    fn delete_and_reconnect() {
        let mut app = App::default();
        app.start(Project::worksheet(), None);
        app.run(true);
        let old = app.r.states[1].mix.unwrap();
        app.undo.push(app.p.clone());
        app.select(Item::Unit(1));
        app.remove();
        assert_eq!(app.p.units[1].detached.as_ref().unwrap().mix, old);
        assert!(app.r.states.is_empty());
        app.restore(false);
        assert_eq!(app.r.states[1].mix.unwrap(), old);
        app.restore(true);
        let col = app.p.add(Kind::Column, [0.; 2]);
        app.p.connect(0, Some(col), [0.; 2]);
        assert_eq!(app.p.streams[0].mix, base([0.6, 0., 0., 0.4], 0.));
    }
    #[test]
    fn delete_with_stale_alarm_then_reconnect() {
        let mut app = App::default();
        app.start(Project::column_example(), None);
        app.run(true);
        app.select(Item::Unit(1));
        app.remove();
        app.run(true);
        assert!(app.r.failed());
        app.select(Item::Unit(2));
        app.remove();
        assert!(app.r.issues.is_empty());
        let saved = serde_json::to_vec(&app.p).unwrap();
        let mut p: Project = serde_json::from_slice(&saved).unwrap();
        let j = p.connect(0, Some(1), [0.; 2]);
        assert_eq!(p.streams[j].mix, base([0., 0.4, 0.6, 0.], 0.));
    }
    #[test]
    fn project_round_trip_and_export() {
        let mut project = Project::example();
        project.notes.push(Note {
            view: 2,
            pos: [470., 56.],
            text: "Pressure check".into(),
            leader: true,
        });
        project.units[0].block = "Water feeds".into();
        project.units[1].block = "Water feeds".into();
        project.streams[0].valve = "FV-101".into();
        project.streams[0].instrument = "FIC-101".into();
        project.streams[0].signal = true;
        let folder = tempfile::tempdir().unwrap();
        let path = folder.path().join("mixer.ofsim");
        write_file(&path, &serde_json::to_vec(&project).unwrap()).unwrap();
        let loaded: Project = serde_json::from_slice(&std::fs::read(path).unwrap()).unwrap();
        assert!(loaded.valid());
        let r = solve(&loaded);
        assert!(!r.failed());
        for v in 0..3 {
            let pdf = pdf::render(&diagram(&loaded, &r, v, true), v, "Δp · 25 °C · m³ · µm");
            assert!(pdf.starts_with(b"%PDF-"));
            let text = String::from_utf8_lossy(&pdf);
            for code in ["<0394>", "<00B0>", "<00B3>", "<00B5>"] {
                assert!(text.contains(code), "{code}");
            }
            assert_eq!(text.contains("FV-101"), v == 2);
            assert_eq!(text.contains("Pressure check"), v == 2);
            assert_eq!(text.contains("Water feeds"), v == 1);
            assert!(pdf.ends_with(b"%%EOF\n"));
            if let Some(folder) = std::env::var_os("OPENFLOSIM_TEST_EXPORT") {
                write_file(&PathBuf::from(folder).join(format!("test-{v}.pdf")), &pdf).unwrap();
            }
        }
    }
}

#[test]
fn every_example_has_three_drawable_previews() {
    for i in 2..HOME.len() {
        let preview = Preview::build(i);
        for drawing in &preview.drawing {
            assert!(drawing.bounds().is_finite());
            for unit in &preview.project.units {
                assert!(
                    drawing
                        .0
                        .iter()
                        .any(|m| matches!(m,Mark::Label(_,text,..) if text==&unit.tag)),
                    "Missing {} in {}",
                    unit.tag,
                    HOME[i]
                );
            }
        }
    }
}
