use super::*;
use std::collections::VecDeque;
use std::time::Duration;

pub fn example() -> Project {
    let mut project = Project::default();
    for (kind, pos) in [
        (Kind::Feed, [100., 100.]),
        (Kind::Feed, [100., 350.]),
        (Kind::Tank, [420., 225.]),
        (Kind::Outlet, [740., 225.]),
    ] {
        project.add(kind, pos);
    }
    for (i, rate, temp) in [(0, 2., 20.), (1, 1., 80.)] {
        let j = project.connect(i, Some(2), [0.; 2]);
        project.streams[j].mass = Some(rate);
        project.streams[j].temp = Some(temp);
    }
    project.connect(2, Some(3), [0.; 2]);
    project
}

#[derive(Clone)]
struct Inlet {
    tag: String,
    rate: f64,
    temperature: f64,
    density: f64,
    cp: f64,
}

#[derive(Clone, Copy)]
struct Contents {
    mass: f64,
    volume: f64,
    heat_capacity: f64,
    heat: f64,
}

impl Contents {
    fn temperature(&self) -> Option<f64> {
        (self.heat_capacity > 0.).then(|| self.heat / self.heat_capacity)
    }

    // For any conserved extensive quantity X, perfect mixing gives
    // d(X/M)/dt = (X_in - F_in X/M) / M. With fixed rates during a
    // step, M(t) is linear and the specific quantities relax exactly.
    fn after(self, feed: Contents, draw: f64, dt: f64) -> Self {
        let net = feed.mass - draw;
        let mass = (self.mass + net * dt).max(0.);
        let old_weight = if mass == 0. || self.mass == 0. {
            0.
        } else if feed.mass == 0. {
            1.
        } else {
            let integral = if net == 0. {
                dt / self.mass
            } else {
                (net * dt / self.mass).ln_1p() / net
            };
            (-feed.mass * integral).exp()
        };
        let retained = if self.mass > 0. {
            mass * old_weight / self.mass
        } else {
            0.
        };
        let added = if feed.mass > 0. {
            mass * (1. - old_weight) / feed.mass
        } else {
            0.
        };
        Self {
            mass,
            volume: retained * self.volume + added * feed.volume,
            heat_capacity: retained * self.heat_capacity + added * feed.heat_capacity,
            heat: retained * self.heat + added * feed.heat,
        }
    }
}

fn inlet_totals(inlets: &[Inlet]) -> Contents {
    let mut feed = Contents {
        mass: 0.,
        volume: 0.,
        heat_capacity: 0.,
        heat: 0.,
    };
    for inlet in inlets {
        feed.mass += inlet.rate;
        feed.volume += inlet.rate / inlet.density;
        feed.heat_capacity += inlet.rate * inlet.cp;
        feed.heat += inlet.rate * inlet.cp * inlet.temperature;
    }
    feed
}

struct Controller {
    automatic: bool,
    target: f64,
    gain: f64,
    integral_time: f64,
    derivative_time: f64,
    bias: f64,
    last_fill: f64,
    max_draw: f64,
}

impl Controller {
    fn draw(&mut self, fill: f64, dt: f64) -> f64 {
        let error = fill - self.target;
        let slope = (fill - self.last_fill) / dt;
        self.last_fill = fill;
        let output = self.bias + self.gain * (error + self.derivative_time * slope);
        // Conditional integration keeps the integral from growing into a limit.
        if self.integral_time > 0.
            && ((error > 0. && output < self.max_draw) || (error < 0. && output > 0.))
        {
            self.bias =
                (self.bias + self.gain * error * dt / self.integral_time).clamp(0., self.max_draw);
        }
        output.clamp(0., self.max_draw)
    }
}

#[derive(Clone, Copy)]
struct Sample {
    time: f64,
    fill: f64,
    temperature: Option<f64>,
    inflow: f64,
    draw: f64,
}

