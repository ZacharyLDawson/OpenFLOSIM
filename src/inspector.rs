use super::*;

fn pipe(ui: &mut Ui, p: &mut Pipe) {
    heading(ui, "Pipe geometry");
    for (name, v, unit, min) in [
        ("Length", &mut p.length, "m", 0.),
        ("Inside diameter", &mut p.diameter, "mm", 0.01),
        ("Roughness", &mut p.roughness, "mm", 0.),
        ("Elevation change", &mut p.rise, "m", -1e6),
    ] {
        ui.horizontal(|ui| {
            ui.add_sized([121., 22.], Label::new(name));
            ui.add(
                DragValue::new(v)
                    .speed(0.05)
                    .range(min..=1e6)
                    .max_decimals(5),
            );
            ui.label(unit);
        });
    }
    ui.weak("Drawing data only. Pressure loss is excluded from this balance.");
}
fn field(
    ui: &mut Ui,
    name: &str,
    input: &mut Option<f64>,
    result: Option<f64>,
    alt: &mut bool,
    units: [&str; 2],
    scale: f64,
    offset: f64,
) {
    ui.push_id(name, |ui| {
        let mut fixed = input.is_some();
        ui.horizontal(|ui| {
            ui.strong(name);
            if ui.checkbox(&mut fixed, "Specified").changed() {
                *input = fixed.then_some(result.unwrap_or(if name == "Flow" { 1. } else { 25. }));
            }
        });
        ui.horizontal(|ui| {
            let (a, b) = if *alt { (scale, offset) } else { (1., 0.) };
            if let Some(x) = input {
                let mut value = *x * a + b;
                if ui
                    .add_sized(
                        [113., 24.],
                        DragValue::new(&mut value)
                            .speed(0.1)
                            .max_decimals(7)
                            .range(-1e10..=1e10),
                    )
                    .changed()
                {
                    *x = (value - b) / a;
                }
            } else if let Some(x) = result {
                ui.colored_label(TEAL, format!("{:.5}", x * a + b));
            } else {
                ui.weak("Unknown");
            }
            ComboBox::from_id_salt("units")
                .width(74.)
                .selected_text(units[*alt as usize])
                .show_ui(ui, |ui| {
                    ui.selectable_value(alt, false, units[0]);
                    ui.selectable_value(alt, true, units[1]);
                });
        });
        if !fixed && result.is_some() {
            ui.colored_label(TEAL, "Calculated");
        }
    });
}
fn composition(ui: &mut Ui, s: &mut Stream, state: State, feed: bool, search: &mut String) {
    heading(ui, "Composition");
    ui.horizontal(|ui| {
        ui.selectable_value(&mut s.mole, false, "Mass %");
        ui.selectable_value(&mut s.mole, true, "Mole %");
    });
    let Some(w) = (if feed { Some(s.mix) } else { state.mix }) else {
        ui.weak("Run to calculate composition.");
        return;
    };
    let mut fractions = if s.mole { convert(w, true) } else { w };
    if feed {
        ui.add(
            TextEdit::singleline(search)
                .hint_text("Filter fluids…")
                .desired_width(220.),
        );
    }
    for k in 0..3 {
        if feed && !FLUIDS[k].to_lowercase().contains(&search.to_lowercase()) {
            continue;
        }
        ui.horizontal(|ui| {
            ui.add_sized([74., 22.], Label::new(FLUIDS[k]));
            if feed {
                let mut value = fractions[k] * 100.;
                if ui
                    .add(
                        DragValue::new(&mut value)
                            .speed(0.5)
                            .range(0.0..=100.)
                            .max_decimals(5),
                    )
                    .changed()
                {
                    let rest: f64 = (0..3).filter(|j| *j != k).map(|j| fractions[j]).sum();
                    let other = if k == 1 { 2 } else { 1 };
                    for (j, x) in fractions.iter_mut().enumerate() {
                        *x = if j == k {
                            value / 100.
                        } else if rest > 0. {
                            *x / rest * (1. - value / 100.)
                        } else if j == other {
                            1. - value / 100.
                        } else {
                            0.
                        };
                    }
                    s.mix = if s.mole {
                        convert(fractions, false)
                    } else {
                        fractions
                    };
                }
                if ui.small_button("Pure").clicked() {
                    s.mix = [0.; 3];
                    s.mix[k] = 1.;
                }
            } else {
                ui.label(format!("{:.4}%", fractions[k] * 100.));
            }
        });
    }
    if feed {
        ui.weak("Editing a percentage redistributes the remainder. Use Pure to switch fluids.");
    }
    ui.collapsing("Fluid data and assumptions", |ui| {
        ui.label("NIST Chemistry WebBook • 298.15 K");
        for k in 0..3 {
            ui.label(format!("{}   {:.4} g/mol   Cp {:.4} kJ/(kg K)", FLUIDS[k], MW[k], CP[k]));
        }
        ui.label("Ideal liquid, fixed 1 atm. Constant heat capacities, no phase change or heat of mixing. Water 1–95 °C, organics 10–70 °C.");
    });
}
impl App {
    pub fn inspector(&mut self, ctx: &Context) {
        SidePanel::right("properties").default_width(285.).width_range(258.0..=400.).show(ctx, |ui| {
            heading(ui, "Properties");
            ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
                let Some(item) = self.selected else {
                    ui.strong("New streams");
                    pipe(ui, &mut self.p.defaults);
                    ui.add_space(10.);
                    ui.label("Drag from a blue outlet to a green inlet. Release in empty space to leave a loose end.");
                    return;
                };
                ui.push_id(format!("{item:?}"), |ui| {
                    ui.horizontal(|ui| {
                        let tag = match item {
                            Item::Unit(i) => &mut self.p.units[i].tag,
                            Item::Stream(j) => &mut self.p.streams[j].tag,
                        };
                        ui.label("Tag");
                        ui.add(TextEdit::singleline(tag).desired_width(126.).char_limit(20));
                        if ui.button("Delete").clicked() {
                            self.remove();
                        }
                    });
                    if self.selected.is_none() {
                        return;
                    }
                    for issue in &self.r.issues {
                        if issue.targets.contains(&item) {
                            ui.colored_label(RED, &issue.message);
                        }
                    }
                    ui.horizontal(|ui| {
                        ui.selectable_value(&mut self.calc, false, "Inputs & results");
                        ui.selectable_value(&mut self.calc, true, "Show calculation");
                    });
                    if self.calc {
                        self.calculation(ui, item);
                        return;
                    }
                    let j = match item {
                        Item::Stream(j) => Some(j),
                        Item::Unit(i) => {
                            let u = &mut self.p.units[i];
                            let kind = u.kind;
                            heading(ui, &format!("{kind:?}"));
                            if self.view == 1 {
                                ui.label("Block group");
                                ui.add(TextEdit::singleline(&mut u.block).char_limit(24).hint_text("Shared group name"));
                            }
                            if kind == Kind::Heater {
                                ui.label("Heat duty • negative for cooling");
                                ui.add(DragValue::new(&mut u.duty).suffix(" kW").speed(1.).range(-1e9..=1e9));
                            }
                            if kind == Kind::Tank {
                                ui.label("Well-mixed, steady level, no accumulation.");
                            }
                            let ins = self.p.inputs(i);
                            let out = self.p.output(i);
                            for j in ins.iter().copied().chain(out) {
                                let label = if Some(j) == out { "Outlet" } else { "Inlet" };
                                if ui.link(format!("{label}    {}", self.p.streams[j].tag)).clicked() {
                                    self.select(Item::Stream(j));
                                }
                            }
                            if !kind.accepts(ins.len()) && kind != Kind::Feed && ins.is_empty() {
                                ui.weak("Connect a stream.");
                            }
                            if kind == Kind::Mixer && ins.len() < 2 {
                                ui.weak("Connect two or more feeds.");
                            }
                            if kind == Kind::Outlet {
                                ins.first().copied()
                            } else {
                                out
                            }
                        }
                    };
                    let Some(j) = j else {
                        ui.weak("Connect the port on the canvas to edit stream values.");
                        return;
                    };
                    let s = &mut self.p.streams[j];
                    let feed = self.p.units[s.from].kind == Kind::Feed;
                    let state = if self.r.failed() {
                        State::default()
                    } else {
                        self.r.states.get(j).copied().unwrap_or_default()
                    };
                    heading(ui, &format!("Stream   /   {}", s.tag));
                    field(ui, "Flow", &mut s.mass, state.mass, &mut s.hourly, ["kg/s", "kg/h"], 3600., 0.);
                    field(ui, "Temperature", &mut s.temp, state.temp, &mut s.fahrenheit, ["°C", "°F"], 1.8, 32.);
                    ui.checkbox(&mut s.pin, "Pin results to flowsheet");
                    if self.view == 2 {
                        heading(ui, "P&ID symbols");
                        ui.label("Valve tag");
                        ui.add(TextEdit::singleline(&mut s.valve).char_limit(10).hint_text("e.g. FV-101"));
                        ui.label("Instrument tag");
                        ui.add(TextEdit::singleline(&mut s.instrument).char_limit(10).hint_text("e.g. FIC-101"));
                        if !s.instrument.is_empty() && !s.valve.is_empty() {
                            ui.checkbox(&mut s.signal, "Control signal to valve");
                        }
                        ui.weak("Tags add drawing symbols only. Clear a tag to remove its symbol.");
                    }
                    composition(ui, s, state, feed, &mut self.search);
                    ui.collapsing("Pipe details", |ui| pipe(ui, &mut s.pipe));
                    if let Some(i) = s.to {
                        if ui.button("Disconnect inlet").clicked() {
                            s.end = self.p.units[i].pos.map(|[x, y]| [x - 110., y]);
                            s.to = None;
                        }
                    }
                });
            });
        });
    }
    fn calculation(&self, ui: &mut Ui, item: Item) {
        let i = match item {
            Item::Unit(i) => i,
            Item::Stream(j) => self.p.streams[j].from,
        };
        let ins = self.p.inputs(i);
        let out = self.p.output(i);
        heading(ui, "Steady-state balance");
        ui.label("Total mass in = total mass out");
        ui.label("Component flow = flow × mass fraction");
        ui.label("Enthalpy flow = mass flow × Cp × temperature");
        ui.label("Enthalpy in + heat duty = enthalpy out");
        if self.r.failed() || self.r.states.is_empty() {
            ui.weak("Run a connected flowsheet to see values.");
            return;
        }
        let mut sum = 0.;
        let mut energy = 0.;
        for j in ins.iter().copied().chain(out) {
            let x = self.r.states[j];
            let sign = if Some(j) == out { -1. } else { 1. };
            heading(
                ui,
                &format!(
                    "{}   /   {}",
                    self.p.streams[j].tag,
                    if sign > 0. { "In" } else { "Out" }
                ),
            );
            let m = x.mass.unwrap();
            let w = x.mix.unwrap();
            ui.label(format!("{m:.5} kg/s"));
            sum += sign * m;
            for k in 0..3 {
                if w[k] > 0. {
                    ui.label(format!("{}   {:.5} kg/s", FLUIDS[k], m * w[k]));
                }
            }
            if let Some(q) = x.heat() {
                energy += sign * q;
                ui.label(format!(
                    "{m:.4} × {:.4} × {:.3}\n= {q:.4} kW",
                    capacity(w),
                    x.temp.unwrap()
                ));
            } else {
                ui.weak("Temperature unknown");
            }
        }
        if let Some(j) = out.filter(|_| !ins.is_empty()) {
            let duty = if self.p.units[i].kind == Kind::Heater {
                self.p.units[i].duty
            } else {
                0.
            };
            heading(ui, "Outlet calculation");
            let terms = ins
                .iter()
                .map(|k| format!("{:.4}", self.r.states[*k].mass.unwrap()))
                .collect::<Vec<_>>()
                .join(" + ");
            let x = self.r.states[j];
            let mass = x.mass.unwrap();
            ui.label(format!("{terms} = {mass:.4} kg/s"));
            if self.r.balance.is_some() {
                let incoming = ins
                    .iter()
                    .map(|k| self.r.states[*k].heat().unwrap())
                    .sum::<f64>();
                ui.label("Temperature = (enthalpy in + duty) / (outlet flow × outlet Cp)");
                ui.label(format!(
                    "({incoming:.3} + {duty:.3}) / ({mass:.4} × {:.4})",
                    capacity(x.mix.unwrap())
                ));
                ui.strong(format!("Outlet   {:.4} °C", x.temp.unwrap()));
            }
            heading(ui, "Residuals");
            ui.label(format!("Mass   {sum:.3e} kg/s"));
            if self.r.balance.is_some() {
                ui.label(format!(
                    "Duty   {duty:.3} kW\nEnergy   {:.3e} kW",
                    energy + duty
                ));
            }
        }
        ui.separator();
        ui.weak("Ideal liquid at 1 atm. Constant mass-weighted Cp in kJ/(kg K), enthalpy reference 0 °C. No phase change, heat of mixing or pressure drop.");
    }
}
