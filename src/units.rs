use super::*;
// Factors multiply the internal value to get a display value.
pub type Scales = &'static [(&'static str, f64)];
#[derive(Default, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct DisplayUnits {
    pub pressure: usize,
    pub density: usize,
    pub cp: usize,
    pub viscosity: usize,
    pub duty: usize,
}
pub const PRESSURE: Scales = &[
    ("kPa", 1.),
    ("Pa", 1000.),
    ("MPa", 0.001),
    ("bar", 0.01),
    ("mbar", 10.),
    ("atm", 1. / 101.325),
    ("psi", 1. / 6.894757293),
    ("Torr", 760. / 101.325),
    ("mmHg", 1. / 0.133322387415),
    ("inHg", 1. / 3.386389),
    ("kgf/cm²", 1. / 98.0665),
    ("mH₂O", 1. / 9.80665),
    ("hPa", 10.),
];
pub const DENSITY: Scales = &[
    ("kg/m³", 1.),
    ("g/L", 1.),
    ("g/cm³", 0.001),
    ("g/mL", 0.001),
    ("kg/L", 0.001),
    ("mg/L", 1000.),
    ("mg/mL", 1.),
    ("lb/ft³", 0.028316846592 / 0.45359237),
    ("lb/US gal", 0.003785411784 / 0.45359237),
    ("g/m³", 1000.),
    ("µg/L", 1e6),
    ("ng/L", 1e9),
    ("g/dL", 0.1),
    ("mg/dL", 100.),
    ("µg/mL", 1000.),
    ("kg/100 L", 0.1),
];
pub const HEAT_CAP: Scales = &[
    ("kJ/(kg K)", 1.),
    ("J/(kg K)", 1000.),
    ("J/(g K)", 1.),
    ("cal/(g K)", 1. / 4.184),
    ("kcal/(kg K)", 1. / 4.184),
];
pub const VISCOSITY: Scales = &[
    ("mPa s", 1.),
    ("Pa s", 0.001),
    ("cP", 1.),
    ("P", 0.01),
    ("µPa s", 1000.),
];
pub const POWER: Scales = &[
    ("kW", 1.),
    ("W", 1000.),
    ("MW", 0.001),
    ("kJ/h", 3600.),
    ("MJ/h", 3.6),
    ("kcal/h", 3600. / 4.184),
    ("BTU/h", 3600. / 1.05505585262),
    ("hp", 1. / 0.745699872),
];
pub const MASS: Scales = &[
    ("kg/s", 1.),
    ("kg/h", 3600.),
    ("kg/min", 60.),
    ("kg/day", 86400.),
    ("g/s", 1000.),
    ("g/min", 60000.),
    ("g/h", 3600000.),
    ("mg/s", 1e6),
    ("t/h", 3.6),
    ("t/day", 86.4),
    ("lb/s", 1. / 0.45359237),
    ("lb/min", 60. / 0.45359237),
    ("lb/h", 3600. / 0.45359237),
];
pub const VOLUME: Scales = &[
    ("L/hr", 3600000.),
    ("L/min", 60000.),
    ("L/s", 1000.),
    ("mL/s", 1e6),
    ("mL/min", 6e7),
    ("mL/h", 3.6e9),
    ("m³/s", 1.),
    ("m³/min", 60.),
    ("m³/h", 3600.),
    ("m³/day", 86400.),
    ("US gal/min", 60. / 0.003785411784),
    ("US gal/h", 3600. / 0.003785411784),
    ("ft³/min", 60. / 0.028316846592),
    ("ft³/h", 3600. / 0.028316846592),
    ("bbl/day", 86400. / 0.158987294928),
];
pub const MOLAR: Scales = &[
    ("mol/s", 1000.),
    ("mol/min", 60000.),
    ("mol/h", 3600000.),
    ("kmol/s", 1.),
    ("kmol/min", 60.),
    ("kmol/h", 3600.),
    ("kmol/day", 86400.),
];
pub fn scale(table: Scales, i: usize) -> (&'static str, f64) {
    table.get(i).copied().unwrap_or(table[0])
}
pub fn quantity(table: Scales, i: usize, x: f64) -> String {
    let (unit, f) = scale(table, i);
    let v = x * f;
    if v.abs() >= 1e7 || (v != 0. && v.abs() < 0.001) {
        format!("{v:.4e} {unit}")
    } else {
        format!("{v:.4} {unit}")
    }
}
impl Stream {
    pub fn density(&self, data: Data, w: Mix) -> f64 {
        self.density.unwrap_or_else(|| data.density(w))
    }
    pub fn available_density(&self, data: Data, w: Mix) -> Option<f64> {
        self.density
            .or_else(|| data.has_density(w).then(|| data.density(w)))
            .filter(|rho| rho.is_finite() && *rho > 0.)
    }
    pub fn rate(&self, i: usize, data: Data, w: Option<Mix>) -> (&'static str, f64) {
        self.phase_rate(i, data, w, None)
    }
    pub fn phase_rate(
        &self,
        i: usize,
        data: Data,
        w: Option<Mix>,
        density: Option<f64>,
    ) -> (&'static str, f64) {
        if let Some(&(unit, factor)) = i
            .checked_sub(MASS.len())
            .and_then(|index| VOLUME.get(index))
        {
            return density
                .or_else(|| w.and_then(|mix| self.available_density(data, mix)))
                .map(|rho| (unit, factor / rho))
                .unwrap_or(MASS[0]);
        }
        rate_scale(i, data, w)
    }
    /// Change composition and density together. When a measured density is
    /// involved, a flow entered by volume keeps its volume.
    pub fn apply_mixture(&mut self, data: Data, w: Mix, density: Option<f64>) {
        let volume = (MASS.len()..MASS.len() + VOLUME.len()).contains(&self.rate_index());
        if volume && (self.density.is_some() || density.is_some()) {
            let new = density.or_else(|| data.has_density(w).then(|| data.density(w)));
            if let (Some(before), Some(after)) = (self.available_density(data, self.mix), new) {
                self.mass = self.mass.map(|m| m * after / before);
            }
        }
        self.mix = w;
        self.density = density;
    }
    /// Returns false if the entered concentrations cannot fit in that density.
    pub fn set_density(&mut self, data: Data, density: Option<f64>, balance: usize) -> bool {
        let mut w = self.mix;
        if self.concentration {
            let Some(rho) = self.available_density(data, w) else {
                return false;
            };
            let amounts = w.map(|x| x * rho);
            let Some(next) = data.from_concentrations_at(amounts, balance, density) else {
                return false;
            };
            w = next;
        }
        self.apply_mixture(data, w, density);
        true
    }
    pub fn rate_index(&self) -> usize {
        self.flow_unit.unwrap_or(self.hourly as usize)
    }
    pub fn total_flow(&self, data: Data, w: Option<Mix>, m: f64) -> String {
        self.phase_flow(data, w, m, None)
    }
    pub fn phase_flow(&self, data: Data, w: Option<Mix>, m: f64, density: Option<f64>) -> String {
        let (label, f) = self.phase_rate(self.rate_index(), data, w, density);
        let v = m * f;
        if v.abs() < 0.001 || v.abs() >= 1e7 {
            format!("{v:.4e} {label}")
        } else {
            format!("{v:.3} {label}")
        }
    }
}
pub fn rate_scale(i: usize, data: Data, w: Option<Mix>) -> (&'static str, f64) {
    if i < MASS.len() || w.is_none() {
        return scale(MASS, i);
    }
    let w = w.unwrap();
    let i = i - MASS.len();
    if let Some(&(u, f)) = VOLUME.get(i) {
        if !data.has_density(w) {
            return MASS[0];
        }
        return (u, f / data.density(w));
    }
    let Some(&(u, f)) = MOLAR.get(i - VOLUME.len()) else {
        return MASS[0];
    };
    if !data.molar(w) {
        return MASS[0];
    }
    (
        u,
        f * w
            .iter()
            .zip(data.mw)
            .filter(|(_, m)| *m > 0.)
            .map(|(x, m)| x / m)
            .sum::<f64>(),
    )
}
#[test]
fn conversions() {
    assert!(close(scale(PRESSURE, 5).1 * 101.325, 1.));
    assert!(close(scale(DENSITY, 2).1 * 997., 0.997));
    let w = Some(base([1., 0., 0., 0.], 0.));
    assert!(close(
        rate_scale(MASS.len(), Data::default(), w).1 * 0.997,
        3600.
    ));
    assert!(close(
        rate_scale(MASS.len() + VOLUME.len(), Data::default(), w).1 * MW[0],
        1000.
    ));
    for table in [
        MASS, VOLUME, MOLAR, PRESSURE, DENSITY, POWER, HEAT_CAP, VISCOSITY,
    ] {
        for (_, f) in table {
            assert!(*f > 0. && close(13.7 * f / f, 13.7));
        }
    }
}

