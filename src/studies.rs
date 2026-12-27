use super::*;

#[derive(Clone, Copy, PartialEq)]
enum Input {
    Flow(usize),
    Duty(usize),
    Rise(usize),
    Temperature(usize),
}
impl Input {
    fn label(self, p: &Project) -> String {
        match self {
            Self::Flow(i) => format!("{} flow (kg/s)", p.streams[i].tag),
            Self::Temperature(i) => format!("{} temperature (°C)", p.streams[i].tag),
            Self::Duty(i) => format!("{} duty (kW)", p.units[i].tag),
            Self::Rise(i) => format!("{} rise (kPa)", p.units[i].tag),
        }
    }
    fn set(self, p: &mut Project, x: f64) {
        match self {
            Self::Flow(i) => p.streams[i].mass = Some(x),
            Self::Temperature(i) => p.streams[i].temp = Some(x),
            Self::Duty(i) => p.units[i].duty = x,
            Self::Rise(i) => p.units[i].spec.pressure = x,
        }
    }
}
#[derive(Clone, Copy)]
struct Range {
    choice: usize,
    min: f64,
    max: f64,
}
impl Default for Range {
    fn default() -> Self {
        Self {
            choice: 0,
            min: 0.1,
            max: 5.,
        }
    }
}
impl Range {
    fn at(self, t: f64) -> f64 {
        self.min + (self.max - self.min) * t
    }
    fn edit(&mut self, ui: &mut Ui, choices: &[Input], p: &Project) {
        self.choice = self.choice.min(choices.len() - 1);
        ui.horizontal(|ui| {
            ComboBox::from_id_salt("input")
                .width(205.)
                .selected_text(choices[self.choice].label(p))
                .show_ui(ui, |ui| {
                    for (i, c) in choices.iter().enumerate() {
                        ui.selectable_value(&mut self.choice, i, c.label(p));
                    }
                });
            ui.label("Min");
            ui.add(DragValue::new(&mut self.min).speed(0.05));
            ui.label("Max");
            ui.add(DragValue::new(&mut self.max).speed(0.05));
        });
    }
}
pub struct Panel {
    pub jump: Option<Item>,
    pub open: bool,
    pub page: usize,
    from: usize,
    to: usize,
    factor: f64,
    offset: f64,
    range: [Range; 2],
    metric: usize,
    target: f64,
    message: String,
}
impl Default for Panel {
    fn default() -> Self {
        Self {
            jump: None,
            open: false,
            page: 0,
            from: 0,
            to: 1,
            factor: 1.,
            offset: 0.,
            range: [
                Range::default(),
                Range {
                    choice: 1,
                    ..Default::default()
                },
            ],
            metric: 0,
            target: 3.,
            message: String::new(),
        }
    }
}
fn stream(ui: &mut Ui, id: &str, p: &Project, i: &mut usize) {
    *i = (*i).min(p.streams.len() - 1);
    ComboBox::from_id_salt(id)
        .selected_text(&p.streams[*i].tag)
        .show_ui(ui, |ui| {
            for (k, s) in p.streams.iter().enumerate() {
                ui.selectable_value(i, k, &s.tag);
            }
        });
}
fn adjust(range: Range, target: f64, mut eval: impl FnMut(f64) -> Option<f64>) -> Option<f64> {
    let (mut a, mut b) = (range.min, range.max);
    let left = eval(a)? - target;
    let right = eval(b)? - target;
    if left * right > 0. {
        return None;
    }
    if left == 0. {
        return Some(a);
    }
    if right == 0. {
        return Some(b);
    }
    for _ in 0..60 {
        let x = 0.5 * (a + b);
        let error = eval(x)? - target;
        if error.abs() < 1e-8 * (1. + target.abs()) {
            return Some(x);
        }
        if error.signum() == left.signum() {
            a = x;
        } else {
            b = x;
        }
    }
    None
}
impl Panel {
    pub fn show(&mut self, ctx: &Context, p: &mut Project, r: &Solution, advanced: bool) {
        if !self.open {
            return;
        }
        let mut open = true;
        Window::new(if advanced {
            "Flowsheet analysis"
        } else {
            "Degrees of freedom"
        })
        .id(Id::unique("analysis"))
        .vscroll(true)
        .open(&mut open)
        .default_size([565., 435.])
        .default_pos(ctx.content_rect().center() - vec2(283., 240.))
        .show(ctx, |ui| {
            self.body(ui, p, r, advanced);
        });
        self.open = open;
    }
    fn balance_report(&mut self, ui: &mut Ui, p: &Project, r: &Solution) {
        let d = degrees(p, &r.states);
        let missing = d.free.len();
        let (status, color) = if d.conflicts > 0 {
            ("Conflicting specifications", RED)
        } else if r.failed() {
            ("Check the flowsheet", AMBER)
        } else if missing > 0 {
            ("More information needed", AMBER)
        } else if r.states.is_empty() {
            ("Run to check the model", BLUE)
        } else if d.partial {
            ("All flows determined at this split", TEAL)
        } else {
            ("All balance inputs supplied", TEAL)
        };
        ui.horizontal(|ui| {
            ui.label(RichText::new(format!("{missing}")).size(32.).color(color));
            ui.vertical(|ui| {
                ui.label(theme::title(status).color(color));
                ui.weak(if missing == 1 {
                    "degree of freedom"
                } else {
                    "degrees of freedom"
                });
            });
        });
        if d.conflicts > 0 {
            ui.label("Clear one of the conflicting inputs and run again.");
        }
        for issue in r.issues.iter().filter(|i| !i.warning).take(4) {
            ui.horizontal_wrapped(|ui| {
                for &item in &issue.targets {
                    let name = match item {
                        Item::Unit(i) => &p.units[i].tag,
                        Item::Stream(i) => &p.streams[i].tag,
                    };
                    if ui.link(name).clicked() {
                        self.jump = Some(item);
                    }
                }
                ui.label(&issue.message);
            });
        }
        if missing > 0 {
            heading(ui, "Where to enter a value");
            ui.weak("Select a stream to open its properties. These are possible choices for the free variables.");
            Grid::new("balance_steps")
                .striped(true)
                .min_col_width(80.)
                .show(ui, |ui| {
                    for label in ["Stream", "From", "Input to review"] {
                        ui.strong(label);
                    }
                    ui.end_row();
                    for &j in &d.free {
                        let n = p.streams.len();
                        let k = j % n;
                        let s = &p.streams[k];
                        if ui.link(&s.tag).clicked() {
                            self.jump = Some(Item::Stream(k));
                        }
                        ui.label(&p.units[s.from].tag);
                        ui.label(if j < n {
                            "Flow"
                        } else if s.temp.is_some() {
                            "Mass flow or composition"
                        } else {
                            "Temperature, once flow is known"
                        });
                        ui.end_row();
                    }
                });
        }
        if missing == 0 && d.conflicts == 0 && !r.failed() && !r.states.is_empty() {
            heading(ui, "Stream specifications");
            Grid::new("solved_review")
                .striped(true)
                .spacing(vec2(23., 5.))
                .show(ui, |ui| {
                    for t in ["Stream", "Source", "Flow", "Basis"] {
                        ui.strong(t);
                    }
                    ui.end_row();
                    for (j, (stream, state)) in p.streams.iter().zip(&r.states).enumerate() {
                        if ui
                            .link(&stream.tag)
                            .on_hover_text("Open stream properties")
                            .clicked()
                        {
                            self.jump = Some(Item::Stream(j));
                        }
                        ui.label(&p.units[stream.from].tag);
                        ui.monospace(
                            state
                                .mass
                                .map(|m| {
                                    stream.phase_flow(p.data, state.mix, m, state.phase_density)
                                })
                                .unwrap_or_else(|| "Unknown".into()),
                        );
                        let linked = p.links.iter().any(|l| l.target == j);
                        ui.colored_label(
                            if stream.mass.is_some() { INK } else { TEAL },
                            if stream.mass.is_some() {
                                "Specified"
                            } else if linked {
                                "Set link"
                            } else {
                                "Calculated"
                            },
                        );
                        ui.end_row();
                    }
                });
        }
        ui.separator();
        ui.label(format!(
            "{} variables − {} independent equations = {} free",
            d.variables, d.rank, missing
        ));
        if d.partial {
            ui.weak(if p.mass_only{"Local estimate for mass flow. Changing composition or recovery can change this count."}else{"Local estimate with fixed splits. Check pressure and composition separately."});
        }
        ui.collapsing("Equations and assumptions",|ui|{
            for (title,v) in [("Variables",d.variables),("Equations",d.equations),("Independent equations",d.rank),("Inconsistent equations",d.conflicts)]{
                ui.horizontal(|ui|{ui.add_sized([205.,21.],Label::new(title));ui.monospace(v.to_string());});
            }
            ui.weak(if p.mass_only{"Counts stream mass flows and Set links."}else{"Counts mass and sensible enthalpy rates with known heat capacities. Hydraulic equations are excluded."});
        });
    }
    fn body(&mut self, ui: &mut Ui, p: &mut Project, r: &Solution, advanced: bool) {
        if !advanced {
            self.page = 0;
        }
        if advanced {
            ui.horizontal_wrapped(|ui| {
                for (i, label) in [
                    "Degrees of freedom",
                    "Set",
                    "Adjust",
                    "Optimise",
                    "Monte Carlo",
                ]
                .iter()
                .enumerate()
                {
                    if (advanced || i == 0)
                        && ui.selectable_value(&mut self.page, i, *label).clicked()
                    {
                        self.message.clear();
                    }
                }
            });
            ui.separator();
        }
        if p.streams.is_empty() {
            ui.label("Connect a feed to start the analysis.");
            return;
        }
        if self.page == 0 {
            self.balance_report(ui, p, r);
            return;
        }
        if self.page == 1 {
            ui.label("Target flow = factor × source flow + offset (kg/s)");
            ui.horizontal(|ui| {
                ui.label("Source");
                stream(ui, "source", p, &mut self.from);
                ui.label("Target");
                stream(ui, "target", p, &mut self.to);
            });
            ui.horizontal(|ui| {
                ui.add(
                    DragValue::new(&mut self.factor)
                        .prefix("Factor  ")
                        .speed(0.01),
                );
                ui.add(
                    DragValue::new(&mut self.offset)
                        .prefix("Offset  ")
                        .speed(0.01),
                );
                if ui
                    .add_enabled(
                        self.from != self.to && !p.links.iter().any(|l| l.target == self.to),
                        Button::new("Add link"),
                    )
                    .clicked()
                {
                    p.links.push(FlowLink {
                        source: self.from,
                        target: self.to,
                        factor: self.factor,
                        offset: self.offset,
                    });
                }
            });
            ui.label("Clear the target's specified flow to let the solver determine it.");
            let mut remove = None;
            for (i, l) in p.links.iter().enumerate() {
                ui.horizontal(|ui| {
                    ui.label(format!(
                        "{} = {} × {} + {} kg/s",
                        p.streams[l.target].tag, l.factor, p.streams[l.source].tag, l.offset
                    ));
                    if ui.button("Remove").clicked() {
                        remove = Some(i);
                    }
                });
            }
            if let Some(i) = remove {
                p.links.remove(i);
            }
            return;
        }
        let mut choices = vec![];
        for (j, s) in p.streams.iter().enumerate() {
            if p.units[s.from].kind == Kind::Feed {
                choices.push(Input::Flow(j));
                if !p.mass_only {
                    choices.push(Input::Temperature(j));
                }
            }
        }
        if !p.mass_only {
            for (i, u) in p.units.iter().enumerate() {
                match u.kind {
                    Kind::Pump if !u.equipment.use_curve => choices.push(Input::Rise(i)),
                    Kind::HeatExchanger => choices.push(Input::Duty(i)),
                    _ => {}
                }
            }
        }
        let count = if self.page == 2 { 1 } else { 2 };
        if choices.len() < count {
            ui.label("Add more feed or equipment variables for this study.");
            return;
        }
        heading(ui, "Manipulated variables");
        for i in 0..count {
            ui.push_id(i, |ui| self.range[i].edit(ui, &choices, p));
        }
        let first = choices[self.range[0].choice];
        let second = choices[self.range[1].choice.min(choices.len() - 1)];
        if (count == 2 && first == second) || self.range[..count].iter().any(|x| x.min >= x.max) {
            ui.label("Choose different variables with increasing bounds.");
            return;
        }
        heading(ui, "Response");
        if p.mass_only {
            self.metric = 0;
        }
        ui.horizontal_wrapped(|ui| {
            stream(ui, "response", p, &mut self.to);
            for (i, name) in ["kg/s", "°C", "kPa abs", "kW"].iter().enumerate() {
                if !p.mass_only || i == 0 {
                    ui.selectable_value(&mut self.metric, i, *name);
                }
            }
            if self.page != 4 {
                ui.add(
                    DragValue::new(&mut self.target)
                        .prefix("Target  ")
                        .speed(0.1),
                );
            }
        });
        let button = match self.page {
            2 => "Solve and apply",
            3 => "Find closest target and apply",
            _ => "Sample 100 cases",
        };
        ui.label(match self.page {
            2 => "Both bounds must solve and bracket the target.",
            3 => "11 × 11 grid search. Invalid cases are skipped.",
            _ => {
                "Independent uniform inputs with a fixed seed. Results describe the sampled cases."
            }
        });
        if ui.button(button).clicked() {
            let mut trial = p.clone();
            let mut evaluate = |x, y| {
                first.set(&mut trial, x);
                if count == 2 {
                    second.set(&mut trial, y);
                }
                let result = solve(&trial);
                if result.failed() {
                    return None;
                }
                let z = result.states[self.to];
                match self.metric {
                    0 => z.mass,
                    1 => z.temp,
                    2 => z.pressure,
                    _ => z.heat(),
                }
            };
            self.message = if self.page == 2 {
                if let Some(x) = adjust(self.range[0], self.target, |x| evaluate(x, 0.)) {
                    first.set(p, x);
                    format!("Applied {} = {x:.6}", first.label(p))
                } else {
                    "No converged root. Check the bounds and free the response.".into()
                }
            } else if self.page == 3 {
                let mut best = None;
                let mut error = f64::INFINITY;
                for i in 0..=10 {
                    for j in 0..=10 {
                        let x = self.range[0].at(i as f64 / 10.);
                        let y = self.range[1].at(j as f64 / 10.);
                        if let Some(z) = evaluate(x, y) {
                            if (z - self.target).abs() < error {
                                error = (z - self.target).abs();
                                best = Some((x, y, z));
                            }
                        }
                    }
                }
                if let Some((x, y, z)) = best {
                    first.set(p, x);
                    second.set(p, y);
                    format!(
                        "Applied {x:.5} and {y:.5}   •   Response {z:.5}   •   Error {error:.5}"
                    )
                } else {
                    "No feasible grid points.".into()
                }
            } else {
                let mut seed = 42376_u64;
                let mut uniform = || {
                    seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1);
                    (seed >> 32) as f64 / 4294967296.
                };
                let mut values: Vec<f64> = (0..100)
                    .filter_map(|_| {
                        evaluate(self.range[0].at(uniform()), self.range[1].at(uniform()))
                    })
                    .collect();
                values.sort_by(f64::total_cmp);
                if values.is_empty() {
                    "No valid samples.".into()
                } else {
                    let q = |pct: usize| values[(values.len() - 1) * pct / 100];
                    format!(
                        "{} valid    P05 {:.4}    Median {:.4}    P95 {:.4}",
                        values.len(),
                        q(5),
                        q(50),
                        q(95)
                    )
                }
            };
        }
        ui.colored_label(BLUE, &self.message);
    }
}
#[test]
fn target_bisection() {
    assert!((adjust(Range::default(), 4., |x| Some(x * x)).unwrap() - 2.).abs() < 1e-6);
    assert!(adjust(Range::default(), -2., Some).is_none());
}
