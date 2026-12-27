//! Linear constraints on mass and sensible enthalpy rates (kg/s and kW).
use super::*;
use std::collections::BTreeMap;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct FlowLink {
    pub source: usize,
    pub target: usize,
    pub factor: f64,
    pub offset: f64,
}

#[derive(Default)]
struct Row {
    terms: BTreeMap<usize, f64>,
    rhs: f64,
}
impl Row {
    fn add(&mut self, j: usize, value: f64) {
        let sum = self.terms.get(&j).copied().unwrap_or(0.) + value;
        if sum.abs() < 1e-11 {
            self.terms.remove(&j);
        } else {
            self.terms.insert(j, sum);
        }
    }
    fn eliminate(&mut self, pivot: usize, other: &Self) {
        if let Some(scale) = self.terms.remove(&pivot) {
            for (&k, &v) in &other.terms {
                if k != pivot {
                    self.add(k, -scale * v);
                }
            }
            self.rhs -= scale * other.rhs;
        }
    }
}

#[derive(Default)]
pub struct Degrees {
    pub variables: usize,
    pub equations: usize,
    pub conflicts: usize,
    pub free: Vec<usize>,
    pub rank: usize,
    pub partial: bool,
    pivots: BTreeMap<usize, Row>,
}
impl Degrees {
    fn equation(&mut self, terms: impl IntoIterator<Item = (usize, f64)>, rhs: f64) {
        let mut row = Row {
            rhs,
            ..Default::default()
        };
        for (i, v) in terms {
            row.add(i, v);
        }
        self.equations += 1;
        for (&j, other) in &self.pivots {
            row.eliminate(j, other);
        }
        let Some((&k, &v)) = row
            .terms
            .iter()
            .max_by(|a, b| a.1.abs().total_cmp(&b.1.abs()))
        else {
            if row.rhs.abs() > 1e-7 * (1. + rhs.abs()) {
                self.conflicts += 1;
            }
            return;
        };
        for x in row.terms.values_mut() {
            *x /= v;
        }
        row.rhs /= v;
        for other in self.pivots.values_mut() {
            other.eliminate(k, &row);
        }
        self.pivots.insert(k, row);
    }
    pub fn value(&self, j: usize) -> Option<f64> {
        let row = self.pivots.get(&j)?;
        (row.terms.len() == 1 && row.rhs.is_finite()).then_some(row.rhs)
    }
}
pub fn degrees(p: &Project, states: &[State]) -> Degrees {
    let n = p.streams.len();
    let mut d = Degrees {
        variables: if p.mass_only { n } else { 2 * n },
        ..Default::default()
    };
    for (j, s) in p.streams.iter().enumerate() {
        if let Some(m) = s.mass {
            d.equation([(j, 1.)], m);
        }
        if !p.mass_only {
            if let Some(t) = s.temp {
                let mix = if p.units[s.from].kind == Kind::Feed {
                    Some(s.mix)
                } else {
                    states.get(j).and_then(|x| x.mix)
                };
                if let Some(w) = mix {
                    let cp = p.data.cp(w);
                    if p.data.has_cp(w) && cp.is_finite() && cp > 0. {
                        d.equation([(j, -cp * t), (n + j, 1.)], 0.);
                    } else {
                        d.partial = true;
                    }
                } else {
                    d.partial = true;
                }
            }
        }
    }
    for link in &p.links {
        d.equation(
            [(link.target, 1.), (link.source, -link.factor)],
            link.offset,
        );
    }
    for (i, u) in p.units.iter().enumerate() {
        let ins = p.inputs(i);
        let outs = p.outputs(i);
        if u.kind == Kind::Outlet {
            d.partial |= u.spec.target.is_some() && !p.mass_only;
            continue;
        }
        if u.kind == Kind::Feed {
            continue;
        }
        if ins.is_empty() || outs.len() != u.kind.products() {
            d.partial = true;
            continue;
        }
        let terms = |offset| {
            ins.iter()
                .map(move |j| (offset + *j, 1.))
                .chain(outs.iter().map(move |j| (offset + *j, -1.)))
        };
        d.equation(terms(0), 0.);
        if !p.mass_only && u.kind == Kind::Compressor {
            if let Some(f) = gas::factor(p, i) {
                let cp = p.data.cp(p.streams[ins[0]].mix);
                d.equation(
                    [
                        (n + outs[0], 1.),
                        (n + ins[0], -f),
                        (ins[0], -cp * 273.15 * (f - 1.)),
                    ],
                    0.,
                );
            } else {
                d.partial = true;
            }
        } else if !p.mass_only {
            d.equation(
                terms(n),
                if u.kind == Kind::HeatExchanger {
                    -u.duty
                } else {
                    0.
                },
            );
        }
        if u.kind == Kind::Splitter {
            let split = u.spec.recovery[0];
            d.equation([(outs[0], 1.), (ins[0], -split)], 0.);
            if !p.mass_only {
                d.equation([(outs[0] + n, 1.), (ins[0] + n, -split)], 0.);
            }
        } else if outs.len() == 2 {
            // A local split at a solved composition is a linear mass constraint.
            // For an isothermal split, enthalpy is partitioned by heat-capacity flow.
            d.partial = true;
            let (a, b) = (ins[0], outs[0]);
            if let (Some(feed), Some(top)) = (states.get(a), states.get(b)) {
                if let (Some(m), Some(t), Some(w), Some(x)) =
                    (feed.mass, top.mass, feed.mix, top.mix)
                {
                    if m > 0. && t > 0. && t < m {
                        let split = t / m;
                        d.equation([(b, 1.), (a, -split)], 0.);
                        if !p.mass_only && p.data.has_cp(w) && p.data.has_cp(x) {
                            d.equation(
                                [(n + b, 1.), (n + a, -split * p.data.cp(x) / p.data.cp(w))],
                                0.,
                            );
                        }
                    }
                }
            }
        }
    }
    d.rank = d.pivots.len();
    d.free = (0..d.variables)
        .filter(|j| !d.pivots.contains_key(j))
        .collect();
    d
}