#[test]
fn mass_only_custom_components_need_only_properties_used_by_their_units() {
    let mut p = Project::example();
    let air = Material {
        name: "Dry air".into(),
        mw: 28.97,
        ..Default::default()
    };
    assert!(p.add_material(&air).is_err());
    p.mass_only = true;
    p.add_material(&air).unwrap();
    p.add_material(&Material {
        name: "Custom".into(),
        ..Default::default()
    })
    .unwrap();
    let s = &mut p.streams[0];
    s.mix = base([0., 1., 0., 0.], 0.);
    s.mass = Some(0.02897);
    let molar = MASS.len() + VOLUME.len();
    assert_eq!(
        s.total_flow(p.data, Some(s.mix), s.mass.unwrap()),
        "0.029 kg/s"
    );
    s.flow_unit = Some(molar);
    assert_eq!(
        s.total_flow(p.data, Some(s.mix), s.mass.unwrap()),
        "1.000 mol/s"
    );
    assert_eq!(s.rate(MASS.len(), p.data, Some(s.mix)), MASS[0]);
    assert!(s.available_density(p.data, s.mix).is_none());
    assert!(!p.data.has_cp(s.mix));
    assert!(p.data.from_concentrations(s.mix, 0).is_none());
    let bulk = base([0., 0., 1., 0.], 0.);
    assert_eq!(s.rate(molar, p.data, Some(bulk)), MASS[0]);
    let water = base([1., 0., 0., 0.], 0.);
    assert!(close(p.data.density(water), 997.));
    let mut loaded: Project = serde_json::from_slice(&serde_json::to_vec(&p).unwrap()).unwrap();
    assert!(loaded.valid());
    let result = solve(&loaded);
    assert!(!result.failed(), "{result:?}");
    assert!(close(result.states[2].mass.unwrap(), 1.02897));
    assert!(result.states[2].heat().is_none());
    loaded.mass_only = false;
    let failed = solve(&loaded);
    assert!(failed.failed());
    assert!(failed
        .issues
        .iter()
        .any(|issue| issue.message.contains("Dry air") && issue.message.contains("density")));
    loaded.streams[0].mix = water;
    assert!(!solve(&loaded).failed());
}