struct Tank {
    capacity: f64,
    contents: Contents,
    inlets: Vec<Inlet>,
    nominal: Vec<Inlet>,
    draw: f64,
    control: Controller,
    time: f64,
    running: bool,
    speed: f64,
    history: VecDeque<Sample>,
    alarm: &'static str,
}

impl Tank {
    fn initialise(p: &Project, r: &Solution, i: usize) -> Result<Self, &'static str> {
        if p.mass_only {
            return Err("Clear Mass balance only and run with liquid properties and temperatures.");
        }
        let Some(unit) = p.units.get(i).filter(|u| u.kind == Kind::Tank) else {
            return Err("Add a tank and connect its inlet and outlet streams.");
        };
        if r.failed() || r.states.len() != p.streams.len() || p.output(i).is_none() {
            return Err("Solve the steady-state flowsheet first.");
        }
        let mut inlets = Vec::new();
        for j in p.inputs(i) {
            let state = r.states[j];
            let (Some(rate), Some(temperature), Some(w)) = (state.mass, state.temp, state.mix)
            else {
                return Err("Specify each inlet flow, composition and temperature.");
            };
            let density = p.streams[j]
                .available_density(p.data, w)
                .ok_or("Specify a density for each inlet.")?;
            let cp = p.data.cp(w);
            if ![density, cp, rate].iter().all(|v| v.is_finite() && *v > 0.)
                || !temperature.is_finite()
            {
                return Err("Check inlet flows, density, heat capacity and temperature.");
            }
            inlets.push(Inlet {
                tag: p.streams[j].tag.clone(),
                rate,
                temperature,
                density,
                cp,
            });
        }
        let feed = inlet_totals(&inlets);
        let capacity = unit.equipment.vessel_volume();
        if !(capacity.is_finite() && capacity > 0. && feed.mass > 0. && feed.volume > 0.) {
            return Err("Enter positive tank dimensions and inlet flows.");
        }
        let mut tank = Self {
            capacity,
            contents: feed,
            nominal: inlets.clone(),
            inlets,
            draw: feed.mass,
            control: Controller {
                automatic: false,
                target: 50.,
                gain: feed.mass / 10.,
                integral_time: 60.,
                derivative_time: 0.,
                bias: feed.mass,
                last_fill: 50.,
                max_draw: 2. * feed.mass,
            },
            time: 0.,
            running: false,
            speed: 10.,
            history: VecDeque::new(),
            alarm: "",
        };
        tank.reset(50.);
        Ok(tank)
    }

    fn fill(&self) -> f64 {
        100. * self.contents.volume / self.capacity
    }

    fn reset(&mut self, fill: f64) {
        self.time = 0.;
        self.alarm = "";
        self.running = false;
        self.inlets.clone_from(&self.nominal);
        let feed = inlet_totals(&self.inlets);
        self.draw = feed.mass;
        let duration = self.capacity * fill / 100. / feed.volume;
        self.contents = Contents {
            mass: feed.mass * duration,
            volume: feed.volume * duration,
            heat_capacity: feed.heat_capacity * duration,
            heat: feed.heat * duration,
        };
        self.control.last_fill = fill;
        self.control.bias = self.draw;
        self.control.max_draw = self.control.max_draw.max(self.draw);
        self.control.automatic = false;
        self.history.clear();
        self.record();
    }

    fn record(&mut self) {
        self.history.push_back(Sample {
            time: self.time,
            fill: self.fill(),
            temperature: self.contents.temperature(),
            inflow: inlet_totals(&self.inlets).mass,
            draw: self.draw,
        });
        if self.history.len() > 601 {
            self.history.pop_front();
        }
    }

    fn advance(&mut self, seconds: f64) {
        self.alarm = "";
        let feed = inlet_totals(&self.inlets);
        let mut remaining = seconds;
        while remaining > 1e-9 {
            let mut dt = remaining.min(0.25);
            let fill = self.fill();
            if self.control.automatic {
                self.draw = self.control.draw(fill, dt);
            }
            let drain = self.draw - feed.mass;
            let empty = drain > 0. && drain * dt >= self.contents.mass;
            if empty {
                dt = self.contents.mass / drain;
            }
            let mut next = self.contents.after(feed, self.draw, dt);
            if next.volume > self.capacity {
                let mut low = 0.;
                let mut high = dt;
                for _ in 0..48 {
                    let mid = (low + high) / 2.;
                    if self.contents.after(feed, self.draw, mid).volume > self.capacity {
                        high = mid;
                    } else {
                        low = mid;
                    }
                }
                dt = low;
                next = self.contents.after(feed, self.draw, dt);
                self.alarm =
                    "Tank full. Reduce inlet flow or increase outlet flow before resuming.";
            } else if empty {
                next = Contents {
                    mass: 0.,
                    volume: 0.,
                    heat_capacity: 0.,
                    heat: 0.,
                };
                self.alarm = "Tank empty. Restore inflow and reduce outlet flow before resuming.";
            }
            self.contents = next;
            self.time += dt;
            remaining -= dt;
            if !self.alarm.is_empty() {
                self.running = false;
                self.record();
                break;
            }
            if self
                .history
                .back()
                .is_none_or(|s| self.time - s.time >= 1. - 1e-9)
            {
                self.record();
            }
        }
    }

    fn controls(&mut self, ui: &mut Ui) {
        ui.horizontal_wrapped(|ui| {
            if ui
                .button(if self.running { "Pause" } else { "Start" })
                .clicked()
            {
                self.running = !self.running;
            }
            if ui
                .add_enabled(!self.running, Button::new("Step 1 s"))
                .clicked()
            {
                self.advance(1.);
            }
            if ui.button("Reset to steady state").clicked() {
                self.reset(50.);
            }
            ui.label("Speed");
            for speed in [1., 10., 60.] {
                ui.selectable_value(&mut self.speed, speed, format!("{speed}×"));
            }
            ui.strong(format!("{:.1} s", self.time));
        });
        ui.separator();
        ui.horizontal_wrapped(|ui| {
            ui.label("Scenarios");
            if ui
                .button("Start-up")
                .on_hover_text("Start at 10% fill with nominal feeds and the outlet shut")
                .clicked()
            {
                self.reset(10.);
                self.draw = 0.;
                self.history.clear();
                self.record();
                self.running = true;
            }
            if ui.button("Feed trip").clicked() {
                for f in &mut self.inlets {
                    f.rate = 0.;
                }
            }
            if ui.button("Restore feeds").clicked() {
                self.inlets.clone_from(&self.nominal);
            }
            if ui.button("Shut all flows").clicked() {
                for f in &mut self.inlets {
                    f.rate = 0.;
                }
                self.control.automatic = false;
                self.draw = 0.;
            }
        });
        Grid::new("dynamic_inlets").striped(true).show(ui, |ui| {
            ui.strong("Inlet");
            ui.strong("Mass flow");
            ui.strong("Temperature");
            ui.end_row();
            for f in &mut self.inlets {
                ui.label(&f.tag);
                ui.add(
                    DragValue::new(&mut f.rate)
                        .range(0.0..=1e9)
                        .speed(0.02)
                        .suffix(" kg/s"),
                );
                ui.add(
                    DragValue::new(&mut f.temperature)
                        .range(-273.14..=1e4)
                        .speed(0.2)
                        .suffix(" °C"),
                );
                ui.end_row();
            }
        });
        ui.separator();
        ui.horizontal_wrapped(|ui| {
            if ui
                .tick_box(&mut self.control.automatic, "Fill PID")
                .changed()
            {
                self.control.last_fill = self.fill();
                self.control.bias = self.draw;
            }
            ui.label("Outlet");
            ui.add_enabled(
                !self.control.automatic,
                DragValue::new(&mut self.draw)
                    .range(0.0..=self.control.max_draw)
                    .speed(0.02)
                    .suffix(" kg/s"),
            );
            ui.label("Max outlet");
            ui.add(
                DragValue::new(&mut self.control.max_draw)
                    .speed(0.05)
                    .range(1e-9..=1e9)
                    .suffix(" kg/s"),
            );
            self.draw = self.draw.min(self.control.max_draw);
        });
        if self.control.automatic {
            let c = &mut self.control;
            ui.horizontal_wrapped(|ui| {
                ui.add(
                    DragValue::new(&mut c.target)
                        .prefix("Target ")
                        .suffix(" %")
                        .range(0.0..=100.)
                        .speed(0.1),
                );
                ui.add(
                    DragValue::new(&mut c.gain)
                        .prefix("Kp ")
                        .suffix(" kg/s/%")
                        .range(0.0..=1e6)
                        .speed(0.01),
                );
                ui.add(
                    DragValue::new(&mut c.integral_time)
                        .prefix("Ti ")
                        .suffix(" s")
                        .range(0.0..=1e6)
                        .speed(1.),
                )
                .on_hover_text("Zero disables integral action");
                ui.add(
                    DragValue::new(&mut c.derivative_time)
                        .prefix("Td ")
                        .suffix(" s")
                        .range(0.0..=1e6)
                        .speed(0.1),
                );
            });
        }
        ui.separator();
        ui.horizontal_wrapped(|ui| {
            ui.strong(format!(
                "{:.3} / {:.3} m³",
                self.contents.volume, self.capacity
            ));
            ui.label(format!("{:.2} kg", self.contents.mass));
            if let Some(t) = self.contents.temperature() {
                ui.strong(format!("{t:.2} °C"));
            }
            ui.label(format!(
                "Net {:+.3} kg/s",
                inlet_totals(&self.inlets).mass - self.draw
            ));
        });
        ui.add(
            ProgressBar::new((self.fill() / 100.) as f32)
                .fill(TEAL)
                .text(format!("{:.2}% full", self.fill())),
        );
        if !self.alarm.is_empty() {
            ui.colored_label(RED, self.alarm);
        }
    }
}

