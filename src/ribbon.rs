use super::*;
const TABS: [&str; 12] = [
    "File",
    "Home",
    "Flowsheet",
    "Analysis",
    "Safety",
    "Economics",
    "Dynamics",
    "Equation Oriented",
    "View",
    "Customize",
    "Resources",
    "Engineering",
];
pub struct Ribbon {
    pub tab: usize,
    pub clipboard: Option<Unit>,
    pub placing_note: bool,
    pub active_note: Option<usize>,
    pub price: f64,
    pub hours: f64,
    pub limit: f64,
    pub speed: f64,
    pub volume: f64,
    pub discharge: f64,
    pub duration: f64,
    pub help: bool,
}
impl Default for Ribbon {
    fn default() -> Self {
        Self {
            tab: 1,
            clipboard: None,
            placing_note: false,
            active_note: None,
            price: 0.15,
            hours: 8000.,
            limit: 300.,
            speed: 3.,
            volume: 1.,
            discharge: 0.5,
            duration: 60.,
            help: false,
        }
    }
}
fn tool(ui: &mut Ui, title: &str) -> Response {
    let text = RichText::new(format!("      {title}"));
    let response = ui.add(Button::new(text).min_size(vec2(0., 29.)));
    let p = ui.painter();
    let origin = response.rect.left_center() + vec2(12., 0.);
    let at = |x, y| origin + vec2(x, y);
    let outline = Stroke::new(1.3_f32, BLUE);
    let line = |a, b| {
        p.line_segment([a, b], outline);
    };
    let sheet = |color| {
        p.rect(
            Rect::from_min_max(at(-6., -8.), at(6., 8.)),
            1.,
            FIELD,
            Stroke::new(1.3_f32, color),
            StrokeKind::Inside,
        );
    };
    match title {
        "Check" => {
            p.circle_filled(origin, 8., TEAL);
            p.add(Shape::line(
                vec![at(-4., 0.), at(-1., 3.), at(5., -4.)],
                Stroke::new(2_f32, CANVAS),
            ));
        }
        "Calculations" => {
            sheet(BLUE);
            for x in [-3., 1.] {
                for y in [0., 4.] {
                    p.rect_filled(Rect::from_min_size(at(x, y), Vec2::splat(2.)), 0., TEAL);
                }
            }
            line(at(-3., -4.), at(3., -4.));
        }
        "Workbook" | "Export CSV" => {
            sheet(TEAL);
            for y in [-4., 0., 4.] {
                line(at(-5., y), at(5., y));
            }
            line(at(-1., -7.), at(-1., 7.));
        }
        "Export PDF" | "Drawing PDF" => {
            sheet(RED);
            p.rect_filled(Rect::from_min_max(at(-7., 0.), at(7., 5.)), 1., RED);
        }
        "Fit" => {
            for x in [-1., 1.] {
                for y in [-1., 1.] {
                    p.add(Shape::line(
                        vec![at(3. * x, 7. * y), at(7. * x, 7. * y), at(7. * x, 3. * y)],
                        outline,
                    ));
                }
            }
        }
        "Fluid data" => {
            p.circle_filled(at(-3., -3.), 4., BLUE);
            p.circle_filled(at(4., 0.), 3., TEAL);
            p.circle_filled(at(-1., 5.), 3., TEAL);
        }
        _ => {
            sheet(BLUE);
            for y in [-4., 0., 4.] {
                line(at(-3., y), at(3., y));
            }
        }
    }
    response
}
fn group(ui: &mut Ui, title: &str, body: impl FnOnce(&mut Ui)) {
    ui.vertical(|ui| {
        ui.spacing_mut().item_spacing = vec2(4., 3.);
        ui.horizontal(|ui| {
            ui.set_min_height(29.);
            ui.spacing_mut().interact_size.y = 29.;
            body(ui);
        });
        ui.label(RichText::new(title).size(12.).color(MUTED));
    });
    ui.separator();
}
impl App {
    fn engineering(&mut self, ui: &mut Ui) {
        group(ui, "Thermodynamics", |ui| {
            if ui
                .button("Peng–Robinson flash")
                .on_hover_text("Select a separator to configure a binary flash")
                .clicked()
            {
                if let Some(i) = self
                    .p
                    .units
                    .iter()
                    .enumerate()
                    .filter(|(_, u)| u.kind == Kind::Separator)
                    .max_by_key(|(i, _)| self.selected == Some(Item::Unit(*i)))
                    .map(|(i, _)| i)
                {
                    self.locate(Item::Unit(i));
                    self.calc = false;
                    self.notice="Enable Peng–Robinson under separator properties in Mass balance only mode.".into();
                } else {
                    self.notice =
                        "Place a separator, then enable Peng–Robinson in its properties.".into();
                    self.place = Some(Kind::Separator);
                    self.place_variant = Variant::Standard;
                }
            }
        });
        group(ui, "Distillation", |ui| {
            if ui.button("Column design…").clicked() {
                self.column.open = true;
            }
        });
        group(ui, "Petroleum", |ui| {
            if ui.button("Crude assay…").clicked() {
                self.assay.open = true;
            }
        });
        group(ui, "Heat integration", |ui| {
            if ui.button("Rating, pinch & costs…").clicked() {
                self.energy.open = true;
            }
        });
        group(ui, "Case studies", |ui| {
            for (page, title) in [(2, "Adjust"), (3, "Optimise"), (4, "Monte Carlo")] {
                if ui.button(title).clicked() {
                    self.studies.page = page;
                    self.studies.open = true;
                }
            }
        });
    }

