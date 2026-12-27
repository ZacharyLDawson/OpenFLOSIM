use super::*;

#[derive(Clone, Copy)]
struct Load {
    inlet: f64,
    outlet: f64,
    rate: f64, // mass flow times heat capacity, kW/K
}

impl Load {
    fn from_solution(p: &Project, r: &Solution, i: usize) -> Option<Self> {
        let inlet = r.states.get(*p.inputs(i).first()?)?;
        let outlet = r.states.get(p.output(i)?)?;
        let rate = inlet.mass? * inlet.cp;
        (rate.is_finite() && rate > 0.).then_some(Self {
            inlet: inlet.temp?,
            outlet: outlet.temp?,
            rate,
        })
    }

    fn duty(self) -> f64 {
        self.rate * (self.outlet - self.inlet)
    }

    fn shifted(self, approach: f64) -> (f64, f64, f64) {
        // Positive heat release for a cooling process stream.
        let sign = (self.inlet - self.outlet).signum();
        let shift = -0.5 * approach * sign;
        (
            self.inlet.min(self.outlet) + shift,
            self.inlet.max(self.outlet) + shift,
            self.rate * sign,
        )
    }

    fn lmtd(self, utility_in: f64, utility_out: f64) -> Option<f64> {
        let heating = self.outlet > self.inlet;
        let sign = if heating { 1. } else { -1. };
        if (utility_in - utility_out) * sign < 0. || self.inlet == self.outlet {
            return None;
        }
        let a = sign * (utility_in - self.outlet);
        let b = sign * (utility_out - self.inlet);
        if a <= 0. || b <= 0. {
            return None;
        }
        Some(if (a - b).abs() < 1e-9 {
            0.5 * (a + b)
        } else {
            (a - b) / ((a - b) / b).ln_1p()
        })
    }
}

// Problem table method, NPTEL Heat Integration, module 4, lecture 11.
// https://archive.nptel.ac.in/content/storage2/courses/103107094/module4/lecture2/Problem%20Table%20Analysis.pdf
fn cascade(loads: &[Load], approach: f64) -> Vec<(f64, f64)> {
    let intervals: Vec<_> = loads
        .iter()
        .filter(|s| s.inlet != s.outlet)
        .map(|s| s.shifted(approach))
        .collect();
    let mut levels: Vec<_> = intervals
        .iter()
        .flat_map(|(lo, hi, _)| [*lo, *hi])
        .collect();
    levels.sort_by(|a, b| b.total_cmp(a));
    levels.dedup();
    let Some(&top) = levels.first() else {
        return vec![];
    };
    let mut points = vec![(top, 0.)];
    let mut running = 0.;
    let mut lowest = 0_f64;
    for pair in levels.windows(2) {
        let rate: f64 = intervals
            .iter()
            .filter(|(lo, hi, _)| *lo <= pair[1] && *hi >= pair[0])
            .map(|s| s.2)
            .sum();
        running += rate * (pair[0] - pair[1]);
        lowest = lowest.min(running);
        points.push((pair[1], running));
    }
    for (_, q) in &mut points {
        *q -= lowest;
    }
    points
}

pub struct Panel {
    pub open: bool,
    index: usize,
    utility_in: f64,
    utility_out: f64,
    u: f64,
    area: f64,
    approach: f64,
    capital_per_area: f64,
    heat_tariff: f64,
    cooling_tariff: f64,
    hours: f64,
}

impl Default for Panel {
    fn default() -> Self {
        Self {
            open: false,
            index: 0,
            utility_in: 90.,
            utility_out: 75.,
            u: 500.,
            area: 10.,
            approach: 10.,
            capital_per_area: 0.,
            heat_tariff: 0.,
            cooling_tariff: 0.,
            hours: 8000.,
        }
    }
}

impl Panel {
    pub fn show(&mut self, ctx: &Context, p: &Project, r: &Solution) {
        if !self.open {
            return;
        }
        let mut open = true;
        Window::new("Heat integration and rating")
            .open(&mut open)
            .default_width(655.)
            .vscroll(true)
            .show(ctx, |ui| {
                let exchangers: Vec<_> = p
                    .units
                    .iter()
                    .enumerate()
                    .filter_map(|(i, u)| (u.kind == Kind::HeatExchanger).then_some(i))
                    .collect();
                if p.mass_only
                    || r.failed()
                    || exchangers.is_empty()
                    || r.states.len() != p.streams.len()
                {
                    ui.label("Solve a thermal flowsheet containing at least one heat exchanger.");
                    return;
                }
                let Some(loads) = exchangers
                    .iter()
                    .map(|i| Load::from_solution(p, r, *i))
                    .collect::<Option<Vec<_>>>()
                else {
                    ui.label("Specify enough temperatures to solve all exchanger streams.");
                    return;
                };
                self.index = self.index.min(loads.len() - 1);
                ComboBox::from_label("Exchanger")
                    .selected_text(&p.units[exchangers[self.index]].tag)
                    .show_ui(ui, |ui| {
                        for (k, i) in exchangers.iter().enumerate() {
                            ui.selectable_value(&mut self.index, k, &p.units[*i].tag);
                        }
                    });
                self.rating(ui, loads[self.index]);
                self.targets(ui, &loads);
            });
        self.open = open;
    }

