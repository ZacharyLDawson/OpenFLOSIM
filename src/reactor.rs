//! Steady isothermal, constant-volume-flow mass conversion.
//! Kinetic models track lumped mass, without inferring chemistry from names.
use super::*;

#[derive(Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Reaction {
    pub reactant: Option<usize>,
    pub product: Option<usize>,
    pub conversion_pct: f64,
    pub rate_per_s: f64,
    pub residence_s: f64,
    pub gibbs_kj_mol: f64,
    pub temperature_k: f64,
}
impl Default for Reaction {
    fn default() -> Self {
        Self {
            reactant: None,
            product: None,
            conversion_pct: 0.,
            rate_per_s: 0.,
            residence_s: 60.,
            gibbs_kj_mol: 0.,
            temperature_k: 298.15,
        }
    }
}
impl Reaction {
    pub fn outlet(&self, p: &Project, v: Variant, mut w: Mix) -> Result<Mix, &'static str> {
        let (a, b) = match (self.reactant, self.product) {
            (Some(a), Some(b)) if a != b && a < p.names.len() && b < p.names.len() => (a, b),
            _ => return Err(
                "Select distinct components A and B. Add missing components in Home → Components.",
            ),
        };
        let combined = w[a] + w[b];
        if v == Variant::Equilibrium {
            if !(p.data.mw[a] > 0. && p.data.mw[b] > 0. && close(p.data.mw[a], p.data.mw[b])) {
                return Err("Ideal A ⇌ B equilibrium requires equal, positive molar masses.");
            }
            if !(self.temperature_k > 0.
                && self.temperature_k.is_finite()
                && self.gibbs_kj_mol.is_finite())
            {
                return Err("Specify a positive absolute temperature and finite standard reaction Gibbs energy.");
            }
            // K = xB / xA, https://goldbook.iupac.org/terms/view/S05915
            let log_k = -self.gibbs_kj_mol / (0.008314462618 * self.temperature_k);
            let minor = combined / (1. + log_k.abs().exp());
            (w[a], w[b]) = if log_k >= 0. {
                (minor, combined - minor)
            } else {
                (combined - minor, minor)
            };
        } else {
            let x = match v {
                Variant::Standard => self.conversion_pct / 100.,
                Variant::Cstr | Variant::Pfr => {
                    let da = self.rate_per_s * self.residence_s;
                    if !(self.rate_per_s >= 0. && self.residence_s > 0. && da.is_finite()) {
                        return Err("Enter a non-negative first-order rate constant and positive residence time.");
                    }
                    if v == Variant::Cstr {
                        da / (1. + da)
                    } else {
                        -(-da).exp_m1()
                    }
                }
                _ => return Err("Choose a reactor model."),
            };
            if !(0.0..=1.).contains(&x) {
                return Err("Set conversion between 0 and 100%.");
            }
            let converted = w[a] * x;
            w[a] -= converted;
            w[b] += converted;
        }
        Ok(w)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn project() -> Project {
        let mut p = Project::default();
        p.mass_only = true;
        p.names = vec!["A".into(), "B".into(), "Inert".into()];
        for k in [Kind::Feed, Kind::Reactor, Kind::Outlet] {
            p.add(k, [0.; 2]);
        }
        p.connect(0, Some(1), [0.; 2]);
        p.connect(1, Some(2), [0.; 2]);
        p.streams[0].mix = base([0.6, 0.1, 0.3, 0.], 0.);
        p.streams[0].mass = Some(5.);
        p.units[1].equipment.reaction = Reaction {
            reactant: Some(0),
            product: Some(1),
            rate_per_s: 0.1,
            residence_s: 10.,
            conversion_pct: 25.,
            ..Default::default()
        };
        p
    }
    #[test]
    fn reactor_kinetics_and_inerts() {
        let mut p = project();
        for (variant, expected) in [
            (Variant::Standard, 0.45),
            (Variant::Cstr, 0.3),
            (Variant::Pfr, 0.6 * (-1.0f64).exp()),
        ] {
            p.units[1].equipment.variant = variant;
            let r = solve(&p);
            assert!(!r.failed(), "{:?}", r.issues);
            let w = r.states[1].mix.unwrap();
            assert!(close(w[0], expected) && close(w[1], 0.7 - expected) && close(w[2], 0.3));
            assert_eq!(r.states[1].mass, Some(5.));
        }
        p.mass_only = false;
        assert!(solve(&p).failed());
    }
    #[test]
    fn reactor_equilibrium_and_validation() {
        let mut p = project();
        p.units[1].equipment.variant = Variant::Equilibrium;
        assert!(solve(&p).failed());
        p.data.mw[1] = p.data.mw[0];
        let w = solve(&p).states[1].mix.unwrap();
        assert!(close(w[0], 0.35) && close(w[1], 0.35));
        p.units[1].equipment.reaction.product = Some(0);
        assert!(solve(&p).failed());
    }
}