    fn view_switch(&mut self, ui: &mut Ui) {
        group(ui, "Drawing", |ui| {
            for (v, t) in VIEWS.iter().enumerate() {
                if ui.selectable_label(self.view == v, *t).clicked() {
                    self.switch_view(v);
                    self.dock.reveal = Some(Pane::view(v));
                    self.fit = true;
                    self.ribbon.active_note = None;
                    self.ribbon.placing_note = false;
                }
            }
        });
    }
    fn view_options(&mut self, ui: &mut Ui) {
        group(ui, "Alignment", |ui| {
            ui.checkbox(&mut self.grid, "Grid");
            ui.checkbox(&mut self.snap_grid, "Snap grid");
            ui.checkbox(&mut self.scale, "Scale");
        });
        group(ui, "Display", |ui| {
            ui.toggle_value(&mut self.hide_values, "Hide values");
            if tool(ui, "Fit").clicked() {
                self.fit = true;
            }
            ui.label(format!("{:.0}%", self.z * 100.));
        });
    }
    fn clipboard(&mut self, ui: &mut Ui) {
        group(ui, "Clipboard • equipment", |ui| {
            let selection = if let Some(Item::Unit(i)) = self.selected {
                Some(i)
            } else {
                None
            };
            for t in ["Cut", "Copy"] {
                if ui
                    .add_enabled(selection.is_some(), Button::new(t))
                    .clicked()
                {
                    self.ribbon.clipboard = Some(self.p.units[selection.unwrap()].clone());
                    if t == "Cut" {
                        self.remove();
                        self.r = Solution::default();
                    }
                }
            }
            if ui
                .add_enabled(self.ribbon.clipboard.is_some(), Button::new("Paste"))
                .clicked()
            {
                let mut unit = self.ribbon.clipboard.clone().unwrap();
                for a in &mut unit.pos {
                    a[0] += 65.;
                    a[1] += 84.;
                }
                let id = self.p.add(unit.kind, unit.pos[0]);
                unit.tag = self.p.units[id].tag.clone();
                self.p.units[id] = unit.clone();
                self.ribbon.clipboard = Some(unit);
                self.select(Item::Unit(id));
                self.fit = true;
            }
        });
    }
    fn review(&mut self, ui: &mut Ui) {
        let ready = !self.r.failed()
            && !self.r.states.is_empty()
            && self.r.states.iter().all(|x| x.pressure.is_some());
        match self.ribbon.tab {
            3 => {
                group(ui, "Balances", |ui| {
                    if ui.button("Degrees of freedom").clicked() {
                        self.studies.open = true;
                        self.studies.page = 0;
                    }
                    if self.advanced {
                        if ui.button("Optimise").clicked() {
                            self.studies.open = true;
                            self.studies.page = 3;
                        }
                        if ui.button("Monte Carlo").clicked() {
                            self.studies.open = true;
                            self.studies.page = 4;
                        }
                    }
                });
                group(ui, "Summaries", |ui| {
                    if tool(ui, "Workbook").clicked() {
                        self.dock.reveal = Some(Pane::Workbook);
                    }
                    if tool(ui, "Balances").clicked() {
                        self.dock.reveal = Some(Pane::Results);
                    }
                    if tool(ui, "Export CSV").clicked() {
                        self.csv();
                    }
                });
                group(ui, "Model analysis", |ui| {
                    let q = self
                        .p
                        .units
                        .iter()
                        .filter(|u| u.kind == Kind::HeatExchanger)
                        .map(|u| u.duty)
                        .sum::<f64>();
                    ui.label(format!(
                        "{} units   •   {} streams",
                        self.p.units.len(),
                        self.p.streams.len()
                    ));
                    if !self.p.mass_only {
                        ui.separator();
                        ui.label(format!("Net heat duty {:.2} kW", q + 0.));
                    }
                });
            }
            4 => {
                group(ui, "Review limits • user-defined", |ui| {
                    ui.add(
                        DragValue::new(&mut self.ribbon.limit)
                            .prefix("Pressure  ")
                            .suffix(" kPa abs")
                            .range(0.0..=1e6),
                    );
                    ui.add(
                        DragValue::new(&mut self.ribbon.speed)
                            .prefix("Velocity  ")
                            .suffix(" m/s")
                            .speed(0.1)
                            .range(0.0..=1e5),
                    );
                });
                if !self.r.failed() && self.r.states.iter().any(|x| x.pressure.is_some()) {
                    if !ready {
                        ui.label("Only solved paths checked");
                    }
                    if self.r.states.iter().any(|s| s.gas) {
                        ui.weak("Gas velocity unavailable");
                    }
                    let flags: Vec<_> = self
                        .r
                        .states
                        .iter()
                        .enumerate()
                        .filter(|(_, x)| {
                            x.pressure.unwrap_or_default() > self.ribbon.limit
                                || x.velocity > self.ribbon.speed
                        })
                        .map(|(i, _)| i)
                        .collect();
                    group(ui, "Stream delivery limits • click to locate", |ui| {
                        if flags.is_empty() {
                            ui.label("No exceedances on checked values");
                        }
                        for j in flags {
                            if ui
                                .button(RichText::new(&self.p.streams[j].tag).color(RED))
                                .clicked()
                            {
                                self.locate(Item::Stream(j));
                            }
                        }
                    });
                } else {
                    ui.label("Run a valid flowsheet to compare delivery values.");
                }
            }
            5 => {
                group(ui, "Engineering", |ui| {
                    if ui.button("Rating, pinch & costs…").clicked() {
                        self.energy.open = true;
                    }
                });
                group(ui, "Electricity • assumed ideal motor", |ui| {
                    ui.add(
                        DragValue::new(&mut self.ribbon.price)
                            .prefix("Rate  ")
                            .speed(0.01)
                            .suffix(" $/kWh")
                            .range(0.0..=1e5),
                    );
                    ui.add(
                        DragValue::new(&mut self.ribbon.hours)
                            .prefix("Operating time  ")
                            .suffix(" h/year")
                            .range(0.0..=8760.),
                    );
                });
                if ready {
                    let power = self.r.states.iter().map(|x| x.shaft.max(0.)).sum::<f64>();
                    group(ui, "Annual motor cost • no expander credit", |ui| {
                        ui.strong(format!(
                            "{power:.3} kW × {:.0} h × {:.3} $/kWh = ${:.2}",
                            self.ribbon.hours,
                            self.ribbon.price,
                            power * self.ribbon.price * self.ribbon.hours
                        ));
                    });
                } else {
                    ui.label("Solve a powered circuit to estimate annual motor cost.");
                }
            }
            6 => {
                group(ui, "Transient model", |ui| {
                    if ui.button("Tank dynamics…").clicked() {
                        self.run(true);
                        self.dynamics.open(&self.p, &self.r, self.selected);
                    }
                });
                group(
                    ui,
                    "Tank inventory • initial volume, draw, elapsed time",
                    |ui| {
                        ui.add(
                            DragValue::new(&mut self.ribbon.volume)
                                .prefix("Initial volume  ")
                                .speed(0.1)
                                .suffix(" m³")
                                .range(0.0..=1e6),
                        );
                        ui.add(
                            DragValue::new(&mut self.ribbon.discharge)
                                .prefix("Outflow  ")
                                .speed(0.1)
                                .suffix(" kg/s")
                                .range(0.0..=1e6),
                        );
                        ui.add(
                            DragValue::new(&mut self.ribbon.duration)
                                .prefix("Elapsed time  ")
                                .suffix(" s")
                                .range(0.0..=1e8),
                        );
                    },
                );
                let tank = match self.selected {
                    Some(Item::Unit(i)) if self.p.units[i].kind == Kind::Tank => Some(i),
                    _ => self.p.units.iter().position(|u| u.kind == Kind::Tank),
                };
                let stream = tank.and_then(|i| self.p.output(i)).filter(|_| ready);
                if let Some(j) = stream {
                    let x = self.r.states[j];
                    let net = x.mass.unwrap() - self.ribbon.discharge;
                    let Some(rho) =
                        self.p.streams[j].available_density(self.p.data, x.mix.unwrap())
                    else {
                        ui.label("Tank inventory requires outlet density.");
                        return;
                    };
                    let v = self.ribbon.volume + net * self.ribbon.duration / rho;
                    group(
                        ui,
                        "Constant-density projection • independent of steady state",
                        |ui| {
                            ui.label(format!(
                                "{}   {net:+.3} kg/s   •   {:.4} m³",
                                self.p.units[tank.unwrap()].tag,
                                v.max(0.)
                            ));
                            if v < 0. {
                                ui.colored_label(RED, "Tank depleted");
                            }
                        },
                    );
                } else {
                    ui.label("Run a flowsheet with a tank to project its inventory.");
                }
            }
            7 => {
                group(ui, "Balance tools", |ui| {
                    for (i, name) in ["Degrees of freedom", "Set", "Adjust"].iter().enumerate() {
                        if ui.button(*name).clicked() {
                            self.studies.open = true;
                            self.studies.page = i;
                        }
                    }
                });
                group(ui, "Equation specifications", |ui| {
                    if ui.button("Show calculation").clicked() {
                        self.calc = true;
                        self.dock.reveal = Some(Pane::Properties);
                    }
                    if ui.button("Solve balances").clicked() {
                        self.run(false);
                    }
                });
                group(
                    ui,
                    "Selected stream • clear a specification to solve for it",
                    |ui| {
                        if let Some(Item::Stream(j)) = self.selected {
                            let s = &mut self.p.streams[j];
                            if ui
                                .add_enabled(s.mass.is_some(), Button::new("Free flow"))
                                .clicked()
                            {
                                s.mass = None;
                            }
                            if ui
                                .add_enabled(s.temp.is_some(), Button::new("Free temperature"))
                                .clicked()
                            {
                                s.temp = None;
                            }
                        } else {
                            ui.label("Select a stream on the drawing.");
                        }
                    },
                );
            }
            _ => {}
        }
    }
    pub fn locate(&mut self, item: Item) {
        self.select(item);
        if !self.no_focus {
            self.focus = Some(item);
        }
    }
    fn csv(&mut self) {
        if self.r.failed() || self.r.states.is_empty() {
            self.notice = "Run the model before exporting results.".into();
            return;
        }
        let Some(path) = rfd::FileDialog::new()
            .add_filter("CSV", &["csv"])
            .set_file_name("streams.csv")
            .save_file()
        else {
            return;
        };
        let mut text = String::from("Stream,kg/s,deg C,kPa abs,m/s,Pipe drop kPa,Shaft kW");
        for n in &self.p.names {
            let safe = n.replace('"', "\"\"");
            let prefix = if n.trim_start().starts_with(['=', '+', '-', '@']) {
                "'"
            } else {
                ""
            };
            text.push_str(&format!(",\"{prefix}{safe} mass fraction\""));
        }
        for n in &self.p.names {
            let safe = n.replace('"', "\"\"");
            text.push_str(&format!(",\"Concentration {safe} kg/m³\""));
        }
        text.push('\n');
        for (s, x) in self.p.streams.iter().zip(&self.r.states) {
            let mut tag = s.tag.replace('"', "\"\"");
            if tag.trim_start().starts_with(['=', '+', '-', '@']) {
                tag.insert(0, '\'');
            }
            let temp = x.temp.map(|t| t.to_string()).unwrap_or_default();
            let w = x.mix.unwrap();
            let rho = x
                .phase_density
                .or_else(|| s.available_density(self.p.data, w));
            let concentrations = w[..self.p.names.len()]
                .iter()
                .map(|fraction| {
                    rho.map(|value| (fraction * value).to_string())
                        .unwrap_or_default()
                })
                .collect::<Vec<_>>()
                .join(",");
            let fractions = x.mix.unwrap()[..self.p.names.len()]
                .iter()
                .map(f64::to_string)
                .collect::<Vec<_>>()
                .join(",");
            text.push_str(&format!(
                "\"{tag}\",{},{temp},{},{},{},{},{fractions},{concentrations}\n",
                x.mass.unwrap(),
                x.pressure.map(|v| v.to_string()).unwrap_or_default(),
                x.pressure
                    .filter(|_| !x.gas)
                    .map(|_| x.velocity.to_string())
                    .unwrap_or_default(),
                x.pressure
                    .filter(|_| !x.gas)
                    .map(|_| x.loss.to_string())
                    .unwrap_or_default(),
                x.pressure.map(|_| x.shaft.to_string()).unwrap_or_default()
            ));
        }
        self.notice = match write_file(&path, text.as_bytes()) {
            Ok(()) => "Workbook exported".into(),
            Err(e) => e.to_string(),
        };
    }
    pub fn toolbar(&mut self, root: &mut Ui) {
        let ctx = &root.ctx().clone();
        Panel::top("ribbon")
            .frame(Frame::new().fill(PALE).inner_margin(6))
            .show(root, |ui| {
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 5.;
                    ui.spacing_mut().interact_size.y = 30.;
                    ui.label(
                        RichText::new(concat!("OpenFLOSIM  v", env!("CARGO_PKG_VERSION")))
                            .size(16.)
                            .strong()
                            .color(BLUE),
                    );
                    ui.separator();
                    for (i, (label, enabled)) in [
                        ("Save", true),
                        ("Undo", !self.undo.is_empty()),
                        ("Redo", !self.redo.is_empty()),
                        ("    Run", true),
                        ("    Stop", self.running),
                    ]
                    .into_iter()
                    .enumerate()
                    {
                        if i == 3 {
                            ui.separator();
                        }
                        let active = i == 3;
                        let b = Button::new(RichText::new(label).size(15.).color(if active {
                            Color32::WHITE
                        } else {
                            INK
                        }))
                        .min_size(vec2(72., 30.))
                        .fill(if active { BUTTON } else { FIELD })
                        .stroke(Stroke::new(1_f32, if active { BUTTON } else { LINE }));
                        let command = ui.add_enabled(enabled, b);
                        let icon = command.rect.left_center() + vec2(16., 0.);
                        if i == 3 {
                            ui.painter().add(Shape::convex_polygon(
                                vec![
                                    icon + vec2(-4., -6.),
                                    icon + vec2(6., 0.),
                                    icon + vec2(-4., 6.),
                                ],
                                Color32::WHITE,
                                Stroke::NONE,
                            ));
                        } else if i == 4 {
                            ui.painter().rect_filled(
                                Rect::from_center_size(icon, Vec2::splat(10.)),
                                1.,
                                if enabled { INK } else { MUTED },
                            );
                        }
                        if command.clicked() {
                            match i {
                                0 => {
                                    self.save(false);
                                }
                                1 | 2 => self.restore(i == 2),
                                3 => self.run(true),
                                _ => {
                                    self.running = false;
                                    self.paused = true;
                                }
                            }
                        }
                    }
                    ComboBox::from_id_salt("workspace_mode")
                        .width(95.)
                        .selected_text(if self.advanced { "Advanced" } else { "Simple" })
                        .show_ui(ui, |ui| {
                            ui.selectable_value(&mut self.advanced, false, "Simple");
                            ui.selectable_value(&mut self.advanced, true, "Advanced");
                        });
                    self.pane_menu(ui);
                    ui.checkbox(&mut self.p.mass_only, "Mass balance only")
                        .on_hover_text(
                            "Solve component flows without pressure or temperature inputs",
                        );
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        ui.add(
                            Label::new(
                                RichText::new(format!(
                                    "{}{}     /     Steady state",
                                    self.title(),
                                    if self.dirty { " *" } else { "" }
                                ))
                                .strong(),
                            )
                            .truncate(),
                        );
                    });
                });
                if !self.advanced && matches!(self.ribbon.tab, 4 | 5 | 7 | 11) {
                    self.ribbon.tab = 1;
                }
                ui.add_space(3.);
                ui.horizontal_wrapped(|ui| {
                    ui.spacing_mut().button_padding = vec2(8., 4.);
                    ui.spacing_mut().item_spacing.x = 3.;
                    for (i, t) in TABS.iter().enumerate() {
                        if !self.advanced && matches!(i, 4 | 5 | 7 | 11) {
                            continue;
                        }
                        let selected = i == self.ribbon.tab;
                        let fill = if i == 0 {
                            BUTTON
                        } else if selected {
                            ACTIVE
                        } else {
                            CHROME
                        };
                        if ui
                            .add(
                                Button::new(RichText::new(*t).color(if i == 0 {
                                    Color32::WHITE
                                } else {
                                    INK
                                }))
                                .fill(fill)
                                .min_size(vec2(48., 28.))
                                .stroke(Stroke::new(1_f32, if selected { BLUE } else { CHROME })),
                            )
                            .clicked()
                        {
                            self.ribbon.tab = i;
                        }
                    }
                });
                ui.separator();
                ScrollArea::horizontal().id_salt("groups").show(ui, |ui| {
                    ui.horizontal_top(|ui| {
                        ui.set_min_height(49.);
                        match self.ribbon.tab {
                            0 => {
                                group(ui, "Project", |ui| {
                                    if ui.button("New / Open…").clicked() {
                                        self.pending = Some(Action::Home);
                                    }
                                    if ui.button("Save as…").clicked() {
                                        self.save(true);
                                    }
                                });
                                group(ui, "Export", |ui| {
                                    if tool(ui, "Drawing PDF").clicked() {
                                        self.export();
                                    }
                                    if ui.button("Stream CSV").clicked() {
                                        self.csv();
                                    }
                                });
                            }
                            1 => {
                                self.clipboard(ui);
                                group(ui, "Properties", |ui| {
                                    if ui.button("Components…").clicked() {
                                        self.materials.tab = 0;
                                        self.fluids = true;
                                    }
                                });
                                group(ui, "Solver", |ui| {
                                    if tool(ui, "Check").clicked() {
                                        self.run(false);
                                    }
                                    if tool(ui, "Calculations").clicked() {
                                        self.calc = true;
                                        self.dock.reveal = Some(Pane::Properties);
                                    }
                                });
                                group(ui, "Summaries", |ui| {
                                    if tool(ui, "Workbook").clicked() {
                                        self.dock.reveal = Some(Pane::Workbook);
                                    }
                                    if tool(ui, "Export PDF").clicked() {
                                        self.export();
                                    }
                                });
                                self.view_switch(ui);
                                group(ui, "View", |ui| {
                                    ui.checkbox(&mut self.grid, "Grid");
                                    if tool(ui, "Fit").clicked() {
                                        self.fit = true;
                                    }
                                });
                            }
                            2 => {
                                self.view_switch(ui);
                                group(ui, "Annotations", |ui| {
                                    if tool(ui, "Add note").clicked() {
                                        self.place = None;
                                        self.wire = None;
                                        self.ribbon.placing_note = true;
                                        self.notice =
                                            "Click on the drawing to place a note.".into();
                                    }
                                    if ui.button("Pipe defaults").clicked() {
                                        self.selected = None;
                                        self.dock.reveal = Some(Pane::Properties);
                                        self.ribbon.active_note = None;
                                    }
                                });
                                group(ui, "Level alignment", |ui| {
                                    if ui.button("Level selected pipe").clicked() {
                                        if let Some(Item::Stream(j)) = self.selected {
                                            let points = route(&self.p, j, self.view);
                                            if let Some(i) = self.p.streams[j].to {
                                                self.p.units[i].pos[self.view][1] +=
                                                    points[0].y - points.last().unwrap().y;
                                            } else {
                                                self.p.streams[j].end[self.view][1] = points[0].y;
                                            }
                                        } else {
                                            self.notice = "Select a pipe first.".into();
                                        }
                                    }
                                    ui.label("Alt bypasses snap");
                                });
                            }
                            8 => {
                                self.view_switch(ui);
                                self.view_options(ui);
                            }
                            9 => {
                                group(ui, "Project", |ui| {
                                    if tool(ui, "Fluid data").clicked() {
                                        self.fluids = true;
                                    }
                                });
                                group(ui, "Navigation", |ui| {
                                    let mut on = !self.no_focus;
                                    if ui.checkbox(&mut on, "Focus tree selection").changed() {
                                        self.no_focus = !on;
                                    }
                                });
                                group(ui, "Connections", |ui| {
                                    let mut on = !self.no_level;
                                    if ui.checkbox(&mut on, "Auto level").changed() {
                                        self.no_level = !on;
                                    }
                                    if self.threshold == 0. {
                                        self.threshold = 12.;
                                    }
                                    ui.add(
                                        DragValue::new(&mut self.threshold)
                                            .prefix("Tolerance  ")
                                            .range(1.0..=50.)
                                            .suffix(" px"),
                                    );
                                });
                            }
                            11 => self.engineering(ui),
                            10 => {
                                group(ui, "Reference", |ui| {
                                    if ui.button("Model guide").clicked() {
                                        self.ribbon.help = true;
                                    }
                                    ui.hyperlink_to(
                                        "GitHub",
                                        "https://github.com/ZacharyLDawson/OpenFLOSIM",
                                    );
                                    ui.hyperlink_to(
                                        "Property data",
                                        "https://webbook.nist.gov/chemistry/",
                                    );
                                });
                            }
                            _ => self.review(ui),
                        }
                    });
                });
            });
        Window::new("Model guide").open(&mut self.ribbon.help).show(ctx,|ui|{
            ui.label("Simple keeps the core flowsheet controls visible. Advanced adds equipment variants, studies, design tools and pressure limit checks. P&ID shows the extended palette in either mode.");
            ui.label("Choose Mass balance only for unspecified thermal and hydraulic data. Molar units require molar masses. Volume units require density.");
            ui.label("Analysis counts independent mass and sensible heat constraints. At a solved separation the estimate holds the split constant. Pressures are checked separately.");
            ui.label("Place units, then drag a blue outlet to a green inlet. Leave unknown values unspecified. Run updates after edits.");
            ui.label("Supply pressure is absolute. Pipe loss uses Darcy–Weisbach and elevation. Mixing throttles to the lowest inlet pressure. Back pressure solves a single series path.");
            ui.label("Heat exchangers use a specified net duty. Pump power is separate from sensible enthalpy. Column recoveries use the Fenske total-reflux separation factor. A binary Peng–Robinson flash is available on separators in Mass balance only. It requires a fixed temperature and pressure.");
            ui.label("Tank dynamics starts a local simulation with fixed boundary streams. Safety only compares solved values with your limits. This release has no relief sizing, blowdown or emergency protection model.");
            ui.label("The plot scale counts grid cells. Use pipe details for physical dimensions and elevation. Select Flowsheet to add notes.");
        });
    }
}
