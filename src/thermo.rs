//! Binary, isothermal Peng–Robinson flash. Pressures in kPa, temperature in K.
//! Critical constants and acentric factors from thermo 0.6.1 Chemical.
use super::*;
use std::f64::consts::TAU;
pub const HC: [(&str, f64, f64, f64, f64); 10] = [
    ("Methane", 190.564, 4599.2, 0.01142, 16.04246),
    ("Ethane", 305.322, 4872.2, 0.0995, 30.06904),
    ("Propane", 369.89, 4251.2, 0.1521, 44.09562),
    ("n-Butane", 425.125, 3796., 0.201, 58.1222),
    ("n-Pentane", 469.7, 3367.5, 0.251, 72.14878),
    ("n-Hexane", 507.82, 3044.1, 0.3, 86.17536),
    ("n-Heptane", 540.2, 2735.73, 0.349, 100.20194),
    ("n-Octane", 568.74, 2483.59, 0.398, 114.22852),
    ("Benzene", 562.02, 4907.277, 0.211, 78.11184),
    ("Toluene", 591.75, 4126.3, 0.2657, 92.13842),
];
pub struct Flash {
    pub vapour: f64,
    pub liquid_x: f64,
    pub vapour_y: f64,
    pub zl: f64,
    pub zv: f64,
    pub iterations: usize,
}
type Pair = [f64; 2];
fn log_phi(x: Pair, a: Pair, b: Pair, gas: bool) -> Option<(Pair, f64)> {
    let sum = x[0] * a[0] + x[1] * a[1];
    let attraction = sum * sum;
    let covol = x[0] * b[0] + x[1] * b[1];
    // Depress the PR cubic, then select the smallest or largest physical root.
    let c = covol - 1.;
    let d = attraction - 3. * covol * covol - 2. * covol;
    let e = covol * (covol * covol + covol - attraction);
    let p = d - c * c / 3.;
    let q = 2. * c.powi(3) / 27. - c * d / 3. + e;
    let disc = q * q / 4. + (p / 3.).powi(3);
    let z = if disc >= 0. {
        (-q / 2. + disc.sqrt()).cbrt() + (-q / 2. - disc.sqrt()).cbrt() - c / 3.
    } else {
        let r = (-p / 3.).sqrt();
        let angle = (-q / (2. * r.powi(3))).clamp(-1., 1.).acos();
        let mut roots: [f64; 3] =
            std::array::from_fn(|k| 2. * r * ((angle + TAU * k as f64) / 3.).cos() - c / 3.);
        roots.sort_by(f64::total_cmp);
        if gas {
            roots[2]
        } else {
            roots.into_iter().find(|v| *v > covol)?
        }
    };
    if z <= covol {
        return None;
    }
    let h = 2_f64.sqrt();
    let ratio = ((z + (1. + h) * covol) / (z + (1. - h) * covol)).ln();
    let logs = std::array::from_fn(|i| {
        b[i] / covol * (z - 1.)
            - (z - covol).ln()
            - attraction / (2. * h * covol) * (2. * a[i] / sum - b[i] / covol) * ratio
    });
    Some((logs, z))
}
fn flash(ids: [usize; 2], t: f64, p: f64, first: f64) -> Option<Flash> {
    if ids[0] == ids[1] || first <= 0. || first >= 1. || t <= 0. || p <= 0. {
        return None;
    }
    let mut a = [0.; 2];
    let mut b = [0.; 2];
    let mut k = [0.; 2];
    for i in 0..2 {
        let (_, tc, pc, w, _) = HC[ids[i]];
        let tr = t / tc;
        let m = 0.37464 + 1.54226 * w - 0.26992 * w * w;
        a[i] = (0.457235529 * p / pc).sqrt() * (1. + m * (1. - tr.sqrt())) / tr;
        b[i] = 0.077796074 * p / pc / tr;
        k[i] = pc / p * (5.373 * (1. + w) * (1. - 1. / tr)).exp();
    }
    let feed = [first, 1. - first];
    for iterations in 1..=100 {
        let residual = |v: f64| {
            (0..2)
                .map(|i| feed[i] * (k[i] - 1.) / (1. + v * (k[i] - 1.)))
                .sum::<f64>()
        };
        let mut lo = 0.;
        let mut hi = 1.;
        for _ in 0..60 {
            let mid = (lo + hi) / 2.;
            if residual(mid) > 0. {
                lo = mid;
            } else {
                hi = mid;
            }
        }
        let v = (lo + hi) / 2.;
        let normalise = |x: Pair| x.map(|z| z / (x[0] + x[1]));
        let x = normalise(std::array::from_fn(|i| feed[i] / (1. + v * (k[i] - 1.))));
        let y = normalise(std::array::from_fn(|i| x[i] * k[i]));
        let (l, zl) = log_phi(x, a, b, false)?;
        let (g, zv) = log_phi(y, a, b, true)?;
        let next: Pair = std::array::from_fn(|i| (l[i] - g[i]).exp());
        if (0..2).all(|i| (next[i] / k[i]).ln().abs() < 1e-9) {
            if !(1e-8..1. - 1e-8).contains(&v) || (x[0] - y[0]).abs() < 1e-7 {
                return None;
            }
            return Some(Flash {
                vapour: v,
                liquid_x: x[0],
                vapour_y: y[0],
                zl,
                zv,
                iterations,
            });
        }
        k = next;
    }
    None
}
#[test]
fn reference_flash() {
    // Independent thermo.FlashVL with PRMIX, no interaction corrections.
    let r = flash([2, 3], 300., 600., 0.5).unwrap();
    assert!((r.vapour - 0.02801724).abs() < 1e-5);
    assert!((r.liquid_x - 0.49258956).abs() < 1e-5);
    assert!((r.vapour_y - 0.75708524).abs() < 1e-5);
    assert!(flash([2, 3], 300., 100., 0.5).is_none());
}