#[derive(Default)]
pub struct Panel {
    visible: bool,
    projection: Option<[f64; 3]>,
    tank: Option<Tank>,
    source: Option<Project>,
    index: Option<usize>,
    issue: &'static str,
    chart: usize,
}

impl Panel {
    pub fn open(&mut self, p: &Project, r: &Solution, selected: Option<Item>) {
        self.visible = true;
        self.index = match selected {
            Some(Item::Unit(i)) if p.units.get(i).is_some_and(|u| u.kind == Kind::Tank) => Some(i),
            _ => p.units.iter().position(|u| u.kind == Kind::Tank),
        };
        self.load(p, r);
    }

    fn load(&mut self, p: &Project, r: &Solution) {
        self.source = Some(p.clone());
        self.issue = "";
        self.tank = None;
        let Some(i) = self.index else {
            self.issue = "Add a tank and connect its inlet and outlet streams.";
            return;
        };
        match Tank::initialise(p, r, i) {
            Ok(sim) => self.tank = Some(sim),
            Err(msg) => self.issue = msg,
        }
    }

    pub fn show(&mut self, ctx: &Context, p: &Project, r: &Solution) {
        if !self.visible {
            return;
        }
        let mut visible = true;
        Window::new("Tank dynamics")
            .open(&mut visible)
            .default_width(660.)
            .vscroll(true)
            .show(ctx, |ui| self.contents(ui, p, r));
        self.visible = visible;
    }