pub(super) fn propagate(p: &Project, r: &mut Solution) -> bool {
    let n = p.streams.len();
    let d = degrees(p, &r.states);
    if d.conflicts > 0 {
        return false;
    }
    let mut changed = false;
    for (j, state) in r.states.iter_mut().enumerate() {
        if state.mass.is_none() {
            if let Some(v) = d.value(j) {
                state.mass = Some(v);
                changed = true;
            }
        }
        if !p.mass_only && state.temp.is_none() {
            if let (Some(heat), Some(m), Some(w)) = (d.value(n + j), state.mass, state.mix) {
                let capacity = m * p.data.cp(w);
                if capacity > 0. && capacity.is_finite() {
                    state.temp = Some(heat / capacity);
                    changed = true;
                }
            }
        }
    }
    changed
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn solved_split_degrees() {
        for p in [
            Project::air_example(),
            Project::flash_example(),
            Project::column_example(),
        ] {
            let r = solve(&p);
            let d = degrees(&p, &r.states);
            assert_eq!(d.conflicts, 0);
            assert!(d.free.is_empty(), "{:?}", d.free);
        }
    }
    #[test]
    fn linked_feed_balance() {
        let mut p = Project::example();
        p.mass_only = true;
        p.streams[0].mass = None;
        p.streams[1].mass = None;
        p.streams[2].mass = Some(12.);
        assert_eq!(degrees(&p, &[]).free.len(), 1);
        p.links.push(FlowLink {
            source: 0,
            target: 1,
            factor: 2.,
            offset: 0.,
        });
        assert_eq!(degrees(&p, &[]).free.len(), 0);
        let r = solve(&p);
        assert!(!r.failed(), "{r:?}");
        assert!(close(r.states[0].mass.unwrap(), 4.));
        p.streams[0].mass = Some(3.);
        assert!(solve(&p).failed());
    }
    #[test]
    fn exchanger_reverse() {
        let mut p = Project::default();
        for k in [Kind::Feed, Kind::HeatExchanger, Kind::Outlet] {
            p.add(k, [0.; 2]);
        }
        p.connect(0, Some(1), [0.; 2]);
        p.connect(1, Some(2), [0.; 2]);
        p.units[1].duty = 41.8;
        p.streams[1].mass = Some(1.);
        p.streams[1].temp = Some(40.);
        let r = solve(&p);
        assert!(close(r.states[0].temp.unwrap(), 30.));
        assert!(degrees(&p, &r.states).free.is_empty());
    }
}
