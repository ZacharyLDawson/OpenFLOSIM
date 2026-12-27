mod air;
mod balances;
pub mod thermo;
pub use balances::*;
mod equipment;
mod gas;
mod reactor;
pub use reactor::Reaction;
mod hydraulics;
pub use equipment::*;
mod units;
pub use units::*;
mod recycle;
#[derive(Default, Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub enum LineRole {
    #[default]
    Process,
    Recycle,
    Purge,
    Bypass,
}
use serde::{Deserialize, Serialize};

pub const LENGTH_UNITS: [&str; 11] = [
    "m", "mm", "cm", "ft", "in", "km", "µm", "yd", "mi", "mil", "nm",
];
pub const METRES: [f64; 11] = [
    1., 0.001, 0.01, 0.3048, 0.0254, 1000., 1e-6, 0.9144, 1609.344, 0.0000254, 1e-9,
];
fn pipe_units() -> [usize; 4] {
    [0, 1, 1, 0]
}
pub const FLUIDS: [&str; 4] = ["Water", "Benzene", "Toluene", "Methanol"];
// NIST Chemistry WebBook, condensed phase data at 298.15 K.
// https://webbook.nist.gov/cgi/cbook.cgi?ID=C7732185&Mask=2
// https://webbook.nist.gov/cgi/cbook.cgi?ID=C71432&Mask=2
// https://webbook.nist.gov/cgi/cbook.cgi?ID=C108883&Mask=2
pub const N: usize = 32;
pub type Mix = [f64; N];
pub const fn base(first: [f64; 4], rest: f64) -> Mix {
    let mut array = [rest; N];
    let mut i = 0;
    while i < 4 {
        array[i] = first[i];
        i += 1;
    }
    array
}
pub const MW: Mix = base([18.0153, 78.1118, 92.1384, 32.0419], 0.);
fn weights() -> Mix {
    MW
}
fn names() -> Vec<String> {
    FLUIDS.iter().map(|s| s.to_string()).collect()
}
#[derive(Default, Clone, Deserialize, Debug)]
pub struct Material {
    pub name: String,
    pub reference: String,
    pub mw: f64,
    pub rho: f64,
    pub cp: f64,
    pub mu: f64,
}
impl Material {
    pub fn valid(&self) -> bool {
        self.valid_for(false) && self.rho > 0. && self.mu > 0.
    }
    fn valid_for(&self, mass_only: bool) -> bool {
        !self.name.trim().is_empty()
            && !self.name.contains(['\r', '\n'])
            && (0.0..=1e9).contains(&self.mw)
            && [self.rho, self.cp, self.mu]
                .iter()
                .all(|v| (0.0..=1e6).contains(v))
            && (mass_only || (self.cp > 0. && (self.mw > 0. || (self.rho > 0. && self.mu > 0.))))
    }
}
pub fn catalog() -> &'static [Material] {
    static STORE: std::sync::OnceLock<Vec<Material>> = std::sync::OnceLock::new();
    STORE.get_or_init(|| {
        let d = Data::default();
        let mut rows: Vec<Material> = serde_json::from_str(include_str!("catalog.json")).unwrap();
        for (i, name) in FLUIDS.iter().enumerate() {
            rows.insert(
                i,
                Material {
                    name: name.to_string(),
                    reference: [
                        "7732-18-5 · H2O",
                        "71-43-2 · C6H6",
                        "108-88-3 · C7H8",
                        "67-56-1 · CH4O",
                    ][i]
                        .into(),
                    mw: d.mw[i],
                    rho: d.rho[i],
                    cp: d.cp[i],
                    mu: d.mu[i],
                },
            );
        }
        rows
    })
}

pub const CP: Mix = base([4.18, 135.69 / MW[1], 157.09 / MW[2], 80.24 / MW[3]], 1.);
// Three-component files predate the addition of methanol.
macro_rules! mix_reader {
    ($name:ident,$default:expr,$pad:expr) => {
        fn $name<'de, D: serde::Deserializer<'de>>(d: D) -> Result<Mix, D::Error> {
            let mut values = Vec::<f64>::deserialize(d)?;
            if values.len() == 3 {
                values.push($default);
            }
            if values.len() == 4 {
                values.resize(N, $pad);
            }
            values
                .try_into()
                .map_err(|_| serde::de::Error::custom("Invalid fluid vector"))
        }
    };
}
mix_reader!(composition, 0., 0.);
mix_reader!(recoveries, 0.5, 0.5);
mix_reader!(capacities, CP[3], 1.);
mix_reader!(densities, 787., 1.);
mix_reader!(viscosities, 0.54, 1.);
#[derive(PartialEq, Clone, Copy, Serialize, Deserialize)]
pub struct ProductSpec {
    pub component: usize,
    pub purity: f64,
    pub bottoms: f64,
}
impl Default for ProductSpec {
    fn default() -> Self {
        Self {
            component: 3,
            purity: 92.,
            bottoms: 5.,
        }
    }
}

/// Solids separation by dryness: the lower outlet leaves at `solids` wt % of
/// component `solid`, holding `capture` % of the solid fed. Liquids keep their
/// feed proportions in both outlets.
#[derive(PartialEq, Clone, Copy, Serialize, Deserialize)]
pub struct CakeSpec {
    pub solid: usize,
    pub solids: f64,
    pub capture: f64,
}
impl Default for CakeSpec {
    fn default() -> Self {
        Self {
            solid: 1,
            solids: 30.,
            capture: 100.,
        }
    }
}

