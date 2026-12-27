use serde::{Deserialize, Serialize};

pub const FLUIDS: [&str; 3] = ["Water", "Benzene", "Toluene"];
// NIST Chemistry WebBook, condensed phase data at 298.15 K.
// https://webbook.nist.gov/cgi/cbook.cgi?ID=C7732185&Mask=2
// https://webbook.nist.gov/cgi/cbook.cgi?ID=C71432&Mask=2
// https://webbook.nist.gov/cgi/cbook.cgi?ID=C108883&Mask=2
pub const MW: [f64; 3] = [18.0153, 78.1118, 92.1384];
pub const CP: [f64; 3] = [4.18, 135.69 / MW[1], 157.09 / MW[2]];
pub type Mix = [f64; 3];
pub fn capacity(w: Mix) -> f64 {
    (0..3).map(|i| w[i] * CP[i]).sum()
}
pub fn convert(w: Mix, to_moles: bool) -> Mix {
    let a: Mix = std::array::from_fn(|i| if to_moles { w[i] / MW[i] } else { w[i] * MW[i] });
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
    Heater,
    Outlet,
}
impl Kind {
    pub fn prefix(self) -> &'static str {
        match self {
            Self::Feed => "F",
            Self::Mixer => "M",
            Self::Tank => "T",
            Self::Heater => "H",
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
#[derive(Clone, Serialize, Deserialize)]
pub struct Unit {
    #[serde(default)]
    pub block: String,
    pub kind: Kind,
    pub tag: String,
    pub pos: [Point; 3],
    pub duty: f64,
}
#[derive(Clone, Copy, Serialize, Deserialize)]
pub struct Pipe {
    pub length: f64,
    pub diameter: f64,
    pub roughness: f64,
    pub rise: f64,
}
impl Default for Pipe {
    fn default() -> Self {
        Self {
            length: 10.,
            diameter: 50.,
            roughness: 0.045,
            rise: 0.,
        }
    }
}
#[derive(Clone, Serialize, Deserialize)]
pub struct Stream {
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
    pub mix: Mix,
    pub pipe: Pipe,
    pub pin: bool,
    pub hourly: bool,
    pub fahrenheit: bool,
    pub mole: bool,
}
#[derive(Clone, Default, Serialize, Deserialize)]
pub struct Project {
    pub units: Vec<Unit>,
    pub streams: Vec<Stream>,
    pub defaults: Pipe,
}
impl Project {
    pub fn add(&mut self, kind: Kind, p: Point) -> usize {
        let mut number = 101;
        let tag = loop {
            let name = format!("{}-{number}", kind.prefix());
            if !self.units.iter().any(|u| u.tag == name) {
                break name;
            }
            number += 1;
        };
        self.units.push(Unit {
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
        self.streams.push(Stream {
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
            mix: [1., 0., 0.],
            pipe: self.defaults,
            pin: false,
            hourly: false,
            fahrenheit: false,
            mole: false,
        });
        self.streams.len() - 1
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
    pub fn output(&self, i: usize) -> Option<usize> {
        self.streams.iter().position(|s| s.from == i)
    }
    pub fn valid(&self) -> bool {
        let ok = |p: &Point| p.iter().all(|v| v.abs() < 1e6);
        self.units.iter().all(|u| u.pos.iter().all(ok))
            && self.streams.iter().all(|s| {
                s.from < self.units.len()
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
    pub mass: Option<f64>,
    pub temp: Option<f64>,
    pub mix: Option<Mix>,
}
impl State {
    pub fn heat(self) -> Option<f64> {
        Some(self.mass? * capacity(self.mix?) * self.temp?)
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
fn close(a: f64, b: f64) -> bool {
    (a - b).abs() <= 1e-8 * a.abs().max(b.abs()).max(1.)
}
pub fn solve(p: &Project) -> Solution {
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
        });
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
    }
    let mut equations = vec![];
    for (i, u) in p.units.iter().enumerate() {
        let ins = p.inputs(i);
        let out = p.output(i);
        let nout = p.streams.iter().filter(|s| s.from == i).count();
        if nout != usize::from(u.kind != Kind::Outlet) {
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
        if let Some(o) = out.filter(|_| u.kind != Kind::Feed) {
            let duty = if u.kind == Kind::Heater { u.duty } else { 0. };
            equations.push((i, ins, o, duty));
        }
    }
    if r.failed() {
        return r;
    }
    // Propagate one missing flow per balance, in either direction.
    for _ in 0..=equations.len() {
        let mut progress = false;
        for (_, ins, o, _) in &equations {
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
            if let [(j, sign)] = missing[..] {
                r.states[j].mass = Some(-delta / sign);
                progress = true;
            }
        }
        if !progress {
            break;
        }
    }
    for (j, state) in r.states.iter().enumerate() {
        let msg = match state.mass {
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
    for _ in 0..=equations.len() {
        let mut progress = false;
        for (_, ins, o, _) in &equations {
            if r.states[*o].mix.is_some() || ins.iter().any(|j| r.states[*j].mix.is_none()) {
                continue;
            }
            let w = std::array::from_fn(|k| {
                ins.iter()
                    .map(|j| {
                        let x = r.states[*j];
                        x.mass.unwrap() * x.mix.unwrap()[k]
                    })
                    .sum::<f64>()
                    / r.states[*o].mass.unwrap()
            });
            r.states[*o].mix = Some(w);
            progress = true;
        }
        if !progress {
            break;
        }
    }
    if let Some(j) = r.states.iter().position(|x| x.mix.is_none()) {
        r.issue(
            vec![Stream(j)],
            "Break the recycle loop to determine composition.",
            false,
        );
        return r;
    }
    for _ in 0..=equations.len() {
        let mut progress = false;
        for (i, ins, o, q) in &equations {
            let mut residual = *q;
            let mut missing = vec![];
            let mut scale = q.abs();
            for j in ins.iter().chain([o]) {
                let x = r.states[*j];
                let factor =
                    x.mass.unwrap() * capacity(x.mix.unwrap()) * if j == o { -1. } else { 1. };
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
            break;
        }
    }
    let mut balance = [0.; 3];
    let mut components = [0.; 3];
    for (j, s) in p.streams.iter().enumerate() {
        let x = r.states[j];
        let w = x.mix.unwrap();
        if w[0] > 0. && (w[1] > 0. || w[2] > 0.) {
            r.issue(
                vec![Stream(j)],
                "Water and organic phase separation is outside this model.",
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
        let range = if w[0] > 0. { 1.0..=95.0 } else { 10.0..=70.0 };
        if !range.contains(&t) {
            r.issue(
                vec![Stream(j)],
                "Outside liquid model at 1 atm. Use 1–95 °C for water or 10–70 °C for organics.",
                false,
            );
        }
        let sign = i32::from(p.units[s.from].kind == Kind::Feed)
            - i32::from(p.units[s.to.unwrap()].kind == Kind::Outlet);
        let m = sign as f64 * x.mass.unwrap();
        balance[0] += m;
        balance[1] += sign as f64 * x.heat().unwrap();
        for k in 0..3 {
            components[k] += w[k] * m;
        }
    }
    balance[1] += equations.iter().map(|e| e.3).sum::<f64>();
    balance[2] = components.into_iter().map(f64::abs).fold(0., f64::max);
    if r.issues.is_empty() {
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
        for kind in [Kind::Feed, Kind::Tank, Kind::Heater, Kind::Outlet] {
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
        p.streams[0].mix = [0.5, 0.5, 0.];
        assert!(solve(&p).failed());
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
        let w = [0., 0.4, 0.6];
        let x = convert(w, true);
        assert!(close(convert(x, false)[1], 0.4));
        let mut p = Project::example();
        p.streams[0].mix = [0., 1., 0.];
        p.streams[1].mix = [0., 0., 1.];
        p.streams[1].temp = Some(60.);
        let r = solve(&p);
        assert!(r.balance.unwrap().iter().all(|v| v.abs() < 1e-8));
        assert!(close(r.states[2].mix.unwrap()[1], 2. / 3.));
    }
}
