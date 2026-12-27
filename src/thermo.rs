//! Binary, isothermal Peng–Robinson flash. Pressures in kPa, temperature in K.
//! Critical constants and acentric factors from thermo 0.6.1 Chemical.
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
pub fn flash(ids: [usize; 2], t: f64, p: f64, first: f64) -> Option<Flash> {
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
