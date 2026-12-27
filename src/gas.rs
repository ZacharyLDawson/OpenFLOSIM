//! Adiabatic ideal-gas machine using constant component gas Cp values.
//! Reference: https://www.grc.nasa.gov/WWW/k-12/airplane/EngineTheory.pdf
use super::*;

pub fn path(p: &Project, s: &Stream) -> bool {
    p.units[s.from].kind == Kind::Compressor
        || s.to.is_some_and(|i| p.units[i].kind == Kind::Compressor)
}

/// Absolute outlet temperature divided by absolute inlet temperature.
/// The specified pressure ratio is always high pressure over low pressure.
pub fn factor(p: &Project, i: usize) -> Option<f64> {
    let u = &p.units[i];
    let s = &p.streams[*p.inputs(i).first()?];
    let w = s.mix;
    let cp = p.data.cp(w);
    let eta = u.spec.efficiency;
    let ratio = u.equipment.gas_ratio;
    if !p.data.molar(w)
        || !p.data.has_cp(w)
        || !(eta > 0. && eta <= 1. && ratio >= 1. && ratio.is_finite())
    {
        return None;
    }
    let gas_r = 8.314462618
        * w.iter()
            .zip(p.data.mw)
            .filter(|(x, _)| **x > 0.)
            .map(|(x, m)| x / m)
            .sum::<f64>();
    if cp <= gas_r {
        return None;
    }
    let ideal = ratio.powf(gas_r / cp);
    Some(if u.equipment.variant == Variant::Turbine {
        1. + eta * (1. / ideal - 1.)
    } else {
        1. + (ideal - 1.) / eta
    })
}

pub fn apply(
    p: &Project,
    r: &mut Solution,
    i: usize,
    a: usize,
    b: usize,
) -> Result<f64, &'static str> {
    let u = &p.units[i];
    if [a, b]
        .iter()
        .any(|j| (MASS.len()..MASS.len() + VOLUME.len()).contains(&p.streams[*j].rate_index()))
    {
        return Err("Choose mass or molar flow for both gas streams. Liquid volume conversions do not apply.");
    }
    if !u.equipment.gas_confirmed {
        return Err("Confirm gas-phase heat capacities under the machine properties. Library liquids are unsuitable.");
    }
    let f=factor(p,i).ok_or("Gas machine needs molar masses, gas Cp greater than R, pressure ratio ≥ 1 and efficiency in (0, 1].")?;
    let pin = p.units[p.streams[a].from].spec.pressure;
    if pin <= 0. {
        return Err("Set a positive absolute gas supply pressure.");
    }
    let ratio = u.equipment.gas_ratio;
    let pout = if u.equipment.variant == Variant::Turbine {
        pin / ratio
    } else {
        pin * ratio
    };
    let tin = r.states[a]
        .temp
        .map(|x| x + 273.15)
        .or_else(|| r.states[b].temp.map(|x| (x + 273.15) / f))
        .ok_or("Specify a gas temperature at either inlet or outlet.")?;
    let tout = tin * f;
    if !(tin > 0. && tout > 0. && tout.is_finite() && pout.is_finite()) {
        return Err("Check gas temperature and pressure ratio.");
    }
    if r.states[b].temp.is_some_and(|x| !close(x + 273.15, tout)) {
        return Err(
            "Gas temperatures conflict with pressure ratio and efficiency. Free one temperature.",
        );
    }
    let power = r.states[a].mass.unwrap() * r.states[a].cp * (tout - tin);
    if !power.is_finite() {
        return Err("Gas shaft power out of range.");
    }
    // Ideal-gas density at each machine boundary. R is in kJ/(kg K).
    let gas_r = 8.314462618
        * p.streams[a]
            .mix
            .iter()
            .zip(p.data.mw)
            .filter(|(w, _)| **w > 0.)
            .map(|(w, m)| w / m)
            .sum::<f64>();
    r.states[a].phase_density = Some(pin / (gas_r * tin));
    r.states[b].phase_density = Some(pout / (gas_r * tout));
    r.states[a].gas = true;
    r.states[b].gas = true;
    r.states[a].pressure = Some(pin);
    r.states[b].pressure = Some(pout);
    r.states[a].temp = Some(tin - 273.15);
    r.states[b].temp = Some(tout - 273.15);
    r.states[b].shaft = power;
    Ok(power)
}

#[test]
fn gas_machine_balance_and_inverse() {
    let mut p = Project::default();
    p.mass_only = false;
    p.names[0] = "Dry air".into();
    p.data.cp[0] = 1.005;
    p.data.mw[0] = 28.97;
    p.data.rho[0] = 0.;
    p.data.mu[0] = 0.;
    for k in [Kind::Feed, Kind::Compressor, Kind::Outlet] {
        p.add(k, [0.; 2]);
    }
    p.connect(0, Some(1), [0.; 2]);
    p.connect(1, Some(2), [0.; 2]);
    p.streams[0].mass = Some(2.);
    p.streams[0].temp = Some(26.85);
    p.units[1].equipment.gas_ratio = 2.;
    p.units[1].spec.efficiency = 0.8;
    assert!(solve(&p).failed());
    p.units[1].equipment.gas_confirmed = true;
    let r = solve(&p);
    assert!(!r.failed(), "{:?}", r.issues);
    assert_eq!(r.states[1].pressure, Some(300.));
    assert!((r.states[0].phase_density.unwrap() - 1.742).abs() < 0.002);
    assert!((r.states[1].shaft - 165.).abs() < 1.);
    assert!(r.balance.unwrap()[1].abs() < 1e-8);
    p.streams[0].temp = None;
    p.streams[1].temp = r.states[1].temp;
    assert!(close(solve(&p).states[0].temp.unwrap(), 26.85));
    p.units[1].equipment.variant = Variant::Turbine;
    let r = solve(&p);
    assert_eq!(r.states[1].pressure, Some(75.));
    assert!(r.states[1].shaft < 0.);
    p.units[2].spec.target = Some(100.);
    assert!(solve(&p).failed());
}