#[derive(Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct FlashSpec {
    pub kelvin: f64,
    pub kpa: f64,
}
impl Default for FlashSpec {
    fn default() -> Self {
        Self {
            kelvin: 300.,
            kpa: 600.,
        }
    }
}
pub struct PhaseSplit {
    pub result: Flash,
    pub recovery: Mix,
    pub indices: [usize; 2],
    pub density: [f64; 2],
}
impl FlashSpec {
    pub fn split(self, p: &Project, w: Mix) -> Result<PhaseSplit, &'static str> {
        if !p.mass_only {
            return Err("Use Mass balance only for a fixed T/P flash. Liquid pipe losses and sensible heat cannot represent phase change.");
        }
        let components: Vec<_> = w
            .iter()
            .enumerate()
            .filter_map(|(i, v)| (*v > 0.).then_some(i))
            .collect();
        let indices: [usize; 2] = components
            .try_into()
            .map_err(|_| "Peng–Robinson requires exactly two supported hydrocarbons.")?;
        let mut ids = [0; 2];
        for (slot, &j) in indices.iter().enumerate() {
            let label = &p.names[j];
            ids[slot] = HC
                .iter()
                .position(|c| {
                    c.0.eq_ignore_ascii_case(label)
                        || c.0
                            .strip_prefix("n-")
                            .is_some_and(|name| name.eq_ignore_ascii_case(label))
                })
                .ok_or("Unsupported flash component. Choose two hydrocarbons from the list.")?;
            if (p.data.mw[j] / HC[ids[slot]].4 - 1.).abs() > 0.002 {
                return Err("Check the molar mass against the hydrocarbon reference data.");
            }
        }
        let z = convert(w, true, p.data.mw);
        let result=flash(ids,self.kelvin,self.kpa,z[indices[0]]).ok_or("No verified two-phase solution. Check pressure, temperature and composition. Single-phase outlets are unsupported.")?;
        let mut recovery = [0.; N];
        for (j, y) in indices
            .into_iter()
            .zip([result.vapour_y, 1. - result.vapour_y])
        {
            recovery[j] = result.vapour * y / z[j];
        }
        let density = |a: f64, compressibility: f64| {
            self.kpa * (a * p.data.mw[indices[0]] + (1. - a) * p.data.mw[indices[1]])
                / (compressibility * 8.314462618 * self.kelvin)
        };
        let density = [
            density(result.vapour_y, result.zv),
            density(result.liquid_x, result.zl),
        ];
        if !density.iter().all(|d| d.is_finite() && *d > 0.) {
            return Err("Invalid phase density.");
        }
        Ok(PhaseSplit {
            result,
            indices,
            recovery,
            density,
        })
    }
}
impl Project {
    pub fn flash_example() -> Self {
        let mut p = Self {
            mass_only: true,
            ..Default::default()
        };
        for j in [2, 3] {
            p.add_material(&Material {
                name: HC[j].0.to_owned(),
                mw: HC[j].4,
                ..Default::default()
            })
            .unwrap();
        }
        p.remove_material(0).unwrap();
        for (kind, x, y, tag) in [
            (Kind::Feed, 70., 220., "Hydrocarbons"),
            (Kind::Separator, 380., 220., "Flash drum"),
            (Kind::Outlet, 700., 105., "Vapour"),
            (Kind::Outlet, 700., 335., "Liquid"),
        ] {
            let i = p.add(kind, [x, y]);
            p.units[i].tag = tag.into();
        }
        p.units[1].spec.flash = Some(FlashSpec::default());
        for (a, b) in [(0, 1), (1, 2), (1, 3)] {
            let j = p.connect(a, Some(b), [0.; 2]);
            let s = &mut p.streams[j];
            s.temp = None;
            s.mole = true;
            s.flow_unit = Some(MASS.len() + VOLUME.len() + 5);
        }
        p.streams[0].mix = convert(base([0.5, 0.5, 0., 0.], 0.), false, p.data.mw);
        p.streams[0].mass = Some(100. * (HC[2].4 + HC[3].4) / 7200.);
        p
    }
}
#[test]
fn flash_flowsheet() {
    let mut p = Project::flash_example();
    let r = solve(&p);
    assert!(!r.failed(), "{:?}", r.issues);
    let mol = |j: usize| {
        let x = r.states[j];
        x.mass.unwrap() * rate_scale(MASS.len() + VOLUME.len() + 5, p.data, x.mix).1
    };
    assert!((mol(1) - 2.801724).abs() < 1e-4);
    let rho = r.states[1].phase_density.unwrap();
    assert!(rho > 10. && rho < 20. && r.states[2].phase_density.unwrap() > 400.);
    assert_eq!(
        p.streams[1]
            .phase_rate(MASS.len(), p.data, r.states[1].mix, Some(rho))
            .1,
        VOLUME[0].1 / rho
    );
    assert!((mol(1) + mol(2) - 100.).abs() < 1e-6);
    for j in 0..2 {
        let component = |i: usize| r.states[i].mass.unwrap() * r.states[i].mix.unwrap()[j];
        assert!((component(1) + component(2) - component(0)).abs() < 1e-9);
    }
    p.units[1].spec.flash.as_mut().unwrap().kpa = 100.;
    assert!(solve(&p).failed());
}