    fn contents(&mut self, ui: &mut Ui, p: &Project, r: &Solution) {
        let previous = self.index;
        let mut reload = false;
        ui.horizontal(|ui| {
            ComboBox::from_label("Tank")
                .selected_text(
                    self.index
                        .and_then(|i| p.units.get(i))
                        .filter(|u| u.kind == Kind::Tank)
                        .map_or("Choose", |u| u.tag.as_str()),
                )
                .show_ui(ui, |ui| {
                    for (i, unit) in p
                        .units
                        .iter()
                        .enumerate()
                        .filter(|(_, u)| u.kind == Kind::Tank)
                    {
                        ui.selectable_value(&mut self.index, Some(i), &unit.tag);
                    }
                });
            reload = ui.button("Reload steady state").clicked();
        });
        if previous != self.index || reload {
            self.load(p, r);
        }
        if self.source.as_ref() != Some(p) {
            if let Some(tank) = &mut self.tank {
                tank.running = false;
            }
            ui.colored_label(
                BLUE,
                "Flowsheet changed. Solve and reload the new steady state.",
            );
            return;
        }
        ui.collapsing("Inventory projection   /   constant density", |ui| {
            let Some(j) = self.index.and_then(|i| p.output(i)) else {
                ui.label("Connect a tank outlet.");
                return;
            };
            let Some((rate, rho)) = r
                .states
                .get(j)
                .and_then(|x| Some((x.mass?, p.streams[j].available_density(p.data, x.mix?)?)))
            else {
                ui.label("Solve the outlet flow and provide a density.");
                return;
            };
            ui.weak("Independent of the live simulation. Inflow equals the steady outlet flow.");
            let values = self.projection.get_or_insert([1., 0.5, 60.]);
            Grid::new("inventory").show(ui, |ui| {
                for (value, (label, unit)) in values.iter_mut().zip([
                    ("Initial volume", "m³"),
                    ("Outflow", "kg/s"),
                    ("Elapsed time", "s"),
                ]) {
                    ui.label(label);
                    ui.add(DragValue::new(value).range(0.0..=1e8).speed(0.1));
                    ui.label(unit);
                    ui.end_row();
                }
            });
            let [volume, draw, time] = *values;
            let v = volume + (rate - draw) * time / rho;
            if v <= 0. {
                ui.colored_label(AMBER, "Tank depleted");
            } else {
                ui.colored_label(TEAL, format!("Projected volume   {v:.4} m³"));
            }
        });
        let Some(tank) = &mut self.tank else {
            ui.colored_label(RED, self.issue);
            return;
        };
        ui.label(
            "Single well-mixed tank • initial fill 50% • local flow and temperature overrides",
        );
        if tank.running {
            let dt = ui.input(|i| i.unstable_dt).min(0.25) as f64 * tank.speed;
            tank.advance(dt);
            ui.ctx().request_repaint_after(Duration::from_millis(40));
        }
        tank.controls(ui);
        ui.horizontal(|ui| {
            ui.strong("History");
            for (i, label) in ["Fill", "Temperature", "Flow"].iter().enumerate() {
                ui.selectable_value(&mut self.chart, i, *label);
            }
        });
        trend(ui, tank, self.chart);
        ui.weak("Constant liquid properties and inlet compositions. Adiabatic mixing, additive volumes and a flow-controlled draw. Changes apply only in this window.");
    }
}