pub fn convert(w: Mix, to_moles: bool, mw: Mix) -> Mix {
    let a: Mix = std::array::from_fn(|i| {
        if w[i] == 0. {
            0.
        } else if to_moles {
            w[i] / mw[i]
        } else {
            w[i] * mw[i]
        }
    });
    let sum = a.iter().sum::<f64>();
    if sum == 0. {
        a
    } else {
        a.map(|v| v / sum)
    }
}
#[derive(Clone, Copy, PartialEq, Serialize, Deserialize, Debug)]
pub enum Kind {
    Feed,
    Mixer,
    Tank,
    #[serde(alias = "Heater")]
    HeatExchanger,
    Pump,
    Compressor,
    Reactor,
    Valve,
    Separator,
    Column,
    Splitter,
    Filter,
    Outlet,
}
impl Kind {
    pub fn products(self) -> usize {
        match self {
            Self::Outlet => 0,
            Self::Separator | Self::Column | Self::Splitter => 2,
            _ => 1,
        }
    }
    pub fn label(self) -> String {
        match self {
            Self::HeatExchanger => "Heat exchanger".into(),
            Self::Column => "Distillation column".into(),
            _ => format!("{self:?}"),
        }
    }
    pub fn prefix(self) -> &'static str {
        match self {
            Self::Feed => "F",
            Self::Mixer => "M",
            Self::Tank => "T",
            Self::HeatExchanger => "E",
            Self::Pump => "PU",
            Self::Compressor => "K",
            Self::Reactor => "R",
            Self::Valve => "V",
            Self::Column => "D",
            Self::Separator => "SEP",
            Self::Splitter => "SP",
            Self::Filter => "FL",
            Self::Outlet => "P",
        }
    }
    pub fn accepts(self, n: usize) -> bool {
        match self {
            Self::Feed => false,
            Self::Mixer | Self::Tank => true,
            _ => n == 0,
        }
    }
}
pub type Point = [f32; 2];
#[derive(PartialEq, Clone, Serialize, Deserialize)]
pub struct Unit {
    #[serde(default)]
    pub equipment: Equipment,
    #[serde(default)]
    pub detached: Option<Stream>,
    #[serde(default)]
    pub spec: Spec,
    #[serde(default)]
    pub block: String,
    pub kind: Kind,
    pub tag: String,
    pub pos: [Point; 3],
    pub duty: f64,
}
#[derive(PartialEq, Clone, Copy, Serialize, Deserialize)]
pub struct Pipe {
    #[serde(default = "pipe_units")]
    pub units: [usize; 4],
    pub length: f64,
    pub diameter: f64,
    pub roughness: f64,
    pub rise: f64,
}
impl Default for Pipe {
    fn default() -> Self {
        Self {
            units: [0, 1, 1, 0],
            length: 10.,
            diameter: 50.,
            roughness: 0.045,
            rise: 0.,
        }
    }
}
#[derive(PartialEq, Clone, Serialize, Deserialize)]
pub struct Stream {
    /// Measured mixture density in kg/m³. `None` uses additive volumes.
    #[serde(default)]
    pub density: Option<f64>,
    /// Composition was entered as mass per volume, so a density change keeps it.
    #[serde(default)]
    pub concentration: bool,
    #[serde(default)]
    pub flow_unit: Option<usize>,
    #[serde(default)]
    pub role: LineRole,
    #[serde(default)]
    pub kelvin: bool,
    #[serde(default)]
    pub lower: bool,
    #[serde(default)]
    pub valve: String,
    #[serde(default)]
    pub instrument: String,
    #[serde(default)]
    pub signal: bool,
    pub tag: String,
    pub from: usize,
    pub to: Option<usize>,
    pub end: [Point; 3],
    pub bend: [Option<f32>; 3],
    pub mass: Option<f64>,
    pub temp: Option<f64>,
    #[serde(deserialize_with = "composition")]
    pub mix: Mix,
    pub pipe: Pipe,
    pub pin: bool,
    pub hourly: bool,
    pub fahrenheit: bool,
    pub mole: bool,
}
#[derive(PartialEq, Clone, Serialize, Deserialize)]
pub struct Spec {
    #[serde(default)]
    pub flash: Option<thermo::FlashSpec>,
    #[serde(default)]
    pub product: Option<ProductSpec>,
    #[serde(default)]
    pub cake: Option<CakeSpec>,
    pub pressure: f64,
    pub efficiency: f64,
    #[serde(deserialize_with = "recoveries")]
    pub recovery: Mix,
    pub volatility: f64,
    pub stages: u32,
    pub target: Option<f64>,
}
impl Default for Spec {
    fn default() -> Self {
        Self {
            product: None,
            flash: None,
            cake: None,
            pressure: 150.,
            efficiency: 0.75,
            recovery: base([0.5, 0.90, 0.1, 0.5], 0.5),
            volatility: 2.4,
            stages: 6,
            target: None,
        }
    }
}
#[derive(PartialEq, Clone, Copy, Serialize, Deserialize)]
pub struct Data {
    #[serde(default = "weights")]
    pub mw: Mix,
    #[serde(deserialize_with = "capacities")]
    pub cp: Mix,
    #[serde(deserialize_with = "densities")]
    pub rho: Mix,
    #[serde(deserialize_with = "viscosities")]
    pub mu: Mix,
}
impl Default for Data {
    fn default() -> Self {
        Self {
            mw: MW,
            cp: CP,
            rho: base([997., 874., 862., 787.], 1.),
            mu: base([0.89, 0.60, 0.56, 0.54], 1.),
        }
    }
}
impl Data {
    // Zero means unspecified, as it does for molar mass. Only components
    // actually present in this stream need a property value.
    pub fn has_density(&self, w: Mix) -> bool {
        w.iter().zip(self.rho).all(|(x, rho)| *x == 0. || rho > 0.)
    }
    pub fn has_cp(&self, w: Mix) -> bool {
        w.iter().zip(self.cp).all(|(x, cp)| *x == 0. || cp > 0.)
    }
    pub fn concentrations(self, w: Mix) -> Mix {
        let rho = self.density(w);
        w.map(|x| x * rho)
    }
    /// As `from_concentrations`, using a measured density when one is given.
    pub fn from_concentrations_at(
        self,
        mut c: Mix,
        balance: usize,
        density: Option<f64>,
    ) -> Option<Mix> {
        let Some(rho) = density else {
            return self.from_concentrations(c, balance);
        };
        if balance >= N
            || !rho.is_finite()
            || rho <= 0.
            || c.iter().any(|v| !v.is_finite() || *v < 0.)
        {
            return None;
        }
        c[balance] = 0.;
        let mut w = c.map(|v| v / rho);
        let rest = 1. - w.iter().sum::<f64>();
        if rest < -1e-12 {
            return None;
        }
        w[balance] = rest.max(0.);
        Some(w)
    }

    pub fn from_concentrations(self, mut c: Mix, balance: usize) -> Option<Mix> {
        if balance >= N || c.iter().any(|v| !v.is_finite() || *v < 0.) {
            return None;
        }
        c[balance] = 0.;
        if self.rho[balance] <= 0. || !self.has_density(c) {
            return None;
        }
        let remaining = 1. - self.specific_volume(c);
        if remaining < -1e-12 {
            return None;
        }
        c[balance] = remaining.max(0.) * self.rho[balance];
        let total: f64 = c.iter().sum();
        Some(c.map(|v| v / total))
    }