    fn rating(&mut self, ui: &mut Ui, load: Load) {
        heading(
            ui,
            "Countercurrent exchanger • constant U, correction factor 1",
        );
        ui.label(format!(
            "Process  {:.2} → {:.2} °C      Duty  {:+.2} kW",
            load.inlet,
            load.outlet,
            load.duty()
        ));
        ui.horizontal_wrapped(|ui| {
            ui.add(
                DragValue::new(&mut self.utility_in)
                    .prefix("Utility in  ")
                    .suffix(" °C")
                    .range(-273.14..=1e5),
            );
            ui.add(
                DragValue::new(&mut self.utility_out)
                    .prefix("Utility out  ")
                    .suffix(" °C")
                    .range(-273.14..=1e5),
            );
        });
        ui.horizontal_wrapped(|ui| {
            ui.add(
                DragValue::new(&mut self.u)
                    .prefix("U  ")
                    .suffix(" W/(m² K)")
                    .range(0.001..=1e7),
            );
            ui.add(
                DragValue::new(&mut self.area)
                    .prefix("Installed  ")
                    .suffix(" m²")
                    .range(0.0..=1e7)
                    .speed(0.1),
            );
            ui.add(
                DragValue::new(&mut self.capital_per_area)
                    .prefix("Cost  ")
                    .suffix(" £/m²")
                    .range(0.0..=1e9),
            );
        });
        let Some(delta) = load.lmtd(self.utility_in, self.utility_out) else {
            ui.colored_label(
                RED,
                "Use a nonzero duty, opposing heat transfer and positive terminal approaches.",
            );
            return;
        };
        let flux = self.u * delta / 1000.;
        let required = load.duty().abs() / flux;
        ui.strong(format!(
            "LMTD  {delta:.2} K     Required  {required:.3} m²     UA ΔTlm  {:.2} kW",
            flux * self.area
        ));
        ui.label(format!(
            "Area margin  {:+.1}% at the specified temperatures",
            100. * (self.area / required - 1.)
        ));
        if self.capital_per_area > 0. {
            ui.label(format!(
                "Selected exchanger CAPEX at required area   £{:.2}",
                self.capital_per_area * required
            ));
        }
    }

    fn targets(&mut self, ui: &mut Ui, loads: &[Load]) {
        heading(ui, "Pinch targets • all solved exchanger process streams");
        ui.add(
            DragValue::new(&mut self.approach)
                .prefix("Minimum approach  ")
                .suffix(" K")
                .range(0.0..=10000.)
                .speed(0.5),
        );
        let points = cascade(loads, self.approach);
        let (Some(&(_, hot)), Some(&(_, cold))) = (points.first(), points.last()) else {
            ui.label("All exchanger duties are zero.");
            return;
        };
        let heating: f64 = loads.iter().map(|l| l.duty().max(0.)).sum();
        ui.strong(format!(
            "Minimum heat  {hot:.2} kW     Minimum cooling  {cold:.2} kW     Recovery  {:.2} kW",
            (heating - hot).max(0.)
        ));
        ui.collapsing("Heat cascade", |ui| {
            Grid::new("heat_cascade").striped(true).show(ui, |ui| {
                ui.strong("Shifted °C");
                ui.strong("Residual kW");
                ui.strong("Pinch");
                ui.end_row();
                for (t, q) in points {
                    ui.label(format!("{t:.3}"));
                    ui.label(format!("{q:.3}"));
                    ui.label(if q.abs() < 1e-8 { "Zero residual" } else { "" });
                    ui.end_row();
                }
            });
        });
        ui.horizontal_wrapped(|ui| {
            ui.add(
                DragValue::new(&mut self.hours)
                    .range(0.0..=8784.)
                    .suffix(" h/year"),
            );
            ui.add(
                DragValue::new(&mut self.heat_tariff)
                    .range(0.0..=1e6)
                    .speed(0.001)
                    .prefix("Heating  ")
                    .suffix(" £/kWh"),
            );
            ui.add(
                DragValue::new(&mut self.cooling_tariff)
                    .range(0.0..=1e6)
                    .speed(0.001)
                    .prefix("Cooling  ")
                    .suffix(" £/kWh"),
            );
        });
        ui.label(format!(
            "Annual utility OPEX at targets   £{:.2}",
            self.hours * (self.heat_tariff * hot + self.cooling_tariff * cold)
        ));
        ui.weak("Enter local cost assumptions. Zero tariffs exclude the corresponding costs. Targets assume constant heat capacities and unrestricted heat exchange between streams.");
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn countercurrent_limits() {
        let l = Load {
            inlet: 30.,
            outlet: 60.,
            rate: 3.,
        };
        assert_eq!(l.lmtd(90., 60.), Some(30.));
        assert!(l.lmtd(60., 50.).is_none());
        assert!(l.lmtd(90., 100.).is_none());
    }
    #[test]
    fn utilities_close_energy_balance() {
        let hot = Load {
            inlet: 90.,
            outlet: 40.,
            rate: 2.,
        };
        let cold = Load {
            inlet: 20.,
            outlet: 90.,
            rate: 2.,
        };
        let points = cascade(&[hot, cold], 10.);
        assert_eq!(points.first().unwrap().1, 40.);
        assert_eq!(points.last().unwrap().1, 0.);
        assert_eq!(cascade(&[hot], 10.).last().unwrap().1, 100.);
    }
}