fn trend(ui: &mut Ui, tank: &Tank, chart: usize) {
    let (full, _) =
        ui.allocate_exact_size(vec2(ui.available_width().max(290.), 159.), Sense::hover());
    let rect = Rect::from_min_max(full.min + vec2(66., 12.), full.max - vec2(12., 26.));
    let painter = ui.painter();
    let value = |s: &Sample| match chart {
        1 => s.temperature,
        2 => Some(s.inflow),
        _ => Some(s.fill),
    };
    let mut low = 0_f64;
    let mut high = 100_f64;
    if chart == 1 {
        let temperatures = tank.history.iter().filter_map(value);
        low = temperatures.clone().fold(f64::INFINITY, f64::min).floor() - 1.;
        high = temperatures.fold(f64::NEG_INFINITY, f64::max).ceil() + 1.;
        if !low.is_finite() {
            low = 0.;
            high = 1.;
        }
    }
    if chart == 2 {
        high = tank
            .history
            .iter()
            .map(|s| s.inflow.max(s.draw))
            .fold(0.1_f64, f64::max)
            * 1.1;
    }
    let left = tank.history.front().map_or(0., |s| s.time);
    let span = (tank.time - left).max(30.);
    let point = |t: f64, y: f64| {
        pos2(
            rect.left() + ((t - left) / span) as f32 * rect.width(),
            rect.bottom() - ((y - low) / (high - low)) as f32 * rect.height(),
        )
    };
    painter.rect_filled(rect, 0., CANVAS);
    let unit = ["%", "°C", "kg/s"][chart];
    for i in 0..=4 {
        let y = low + (high - low) * (i as f64 / 4.);
        let start = point(left, y);
        painter.line_segment([start, point(left + span, y)], Stroke::new(1_f32, LINE));
        painter.text(
            start - vec2(4., 0.),
            Align2::RIGHT_CENTER,
            format!("{y:.1} {unit}"),
            FontId::proportional(12.),
            INK,
        );
    }
    for i in 0..=3 {
        let t = left + span * i as f64 / 3.;
        painter.text(
            point(t, low) + vec2(0., 4.),
            if i == 3 {
                Align2::RIGHT_TOP
            } else {
                Align2::CENTER_TOP
            },
            format!("{t:.0} s"),
            FontId::proportional(12.),
            INK,
        );
    }
    let series = |f: &dyn Fn(&Sample) -> Option<f64>, color| {
        let points: Vec<_> = tank
            .history
            .iter()
            .filter_map(|s| f(s).map(|y| point(s.time, y)))
            .collect();
        if let Some(last) = points.last() {
            painter.circle_filled(*last, 3., color);
        }
        if points.len() > 1 {
            painter.add(Shape::line(points, Stroke::new(2_f32, color)));
        }
    };
    series(&value, TEAL);
    if chart == 2 {
        series(&|s| Some(s.draw), BLUE);
        ui.horizontal(|ui| {
            ui.colored_label(TEAL, "Inlet total");
            ui.colored_label(BLUE, "Outlet");
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn demo() -> Tank {
        let p = example();
        Tank::initialise(&p, &solve(&p), 2).unwrap()
    }

    #[test]
    fn steady_state_and_thermal_response() {
        let mut tank = demo();
        let start = tank.contents;
        tank.advance(60.);
        assert!((tank.contents.temperature().unwrap() - 40.).abs() < 1e-9);
        assert!((tank.fill() - 50.).abs() < 1e-9);
        tank.inlets[1].temperature = 50.;
        tank.advance(60.);
        let expected = 30. + 10. * (-3. * 60. / start.mass).exp();
        assert!((tank.contents.temperature().unwrap() - expected).abs() < 1e-8);
    }

    #[test]
    fn empty_and_full_stop_at_event() {
        let mut tank = demo();
        for f in &mut tank.inlets {
            f.rate = 0.;
        }
        tank.draw = tank.contents.mass / 1.5;
        tank.advance(10.);
        assert!((tank.time - 1.5).abs() < 1e-9);
        assert!(tank.contents.temperature().is_none());
        tank.inlets.clone_from(&tank.nominal);
        tank.draw = 0.;
        tank.capacity = 2.5 * inlet_totals(&tank.inlets).volume;
        tank.advance(10.);
        assert!((tank.time - 4.).abs() < 1e-8);
        assert!((tank.fill() - 100.).abs() < 1e-8);
        assert!((tank.contents.temperature().unwrap() - 40.).abs() < 1e-8);
    }

    #[test]
    fn pid_rejects_inlet_step() {
        let mut tank = demo();
        tank.capacity = 1.;
        tank.reset(50.);
        tank.control.automatic = true;
        tank.inlets[0].rate += 1.;
        tank.advance(1200.);
        assert!((tank.draw - 4.).abs() < 1e-4);
        assert!((tank.fill() - 50.).abs() < 1e-4);
        assert!(tank.alarm.is_empty());
    }
}