    pub fn molar(&self, w: Mix) -> bool {
        w.iter().zip(self.mw).all(|(v, m)| *v == 0. || m > 0.)
    }
    fn specific_volume(&self, amounts: Mix) -> f64 {
        amounts
            .iter()
            .zip(self.rho)
            .filter(|(amount, _)| **amount > 0.)
            .map(|(amount, rho)| amount / rho)
            .sum()
    }
    pub fn density(self, w: Mix) -> f64 {
        1. / self.specific_volume(w)
    }
    pub fn viscosity(self, w: Mix) -> f64 {
        (0..N).map(|k| w[k] * self.mu[k]).sum::<f64>() / 1000.
    }
    pub fn cp(self, w: Mix) -> f64 {
        (0..N).map(|k| w[k] * self.cp[k]).sum()
    }
}
#[derive(PartialEq, Clone, Serialize, Deserialize)]
pub struct Note {
    pub view: usize,
    pub pos: Point,
    pub text: String,
    pub leader: bool,
}
#[derive(PartialEq, Clone, Serialize, Deserialize)]
pub struct Project {
    #[serde(default)]
    pub links: Vec<FlowLink>,
    #[serde(default = "names")]
    pub names: Vec<String>,
    #[serde(default)]
    pub display: DisplayUnits,
    #[serde(default)]
    pub mass_only: bool,
    #[serde(default)]
    pub data: Data,
    #[serde(default)]
    pub notes: Vec<Note>,
    pub units: Vec<Unit>,
    pub streams: Vec<Stream>,
    pub defaults: Pipe,
}
impl Default for Project {
    fn default() -> Self {
        Self {
            links: vec![],
            names: vec!["Water".into()],
            display: Default::default(),
            mass_only: false,
            data: Default::default(),
            notes: vec![],
            units: vec![],
            streams: vec![],
            defaults: Default::default(),
        }
    }
}
impl Project {
    pub fn index(&self, name: &str) -> Option<usize> {
        self.names.iter().position(|n| n.eq_ignore_ascii_case(name))
    }
    pub fn remove_material(&mut self, k: usize) -> Result<(), &'static str> {
        if self.names.len() <= 1 || k >= self.names.len() {
            return Err("Add a replacement before removing the last component.");
        }
        if self
            .units
            .iter()
            .any(|u| u.spec.product.is_some_and(|r| r.component == k))
            || self
                .units
                .iter()
                .any(|u| u.spec.cake.is_some_and(|r| r.solid == k))
        {
            return Err("Change the key component in the separation specification first.");
        }
        if self
            .streams
            .iter()
            .any(|s| self.units[s.from].kind == Kind::Feed && s.mix[k] > 0.)
            || self
                .units
                .iter()
                .any(|u| u.kind == Kind::Feed && u.detached.as_ref().is_some_and(|s| s.mix[k] > 0.))
        {
            return Err("In use. Set its fraction to zero on each feed first, including disconnected feeds.");
        }
        for u in self.units.iter_mut().filter(|u| u.kind == Kind::Reactor) {
            let r = &mut u.equipment.reaction;
            for index in [&mut r.reactant, &mut r.product] {
                *index = index.and_then(|old| {
                    if old == k {
                        None
                    } else {
                        Some(old - usize::from(old > k))
                    }
                });
            }
        }
        let shift = |x: &mut Mix, pad: f64| {
            x[k..].rotate_left(1);
            x[N - 1] = pad;
        };
        self.names.remove(k);
        shift(&mut self.data.mw, 0.);
        shift(&mut self.data.cp, 1.);
        shift(&mut self.data.rho, 1.);
        shift(&mut self.data.mu, 1.);
        for s in &mut self.streams {
            shift(&mut s.mix, 0.);
        }
        for u in &mut self.units {
            if let Some(s) = &mut u.detached {
                shift(&mut s.mix, 0.);
            }
            if u.kind != Kind::Splitter {
                shift(&mut u.spec.recovery, 0.5);
            }
            if let Some(r) = &mut u.spec.product {
                if r.component > k {
                    r.component -= 1;
                }
            }
            if let Some(r) = &mut u.spec.cake {
                if r.solid > k {
                    r.solid -= 1;
                }
            }
        }
        Ok(())
    }
    pub fn add_material(&mut self, m: &Material) -> Result<(), &'static str> {
        let k = self.names.len();
        if k >= N {
            return Err("Project limit reached (32 components).");
        }
        if !m.valid_for(self.mass_only) {
            if self.mass_only {
                return Err("Enter a name and use positive values for any properties you specify.");
            }
            return Err("Enter a name and heat capacity. Add density and viscosity for liquids or molar mass for a direct compressor feed.");
        }
        if self
            .names
            .iter()
            .any(|n| n.eq_ignore_ascii_case(m.name.trim()))
        {
            return Err("Already in this project.");
        }
        self.names.push(m.name.trim().to_owned());
        for u in &mut self.units {
            if matches!(u.kind, Kind::Column | Kind::Separator) {
                u.spec.recovery[k] = match m.name.trim().to_ascii_lowercase().as_str() {
                    "benzene" => 0.9,
                    "toluene" => 0.1,
                    _ => 0.5,
                };
            }
        }
        self.data.mw[k] = m.mw;
        self.data.rho[k] = m.rho;
        self.data.cp[k] = m.cp;
        self.data.mu[k] = m.mu;
        Ok(())
    }

    pub fn add(&mut self, kind: Kind, p: Point) -> usize {
        let mut number = 101;
        let tag = loop {
            let name = format!("{}-{number}", kind.prefix());
            if !self.units.iter().any(|u| u.tag == name) {
                break name;
            }
            number += 1;
        };
        let mut recovery = [0.5; N];
        if kind != Kind::Splitter {
            if let Some(b) = self.index("Benzene") {
                recovery[b] = 0.9;
            }
            if let Some(t) = self.index("Toluene") {
                recovery[t] = 0.1;
            }
        }
        self.units.push(Unit {
            equipment: Equipment::default(),
            detached: None,
            spec: Spec {
                recovery,
                pressure: match kind {
                    Kind::Valve => 10.,
                    Kind::Filter => 5.,
                    Kind::Pump => 100.,
                    _ => 150.,
                },
                ..Spec::default()
            },
            block: String::new(),
            kind,
            tag,
            pos: [p; 3],
            duty: 0.,
        });
        self.units.len() - 1
    }
    pub fn connect(&mut self, from: usize, to: Option<usize>, p: Point) -> usize {
        let mut n = 1;
        while self.streams.iter().any(|s| s.tag == format!("S-{n:02}")) {
            n += 1;
        }
        let lower = self.units[from].kind.products() == 2
            && self.streams.iter().any(|s| s.from == from && !s.lower);
        self.streams.push(Stream {
            density: None,
            concentration: false,
            flow_unit: None,
            role: LineRole::Process,
            kelvin: false,
            lower,
            valve: String::new(),
            instrument: String::new(),
            signal: false,
            tag: format!("S-{n:02}"),
            from,
            to,
            end: [p; 3],
            bend: [None; 3],
            mass: None,
            temp: None,
            mix: {
                let mut w = [0.; N];
                w[self.index("Water").unwrap_or(0)] = 1.;
                w
            },
            pipe: self.defaults,
            pin: false,
            hourly: false,
            fahrenheit: false,
            mole: false,
        });
        let j = self.streams.len() - 1;
        if self.units[from].kind == Kind::Feed {
            if let Some(saved) = self.units[from].detached.take() {
                let s = &mut self.streams[j];
                let name = std::mem::take(&mut s.tag);
                *s = Stream {
                    from,
                    to,
                    tag: name,
                    end: [p; 3],
                    bend: [None; 3],
                    lower: false,
                    ..saved
                };
            }
        }
        self.restore_product(j);
        j
    }
    pub fn restore_product(&mut self, j: usize) {
        let s = &mut self.streams[j];
        if let Some(i) = s.to {
            if self.units[i].kind == Kind::Outlet {
                if let Some(saved) = self.units[i].detached.take() {
                    if self.units[s.from].kind != Kind::Feed {
                        s.mix = saved.mix;
                        s.hourly = saved.hourly;
                        s.flow_unit = saved.flow_unit;
                        s.mole = saved.mole;
                        s.mass = saved.mass;
                        s.temp = saved.temp;
                        s.kelvin = saved.kelvin;
                        s.fahrenheit = saved.fahrenheit;
                    }
                }
            }
        }
    }
    pub fn pump_example() -> Self {
        let mut p = Self::default();
        for (k, x) in [
            (Kind::Feed, 80.),
            (Kind::Pump, 340.),
            (Kind::Valve, 610.),
            (Kind::Outlet, 890.),
        ] {
            p.add(k, [x, 220.]);
        }
        for j in 0..3 {
            p.connect(j, Some(j + 1), [0.; 2]);
        }
        p.units[3].spec.target = Some(185.);
        p.streams[0].temp = Some(25.);
        p.streams[1].pipe.rise = 4.;
        p.streams[2].pin = true;
        p
    }
    /// Cross-flow membrane recovering precipitated BaSO4: 1800 L/h of slurry
    /// at 1.5 g/L and 1.1 g/cm³, concentrated to 30 wt % solids.
    pub fn membrane_example() -> Self {
        let mut p = Self::default();
        p.add_material(&Material {
            name: "Barium sulphate".into(),
            reference: "7727-43-7 · BaSO4".into(),
            mw: 233.39,
            rho: 4500.,
            cp: 0.45,
            mu: 0.89,
        })
        .expect("example material");
        for (k, point) in [
            (Kind::Feed, [80., 240.]),
            (Kind::Separator, [400., 240.]),
            (Kind::Outlet, [810., 95.]),
            (Kind::Outlet, [810., 380.]),
        ] {
            p.add(k, point);
        }
        p.connect(0, Some(1), [0.; 2]);
        p.connect(1, Some(2), [0.; 2]);
        p.connect(1, Some(3), [0.; 2]);
        p.units[1].tag = "MF-101".into();
        p.units[1].spec.cake = Some(CakeSpec::default());
        p.units[2].tag = "Permeate".into();
        p.units[3].tag = "Retentate".into();
        for s in &mut p.streams {
            s.hourly = true;
            s.pin = true;
        }
        let feed = &mut p.streams[0];
        feed.density = Some(1100.);
        feed.concentration = true;
        feed.mix = [0.; N];
        feed.mix[1] = 1.5 / 1100.;
        feed.mix[0] = 1. - feed.mix[1];
        // 1800 L/h, shown in the units the question gives.
        feed.mass = Some(1.8 * 1100. / 3600.);
        feed.flow_unit = Some(MASS.len());
        p.mass_only = true;
        p.notes.push(Note {
            view: 0,
            pos: [60., 390.],
            text: "Feed 1800 L/h, 1.5 g/L BaSO4, 1.1 g/cm³. Retentate 30 wt % solids.".into(),
            leader: false,
        });
        p
    }
    pub fn worksheet() -> Self {
        let mut p = Self::column_example();
        p.units[1].spec.product = Some(ProductSpec::default());
        p.streams[0].mix = base([0.60, 0., 0., 0.40], 0.);
        p.streams[0].mass = Some(1500. / 3600.);
        for s in &mut p.streams {
            s.hourly = true;
            s.temp = None;
        }
        p.mass_only = true;
        p
    }
    pub fn column_example() -> Self {
        let mut p = Self {
            names: names(),
            ..Self::default()
        };
        for (k, point) in [
            (Kind::Feed, [80., 240.]),
            (Kind::Column, [400., 240.]),
            (Kind::Outlet, [810., 95.]),
            (Kind::Outlet, [810., 380.]),
        ] {
            p.add(k, point);
        }
        p.connect(0, Some(1), [0.; 2]);
        p.connect(1, Some(2), [0.; 2]);
        p.connect(1, Some(3), [0.; 2]);
        p.streams[0].mix = base([0., 0.4, 0.6, 0.], 0.);
        p.streams[0].mass = Some(1.);
        p.streams[0].temp = Some(25.);
        p.units[2].tag = "Distillate".into();
        p.units[3].tag = "Bottoms".into();
        p
    }
    pub fn example() -> Self {
        let mut p = Self::default();
        p.add(Kind::Feed, [110., 125.]);
        p.add(Kind::Feed, [110., 375.]);
        p.add(Kind::Mixer, [420., 250.]);
        p.add(Kind::Outlet, [770., 250.]);
        for (i, m, t) in [(0, 2., 20.), (1, 1., 80.)] {
            p.connect(i, Some(2), [0.; 2]);
            p.streams[i].mass = Some(m);
            p.streams[i].temp = Some(t);
        }
        p.connect(2, Some(3), [0.; 2]);
        p.streams[2].pin = true;
        p
    }
    pub fn inputs(&self, i: usize) -> Vec<usize> {
        self.streams
            .iter()
            .enumerate()
            .filter_map(|(j, s)| (s.to == Some(i)).then_some(j))
            .collect()
    }
    pub fn outputs(&self, i: usize) -> Vec<usize> {
        let mut ids: Vec<_> = self
            .streams
            .iter()
            .enumerate()
            .filter_map(|(j, s)| (s.from == i).then_some(j))
            .collect();
        ids.sort_by_key(|j| self.streams[*j].lower);
        ids
    }
    pub fn output(&self, i: usize) -> Option<usize> {
        self.streams.iter().position(|s| s.from == i)
    }
    pub fn valid(&self) -> bool {
        let ok = |p: &Point| p.iter().all(|v| v.abs() < 1e6);
        self.links.iter().all(|l| {
            l.source < self.streams.len()
                && l.target < self.streams.len()
                && l.source != l.target
                && l.factor.is_finite()
                && l.offset.is_finite()
        }) && (1..=N).contains(&self.names.len())
            && self.data.mw.iter().all(|m| (0.0..=1e9).contains(m))
            && self
                .streams
                .iter()
                .all(|s| s.mix[self.names.len()..].iter().all(|x| *x == 0.))
            && self.notes.iter().all(|n| n.view < 3 && ok(&n.pos))
            && self
                .data
                .cp
                .iter()
                .chain(&self.data.rho)
                .chain(&self.data.mu)
                .all(|x| (0.0..=1e6).contains(x))
            && self.units.iter().all(|u| u.pos.iter().all(ok))
            && self.streams.iter().all(|s| {
                s.density.is_none_or(|d| d > 0. && d <= 1e6)
                    && s.from < self.units.len()
                    && s.to.is_none_or(|i| i < self.units.len())
                    && s.end.iter().all(ok)
                    && s.bend.iter().flatten().all(|v| v.abs() < 1e6)
            })
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Item {
    Unit(usize),
    Stream(usize),
}
#[derive(Default, Clone, Copy, Debug)]
pub struct State {
    pub phase_density: Option<f64>,
    pub cp: f64,
    pub pressure: Option<f64>,
    pub loss: f64,
    pub velocity: f64,
    pub gas: bool,
    pub shaft: f64,
    pub mass: Option<f64>,
    pub temp: Option<f64>,
    pub mix: Option<Mix>,
}
impl State {
    pub fn heat(self) -> Option<f64> {
        Some(self.mass? * self.cp * self.temp?)
    }
}
#[derive(Clone, Debug)]
pub struct Issue {
    pub targets: Vec<Item>,
    pub message: String,
    pub warning: bool,
}
#[derive(Default, Debug)]
pub struct Solution {
    pub states: Vec<State>,
    pub issues: Vec<Issue>,
    pub balance: Option<[f64; 3]>,
}
impl Solution {
    fn issue(&mut self, targets: Vec<Item>, message: &str, warning: bool) {
        self.issues.push(Issue {
            targets,
            message: message.into(),
            warning,
        });
    }
    pub fn failed(&self) -> bool {
        self.issues.iter().any(|i| !i.warning)
    }
}
/// Worked substitutions for a separator that uses a retentate solids target.
pub fn cake_steps(p: &Project, r: &Solution, i: usize) -> Option<Vec<String>> {
    let cake = p.units.get(i)?.spec.cake?;
    if r.failed() || p.units[i].kind != Kind::Separator {
        return None;
    }
    let j = *p.inputs(i).first()?;
    let outputs = p.outputs(i);
    let (top, bottom) = (*outputs.first()?, *outputs.get(1)?);
    let x = r.states.get(j)?;
    let w = x.mix?;
    let feed = x.mass? * 3600.;
    let permeate = r.states.get(top)?.mass? * 3600.;
    let retentate = r.states.get(bottom)?.mass? * 3600.;
    let rho = p.streams[j].density(p.data, w);
    let litres = feed / rho * 1000.;
    let fraction = w[cake.solid];
    let solids = feed * fraction;
    let name = &p.names[cake.solid];
    let mut steps = vec![
        format!(
            "Feed mass = {litres:.1} L/h × {:.4} kg/L = {feed:.2} kg/h",
            rho / 1000.
        ),
        format!(
            "Solids in feed ({name}) = {litres:.1} L/h × {:.4} g/L = {solids:.4} kg/h",
            fraction * rho
        ),
        format!(
            "Feed solids mass fraction = {solids:.4} / {feed:.2} = {fraction:.6} ({:.4} wt %)",
            fraction * 100.
        ),
    ];
    let caught = solids * cake.capture / 100.;
    if cake.capture < 100. {
        steps.push(format!(
            "Solids to retentate = {solids:.4} × {}% = {caught:.4} kg/h",
            cake.capture
        ));
    }
    steps.push(format!(
        "Retentate total = {caught:.4} / {}% = {retentate:.3} kg/h",
        cake.solids
    ));
    steps.push(format!(
        "Permeate total = {feed:.2} − {retentate:.3} = {permeate:.3} kg/h"
    ));
    Some(steps)
}
fn close(a: f64, b: f64) -> bool {
    (a - b).abs() <= 1e-8 * a.abs().max(b.abs()).max(1.)
}
pub fn solve(p: &Project) -> Solution {
    if p.valid()
        && p.streams
            .iter()
            .any(|s| s.role == LineRole::Recycle && s.to.is_some())
    {
        return recycle::iterate(p);
    }
    forward(p, true)
}
fn forward(p: &Project, report_pressure: bool) -> Solution {
    use Item::*;
    let mut r = Solution::default();
    if !p.valid() {
        r.issue(
            vec![],
            "Invalid stream reference or drawing coordinate.",
            false,
        );
        return r;
    }
    if p.units.is_empty() {
        r.issue(vec![], "Add a feed and an outlet to begin.", false);
    }
    for (j, s) in p.streams.iter().enumerate() {
        let feed = p.units[s.from].kind == Kind::Feed;
        r.states.push(State {
            mass: s.mass,
            temp: s.temp,
            mix: feed.then_some(s.mix),
            ..State::default()
        });
        if s.lower && p.units[s.from].kind.products() != 2 {
            r.issue(vec![Stream(j)], "Check product port.", false);
        }
        if s.to.is_none() {
            r.issue(vec![Stream(j)], "Drag the open end to an inlet.", false);
        }
        if s.mass.is_some_and(|m| m <= 0. || m > 1e9) {
            r.issue(
                vec![Stream(j)],
                "Specify a positive flow up to 10⁹ kg/s.",
                false,
            );
        }
        if feed && (!close(s.mix.iter().sum(), 1.) || s.mix.iter().any(|v| *v < 0.)) {
            r.issue(vec![Stream(j)], "Feed percentages must sum to 100%.", false);
        }
        if feed && !p.mass_only {
            let ideal_gas = s.to.is_some_and(|i| p.units[i].kind == Kind::Compressor);
            for (k, name) in p.names.iter().enumerate() {
                if s.mix[k] <= 0. {
                    continue;
                }
                let required: &[(&str, f64)] = if ideal_gas {
                    &[
                        ("molar mass", p.data.mw[k]),
                        ("heat capacity", p.data.cp[k]),
                    ]
                } else {
                    &[
                        ("density", p.data.rho[k]),
                        ("heat capacity", p.data.cp[k]),
                        ("viscosity", p.data.mu[k]),
                    ]
                };
                let missing: Vec<_> = required
                    .iter()
                    .copied()
                    .filter_map(|(property, value)| (value == 0.).then_some(property))
                    .collect();
                if !missing.is_empty() {
                    r.issue(
                        vec![Stream(j), Unit(s.from)],
                        &format!(
                            "Enter {} for {name} in Components → Project or select Mass balance only.",
                            missing.join(", ")
                        ),
                        false,
                    );
                }
            }
        }
    }
    let mut equations = vec![];
    let mut splits = vec![];
    for (i, u) in p.units.iter().enumerate() {
        let ins = p.inputs(i);
        let out = p.output(i);
        let nout = p.streams.iter().filter(|s| s.from == i).count();
        if nout != u.kind.products() {
            r.issue(vec![Unit(i)], "Check the outlet connection.", false);
        }
        let ok = match u.kind {
            Kind::Feed => ins.is_empty(),
            Kind::Mixer => ins.len() >= 2,
            Kind::Tank => !ins.is_empty(),
            _ => ins.len() == 1,
        };
        if !ok {
            r.issue(
                vec![Unit(i)],
                if u.kind == Kind::Mixer {
                    "Connect at least two inlet streams."
                } else {
                    "Check inlet connections."
                },
                false,
            );
        }
        if u.kind == Kind::Reactor && !p.mass_only {
            r.issue(vec![Unit(i)],"Reactor models require Mass balance only. Reaction heat and pressure are unavailable.",false);
        }
        if u.kind == Kind::Compressor && ok && nout == 1 {
            let a = &p.streams[ins[0]];
            let b = &p.streams[out.unwrap()];
            if p.units[a.from].kind != Kind::Feed
                || !b.to.is_some_and(|k| {
                    p.units[k].kind == Kind::Outlet
                        && (p.mass_only || p.units[k].spec.target.is_none())
                })
                || a.role == LineRole::Recycle
                || b.role == LineRole::Recycle
            {
                r.issue(vec![Unit(i)],"Gas machines require Feed → machine → Outlet. Clear outlet back pressure and recycle lines.",false);
            }
        }
        if u.kind.products() == 2 {
            if nout == 2 && ok {
                let ids = p.outputs(i);
                if p.streams[ids[0]].lower == p.streams[ids[1]].lower {
                    r.issue(vec![Unit(i)], "Connect both product ports.", false);
                }
                splits.push((i, ins[0], ids[0], ids[1]));
            }
            continue;
        }
        if let Some(o) = out.filter(|_| u.kind != Kind::Feed) {
            let duty = if u.kind == Kind::HeatExchanger {
                u.duty
            } else {
                0.
            };
            equations.push((i, ins, o, duty));
        }
    }
    if r.failed() {
        return r;
    }
    if !p.mass_only {
        hydraulics::specify_flows(p, &mut r);
    }
    if r.failed() {
        return r;
    }
    // Alternate inverse flow propagation and forward component balances.
    for _ in 0..=p.streams.len() {
        let mut progress = false;
        for (idx, ins, o, duty) in &equations {
            if r.states[*o].mix.is_none() {
                if let Some(w) = r.states[ins[0]].mix {
                    if ins.iter().all(|j| r.states[*j].mix == Some(w)) {
                        let unit = &p.units[*idx];
                        let product = if unit.kind == Kind::Reactor {
                            match unit.equipment.reaction.outlet(p, unit.equipment.variant, w) {
                                Ok(mix) => mix,
                                Err(message) => {
                                    r.issue(vec![Unit(*idx), Stream(ins[0])], message, false);
                                    return r;
                                }
                            }
                        } else {
                            w
                        };
                        r.states[*o].mix = Some(product);
                        progress = true;
                    }
                }
            }
            let mut delta = 0.;
            let mut missing = vec![];
            for j in ins.iter().chain([o]) {
                let sign = if j == o { -1. } else { 1. };
                if let Some(m) = r.states[*j].mass {
                    delta += sign * m
                } else {
                    missing.push((*j, sign))
                }
            }
            // Two unknown flows can be determined together from total mass and
            // sensible enthalpy when the composition and temperatures are known.
            if let [(a, sa), (b, sb)] = missing[..] {
                if p.mass_only || p.units[*idx].kind == Kind::Compressor {
                    continue;
                }
                let h = |j: usize| Some(p.data.cp(r.states[j].mix?) * r.states[j].temp?);
                let known = ins
                    .iter()
                    .chain([o])
                    .filter(|j| **j != a && **j != b)
                    .try_fold(*duty, |acc, j| {
                        Some(acc + if j == o { -1. } else { 1. } * r.states[*j].mass? * h(*j)?)
                    });
                if let (Some(ha), Some(hb), Some(q)) = (h(a), h(b), known) {
                    if !close(ha, hb) {
                        let ma = (delta * hb - q) / (sa * (ha - hb));
                        r.states[a].mass = Some(ma);
                        r.states[b].mass = Some((-delta - sa * ma) / sb);
                        progress = true;
                    }
                }
            }
            if let [(j, sign)] = missing[..] {
                r.states[j].mass = Some(-delta / sign);
                progress = true;
            }
            if r.states[*o].mix.is_none()
                && ins
                    .iter()
                    .all(|j| r.states[*j].mix.is_some() && r.states[*j].mass.is_some())
            {
                let total = ins.iter().map(|j| r.states[*j].mass.unwrap()).sum::<f64>();
                if total > 0. {
                    r.states[*o].mix = Some(std::array::from_fn(|k| {
                        ins.iter()
                            .map(|j| {
                                let x = r.states[*j];
                                x.mass.unwrap() * x.mix.unwrap()[k]
                            })
                            .sum::<f64>()
                            / total
                    }));
                    progress = true;
                }
            }
        }
        for &(i, input, top, bottom) in &splits {
            if r.states[top].mix.is_some() {
                continue;
            }
            let Some(w) = r.states[input].mix else {
                continue;
            };
            let u = &p.units[i];
            let mut recovery = u.spec.recovery;
            if u.kind == Kind::Splitter {
                recovery = [recovery[0]; N];
            }
            if let Some(flash) = u.spec.flash.filter(|_| u.kind == Kind::Separator) {
                match flash.split(p, w) {
                    Ok(split) => {
                        r.states[top].phase_density = Some(split.density[0]);
                        r.states[bottom].phase_density = Some(split.density[1]);
                        recovery = split.recovery;
                    }
                    Err(message) => {
                        r.issue(vec![Unit(i), Stream(input)], message, false);
                        return r;
                    }
                }
            } else if let Some(cake) = u.spec.cake.filter(|_| u.kind == Kind::Separator) {
                let k = cake.solid;
                if k >= p.names.len()
                    || !(cake.solids > 0. && cake.solids <= 100.)
                    || !(cake.capture > 0. && cake.capture <= 100.)
                    || !(w[k] > 0. && w[k] < 1.)
                {
                    r.issue(
                        vec![Unit(i)],
                        "Select the solid in a solid–liquid feed and enter percentages above zero.",
                        false,
                    );
                    return r;
                }
                let caught = w[k] * cake.capture / 100.;
                let retentate = caught / (cake.solids / 100.);
                // Share of the feed liquid that leaves with the solids.
                let held = (retentate - caught) / (1. - w[k]);
                if held >= 1. {
                    r.issue(
                        vec![Unit(i)],
                        "Retentate solids must be more concentrated than the feed.",
                        false,
                    );
                    return r;
                }
                recovery = [1. - held; N];
                recovery[k] = 1. - cake.capture / 100.;
            } else if let Some(spec) = u.spec.product {
                let k = spec.component;
                if k >= p.names.len()
                    || !(0.0..100.).contains(&spec.bottoms)
                    || !(spec.purity > 0. && spec.purity <= 100.)
                    || w[k] <= 0.
                    || w[k] >= 1.
                    || w.iter().filter(|x| **x > 0.).count() != 2
                {
                    r.issue(
                        vec![Unit(i)],
                        "Select a component in a two-component feed and enter valid percentages.",
                        false,
                    );
                    return r;
                }
                let top_key = w[k] * (1. - spec.bottoms / 100.);
                let top_total = top_key / (spec.purity / 100.);
                let other = (top_total - top_key) / (1. - w[k]);
                if top_total >= 1. || other > 1. {
                    r.issue(vec![Unit(i)],"Requested overhead needs more material than the feed supplies. Check purity and recovery.",false);
                    return r;
                }
                recovery = [other; N];
                recovery[k] = 1. - spec.bottoms / 100.;
            } else if u.kind == Kind::Column {
                let b = p.index("Benzene").unwrap_or(0);
                let t = p.index("Toluene").unwrap_or(0);
                if p.index("Benzene").is_none()
                    || p.index("Toluene").is_none()
                    || w[b] <= 0.
                    || w[t] <= 0.
                    || !close(w[b] + w[t], 1.)
                    || u.spec.volatility <= 1.
                    || !(1..=100).contains(&u.spec.stages)
                {
                    r.issue(
                        vec![Unit(i)],
                        "Use a binary benzene / toluene feed and positive separation factor.",
                        false,
                    );
                    return r;
                }
                // Fenske separation factor at total reflux, expressed as recovery odds.
                let factor = u.spec.volatility.powi(u.spec.stages as i32);
                recovery[t] = recovery[b] / (recovery[b] + factor * (1. - recovery[b]));
            }
            let fraction = (0..N).map(|k| recovery[k] * w[k]).sum::<f64>();
            if !(0. < fraction && fraction < 1.)
                || recovery.iter().any(|x| !(0.0..=1.0).contains(x))
            {
                r.issue(
                    vec![Unit(i)],
                    "Both product streams need positive flow. Adjust recoveries.",
                    false,
                );
                return r;
            }
            let Some(m) = r.states[input]
                .mass
                .or_else(|| r.states[top].mass.map(|x| x / fraction))
                .or_else(|| r.states[bottom].mass.map(|x| x / (1. - fraction)))
            else {
                continue;
            };
            r.states[input].mass = Some(m);
            for (j, f) in [(top, fraction), (bottom, 1. - fraction)] {
                if r.states[j].mass.is_some_and(|x| !close(x, m * f)) {
                    r.issue(
                        vec![Unit(i), Stream(j)],
                        "Product flow conflicts with recovery. Clear the specified flow.",
                        false,
                    );
                    return r;
                }
                r.states[j].mass = Some(m * f);
                r.states[j].mix = Some(std::array::from_fn(|k| {
                    w[k] * if j == top {
                        recovery[k]
                    } else {
                        1. - recovery[k]
                    } / f
                }));
            }
            progress = true;
        }
        if !progress {
            if r.states.iter().any(|x| x.mass.is_none()) && balances::propagate(p, &mut r) {
                continue;
            }
            break;
        }
    }
    for link in &p.links {
        if let (Some(x), Some(y)) = (r.states[link.source].mass, r.states[link.target].mass) {
            if !close(y, link.factor * x + link.offset) {
                r.issue(
                    vec![Stream(link.source), Stream(link.target)],
                    "Set conflicts with the stream flows. Free the target or edit the link.",
                    false,
                );
            }
        }
    }
    for (j, state) in r.states.iter().enumerate() {
        let msg = match state.mass {
            None if state.mix.is_none() => {
                "Check upstream flows. For a loop, set the returning line to Recycle."
            }
            None => "Specify another flow to close the mass balance.",
            Some(m) if m <= 0. || !m.is_finite() => {
                "Inputs imply zero or reversed flow. Check flow specifications."
            }
            _ => continue,
        };
        r.issues.push(Issue {
            targets: vec![Stream(j)],
            message: msg.into(),
            warning: false,
        });
    }
    if r.failed() {
        return r;
    }
    for (i, ins, o, _) in &equations {
        let sum = ins.iter().map(|j| r.states[*j].mass.unwrap()).sum::<f64>();
        if !close(sum, r.states[*o].mass.unwrap()) {
            let mut targets = vec![Unit(*i), Stream(*o)];
            targets.extend(ins.iter().copied().map(Stream));
            r.issue(
                targets,
                &format!("Inlets total {sum:.5} kg/s. Clear one conflicting flow."),
                false,
            );
        }
    }
    if r.failed() {
        return r;
    }
    if let Some(j) = r.states.iter().position(|x| x.mix.is_none()) {
        r.issue(
            vec![Stream(j)],
            "Set the returning stream’s line type to Recycle.",
            false,
        );
        return r;
    }
    if p.mass_only {
        for x in &mut r.states {
            x.temp = None;
        }
        return r;
    }
    for x in &mut r.states {
        x.cp = p.data.cp(x.mix.unwrap());
    }
    for (i, ins, o, q) in &mut equations {
        if p.units[*i].kind == Kind::Compressor {
            match gas::apply(p, &mut r, *i, ins[0], *o) {
                Ok(power) => *q = power,
                Err(message) => {
                    r.issue(vec![Unit(*i), Stream(ins[0]), Stream(*o)], message, false);
                    return r;
                }
            }
        }
    }
    if report_pressure {
        hydraulics::calculate(p, &mut r);
    }
    if r.failed() {
        return r;
    }
    for _ in 0..=p.streams.len() {
        let mut progress = false;
        for &(i, input, top, bottom) in &splits {
            let ports = [input, top, bottom];
            if let Some(t) = ports.iter().find_map(|j| r.states[*j].temp) {
                for j in ports {
                    if r.states[j].temp.is_some_and(|v| !close(v, t)) {
                        r.issue(
                            vec![Unit(i), Stream(j)],
                            "Isothermal split requires equal feed and product temperatures.",
                            false,
                        );
                        return r;
                    }
                    if r.states[j].temp.is_none() {
                        progress = true;
                        r.states[j].temp = Some(t);
                    }
                }
            }
        }
        for (i, ins, o, q) in &equations {
            let mut residual = *q;
            let mut missing = vec![];
            let mut scale = q.abs();
            for j in ins.iter().chain([o]) {
                let x = r.states[*j];
                let factor = x.mass.unwrap() * x.cp * if j == o { -1. } else { 1. };
                if let Some(t) = x.temp {
                    residual += factor * t;
                    scale += (factor * t).abs()
                } else {
                    missing.push((*j, factor))
                }
            }
            if let [(j, factor)] = missing[..] {
                r.states[j].temp = Some(-residual / factor);
                progress = true;
            }
            if missing.is_empty() && !close(scale, scale + residual) {
                let mut targets = vec![Unit(*i), Stream(*o)];
                targets.extend(ins.iter().copied().map(Stream));
                r.issue(
                    targets,
                    &format!(
                        "Energy imbalance {residual:.4} kW. Clear a temperature or adjust duty."
                    ),
                    false,
                );
                return r;
            }
        }
        if !progress {
            if r.states.iter().any(|s| s.temp.is_none()) && balances::propagate(p, &mut r) {
                continue;
            }
            break;
        }
    }
    let mut balance = [0.; 3];
    let mut components = [0.; N];
    for (j, s) in p.streams.iter().enumerate() {
        let x = r.states[j];
        let w = x.mix.unwrap();
        let has = |name| p.index(name).is_some_and(|k| w[k] > 0.);
        let reference = FLUIDS.map(has);
        let gas_path = gas::path(p, s);
        if !gas_path && (has("Water") || has("Methanol")) && (has("Benzene") || has("Toluene")) {
            r.issue(
                vec![Stream(j)],
                "Use water / methanol or benzene / toluene for thermal calculations.",
                false,
            );
        }
        let Some(t) = x.temp else {
            r.issue(
                vec![Stream(j)],
                "Mass solved. Specify another temperature for energy.",
                true,
            );
            continue;
        };
        if !t.is_finite() || t <= -273.15 {
            r.issue(vec![Stream(j)], "Check absolute temperature.", false);
        } else if !gas_path
            && p.names
                .iter()
                .enumerate()
                .any(|(k, n)| w[k] > 0. && !FLUIDS.contains(&n.as_str()))
            && (t - 25.).abs() > 5.
        {
            r.issue(vec![Stream(j)],"Constant properties assumed away from 25 °C. Check liquid phase and property data at this temperature.",true);
        }
        let range = if has("Methanol") {
            10.0..=55.0
        } else if has("Water") {
            1.0..=95.0
        } else {
            10.0..=70.0
        };
        if !gas_path && !range.contains(&t) && reference.contains(&true) {
            r.issue(
                vec![Stream(j)],
                "Outside classroom liquid model. Use 1–95 °C for water, 10–55 °C for methanol mixtures or 10–70 °C for aromatics.",
                false,
            );
        }
        let sign = i32::from(p.units[s.from].kind == Kind::Feed)
            - i32::from(p.units[s.to.unwrap()].kind == Kind::Outlet);
        let m = sign as f64 * x.mass.unwrap();
        balance[0] += m;
        balance[1] += sign as f64 * x.heat().unwrap();
        for k in 0..N {
            components[k] += w[k] * m;
        }
    }
    balance[1] += equations.iter().map(|e| e.3).sum::<f64>();
    balance[2] = components.into_iter().map(f64::abs).fold(0., f64::max);
    if !r.failed() && r.states.iter().all(|x| x.temp.is_some()) {
        r.balance = Some(balance);
    }
    r
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn tank_and_heater_chain() {
        let mut p = Project::default();
        for kind in [Kind::Feed, Kind::Tank, Kind::HeatExchanger, Kind::Outlet] {
            p.add(kind, [0.; 2]);
        }
        for i in 0..3 {
            p.connect(i, Some(i + 1), [0.; 2]);
        }
        p.streams[0].temp = Some(25.);
        p.streams[2].mass = Some(2.);
        p.units[2].duty = 83.6;
        let r = solve(&p);
        assert_eq!(r.states[0].mass, Some(2.));
        assert!(close(r.states[2].temp.unwrap(), 35.));
        assert!(r.balance.unwrap().iter().all(|v| v.abs() < 1e-8));
        p.streams[0].temp = None;
        let partial = solve(&p);
        assert!(!partial.failed() && partial.balance.is_none());
        p.names = names();
        p.streams[0].mix = base([0.5, 0.5, 0., 0.], 0.);
        assert!(solve(&p).failed());
    }
    #[test]
    fn examples_and_legacy_data() {
        for project in [Project::pump_example(), Project::column_example()] {
            let result = solve(&project);
            assert!(result.balance.is_some(), "{result:?}");
        }
        let mut value = serde_json::to_value(Project::example()).unwrap();
        value.as_object_mut().unwrap().remove("data");
        for u in value["units"].as_array_mut().unwrap() {
            u.as_object_mut().unwrap().remove("spec");
        }
        let old: Project = serde_json::from_value(value).unwrap();
        assert!(close(solve(&old).states[2].temp.unwrap(), 40.));
    }
    #[test]
    fn mixer_and_inverse() {
        let mut p = Project::example();
        let r = solve(&p);
        assert!(r.issues.is_empty());
        assert_eq!(r.states[2].mass, Some(3.));
        assert!(close(r.states[2].temp.unwrap(), 40.));
        p.streams[2].mass = Some(3.);
        p.streams[1].mass = None;
        p.streams[2].temp = Some(40.);
        p.streams[1].temp = None;
        let r = solve(&p);
        assert_eq!(r.states[1].mass, Some(1.));
        assert!(close(r.states[1].temp.unwrap(), 80.));
    }
    #[test]
    fn read_three_component_files() {
        let mut json = serde_json::to_value(Project::column_example()).unwrap();
        for field in ["cp", "rho", "mu"] {
            json["data"][field].as_array_mut().unwrap().truncate(3);
        }
        for s in json["streams"].as_array_mut().unwrap() {
            s["mix"].as_array_mut().unwrap().truncate(3);
        }
        for u in json["units"].as_array_mut().unwrap() {
            u["spec"]["recovery"].as_array_mut().unwrap().truncate(3);
        }
        let p: Project = serde_json::from_value(json).unwrap();
        assert_eq!(p.streams[0].mix, base([0., 0.4, 0.6, 0.], 0.));
        assert!(solve(&p).balance.is_some());
    }
    #[test]
    fn worksheet_balance() {
        let mut p = Project::worksheet();
        let r = solve(&p);
        assert!(!r.failed());
        let bottom = r.states[2];
        let m = bottom.mass.unwrap() * 3600.;
        assert!(close(r.states[1].mass.unwrap() * 3600., 570. / 0.92));
        assert!(close(m * bottom.mix.unwrap()[3], 30.));
        assert!(close(m * bottom.mix.unwrap()[0], 850.4347826086956));
        p.units[1].spec.product.as_mut().unwrap().purity = 20.;
        assert!(solve(&p).failed());
    }
    #[test]
    fn simultaneous_mixer_balance() {
        let mut p = Project::example();
        p.streams[0].mass = None;
        p.streams[1].mass = None;
        p.streams[2].mass = Some(3.);
        p.streams[2].temp = Some(40.);
        let r = solve(&p);
        assert!(!r.failed(), "{r:?}");
        assert!(close(r.states[0].mass.unwrap(), 2.));
        assert!(close(r.states[1].mass.unwrap(), 1.));
    }
    #[test]
    fn conflicts_and_missing() {
        let mut p = Project::example();
        p.streams[2].mass = Some(4.);
        assert_eq!(solve(&p).issues[0].targets.len(), 4);
        p.streams[2].mass = None;
        p.streams[2].temp = Some(50.);
        assert!(solve(&p).failed());
        p.streams[2].to = None;
        assert!(solve(&p).failed());
    }
    #[test]
    fn composition_and_energy() {
        let w = base([0., 0.4, 0.6, 0.], 0.);
        let x = convert(w, true, MW);
        assert!(close(convert(x, false, MW)[1], 0.4));
        let mut p = Project::example();
        p.names = names();
        p.streams[0].mix = base([0., 1., 0., 0.], 0.);
        p.streams[1].mix = base([0., 0., 1., 0.], 0.);
        p.streams[1].temp = Some(60.);
        let r = solve(&p);
        assert!(r.balance.unwrap().iter().all(|v| v.abs() < 1e-8));
        assert!(close(r.states[2].mix.unwrap()[1], 2. / 3.));
    }
}

#[test]
fn extended_components() {
    let mut p = Project::example();
    p.names = names();
    assert!(catalog().len() > 400 && catalog().iter().all(Material::valid));
    for m in catalog().iter().skip(4).filter(|m| m.mw > 0.).take(5) {
        p.add_material(m).unwrap();
    }
    p.streams[0].mix = [0.; N];
    p.streams[0].mix[4..9].fill(0.2);
    let x = convert(p.streams[0].mix, true, p.data.mw);
    assert!(close(convert(x, false, p.data.mw)[8], 0.2));
    let r = solve(&p);
    assert!(!r.failed(), "{r:?}");
    assert!(close(r.states[2].mix.unwrap()[8], 0.4 / 3.));
    assert!(r.balance.unwrap()[2] < 1e-9);
    let a = Material {
        name: "Custom test".into(),
        cp: 3.,
        mu: 2.,
        rho: 1100.,
        ..Default::default()
    };
    p.add_material(&a).unwrap();
    assert!(p.add_material(&a).is_err());
    p.streams[0].mix = [0.; N];
    p.streams[0].mix[9] = 1.;
    assert!(close(p.data.density(p.streams[0].mix), 1100.));
    assert!(!p.data.molar(p.streams[0].mix));
    let loaded: Project = serde_json::from_slice(&serde_json::to_vec(&p).unwrap()).unwrap();
    assert_eq!(loaded.names[9], "Custom test");
    assert!(close(solve(&loaded).states[2].mix.unwrap()[9], 2. / 3.));
}

#[test]
fn concentration_and_removal() {
    let mut p = Project::example();
    assert_eq!(p.names, ["Water"]);
    p.add_material(&catalog()[1]).unwrap();
    p.add_material(&catalog()[3]).unwrap();
    let mut c = [0.; N];
    c[2] = 100.;
    let w = p.data.from_concentrations(c, 0).unwrap();
    assert!(close(p.data.concentrations(w)[2], 100.));
    c[2] = 800.;
    assert!(p.data.from_concentrations(c, 0).is_none());
    p.streams[0].mix = w;
    assert!(p.remove_material(0).is_err());
    assert!(p.remove_material(2).is_err());
    p.remove_material(1).unwrap();
    assert_eq!(p.names, ["Water", "Methanol"]);
    let r = solve(&p);
    assert!(!r.failed());
    let out = r.states[2].mix.unwrap();
    let expected = 200.
        / p.data.density(p.streams[0].mix)
        / (2. / p.data.density(p.streams[0].mix) + 1. / 997.);
    assert!(close(p.data.concentrations(out)[1], expected));
    let mut col = Project::column_example();
    let before = solve(&col).states[1].mass;
    col.remove_material(0).unwrap();
    assert_eq!(solve(&col).states[1].mass, before);
}

#[test]
fn membrane_solids_question() {
    let p = Project::membrane_example();
    let r = solve(&p);
    assert!(!r.failed() && r.issues.is_empty(), "{r:?}");
    let kg_h = |j: usize| r.states[j].mass.unwrap() * 3600.;
    let solids = |j: usize| kg_h(j) * r.states[j].mix.unwrap()[1];
    assert!(close(solids(0), 2.7));
    assert!(close(r.states[0].mix.unwrap()[1], 2.7 / 1980.));
    assert!(close(kg_h(2), 9.));
    assert!(close(kg_h(1), 1971.));
    assert!(close(solids(2), 2.7));
    assert_eq!(solids(1), 0.);
    let steps = cake_steps(&p, &r, 1).unwrap().join("\n");
    for text in ["2.7000 kg/h", "0.001364", "9.000 kg/h", "1971.000 kg/h"] {
        assert!(steps.contains(text), "{text}\n{steps}");
    }
}

#[test]
fn cake_spec_reverse_capture_and_limits() {
    // Solve backwards from a known retentate flow.
    let mut p = Project::membrane_example();
    p.streams[0].mass = None;
    p.streams[2].mass = Some(18. / 3600.);
    let r = solve(&p);
    assert!(close(r.states[0].mass.unwrap() * 3600., 3960.));
    // Partial capture leaves the rest of the solid in the permeate.
    let mut p = Project::membrane_example();
    p.units[1].spec.cake.as_mut().unwrap().capture = 90.;
    let r = solve(&p);
    let out = |j: usize| r.states[j].mass.unwrap() * 3600. * r.states[j].mix.unwrap()[1];
    assert!(close(out(2), 2.43) && close(out(1), 0.27));
    assert!(close(r.states[2].mix.unwrap()[1], 0.3));
    // A target more dilute than the feed, or zero, is rejected.
    for target in [0.1, 0.] {
        p.units[1].spec.cake.as_mut().unwrap().solids = target;
        assert!(solve(&p).failed());
    }
    assert!(p.remove_material(1).is_err());
}

#[test]
fn measured_density_and_saved_example() {
    let mut p = Project::membrane_example();
    let data = p.data;
    let s = &mut p.streams[0];
    // A new density keeps the entered L/h and g/L.
    s.set_density(data, Some(1200.), 0);
    assert!(close(s.mass.unwrap() * 3600., 1.8 * 1200.));
    assert!(close(s.mix[1] * 1200., 1.5));
    // Mass fractions stay fixed when the composition was entered that way.
    s.concentration = false;
    let w = s.mix;
    s.set_density(data, Some(1100.), 0);
    assert_eq!(s.mix, w);
    // Older files have neither field.
    let mut value = serde_json::to_value(Project::membrane_example()).unwrap();
    for s in value["streams"].as_array_mut().unwrap() {
        s.as_object_mut().unwrap().remove("density");
        s.as_object_mut().unwrap().remove("concentration");
    }
    assert!(serde_json::from_value::<Project>(value).is_ok());
    let saved: Project =
        serde_json::from_str(include_str!("../examples/Barium sulphate.ofsim")).unwrap();
    let (a, b) = (solve(&saved), solve(&Project::membrane_example()));
    assert!(saved.names == ["Water", "Barium sulphate"] && saved.units.len() == 4);
    assert!(a.issues.is_empty());
    for (x, y) in a.states.iter().zip(&b.states) {
        assert!(close(x.mass.unwrap(), y.mass.unwrap()));
        assert!(close(x.mix.unwrap()[1], y.mix.unwrap()[1]));
    }
}
