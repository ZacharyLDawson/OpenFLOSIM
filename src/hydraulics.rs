use super::*;

fn change(u: &Unit) -> f64 {
    match u.kind {
        Kind::Pump => u.spec.pressure,
        Kind::Valve | Kind::Filter => -u.spec.pressure,
        _ => 0.,
    }
}
// Darcy-Weisbach, laminar and Swamee-Jain turbulent factors with transition blending.
// All calculations in SI, pressures returned in absolute kPa or kPa difference.
fn pipe(data: Data, w: Mix, m: f64, p: Pipe) -> (f64, f64) {
    let rho = data.density(w);
    let d = p.diameter / 1000.;
    let v = m / (rho * std::f64::consts::PI * d * d / 4.);
    let re = rho * v * d / data.viscosity(w);
    let factor = if re <= 0. {
        0.
    } else if re <= 2000. {
        64. / re
    } else {
        let turbulent = 0.25
            / (p.roughness / p.diameter / 3.7 + 5.74 / re.powf(0.9))
                .log10()
                .powi(2);
        let t = ((re - 2000.) / 2000.).min(1.);
        (1. - t) * 64. / re + t * turbulent
    };
    (
        rho * (factor * p.length / d * v * v / 2. + 9.80665 * p.rise) / 1000.,
        v,
    )
}
fn invalid(a: Pipe) -> bool {
    a.diameter <= 0.
        || a.length < 0.
        || a.roughness < 0.
        || a.roughness >= a.diameter
        || a.rise.abs() > a.length
}
pub fn specify_flows(p: &Project, r: &mut Solution) {
    for (j, s) in p.streams.iter().enumerate() {
        if invalid(s.pipe) {
            r.issue(vec![Item::Stream(j)],"Check pipe dimensions. Length must cover elevation and roughness must be smaller than bore.",true);
        }
    }
    'outlets: for (i, u) in p.units.iter().enumerate() {
        if u.kind != Kind::Outlet {
            continue;
        }
        let Some(target) = u.spec.target else {
            continue;
        };
        let mut chain = Vec::new();
        let mut index = i;
        let mut inlet = 0.;
        while p.units[index].kind != Kind::Feed {
            let ins = p.inputs(index);
            if ins.len() != 1
                || chain.len() >= p.streams.len()
                || p.units[index].kind.products() > 1
            {
                r.issue(
                    vec![Item::Unit(i)],
                    "Pressure-driven flow needs a single path from feed to outlet.",
                    true,
                );
                continue 'outlets;
            }
            if invalid(p.streams[ins[0]].pipe) {
                continue 'outlets;
            }
            chain.push(ins[0]);
            index = p.streams[ins[0]].from;
            inlet += change(&p.units[index]);
        }
        inlet += p.units[index].spec.pressure;
        let w = p.streams[*chain.last().unwrap()].mix;
        let outlet = |m| {
            inlet
                - chain
                    .iter()
                    .map(|j| pipe(p.data, w, m, p.streams[*j].pipe).0)
                    .sum::<f64>()
        };
        let mut high = 1.;
        while outlet(high) > target && high < 1e9 {
            high *= 2.;
        }
        if outlet(0.) <= target || outlet(high) > target {
            r.issue(
                vec![Item::Unit(i)],
                "No positive flow at this back pressure. Check pump rise, elevation and friction.",
                true,
            );
            continue;
        }
        let mut low = 0.;
        for _ in 0..85 {
            let mid = (low + high) / 2.;
            if outlet(mid) > target {
                low = mid
            } else {
                high = mid
            }
        }
        if let Some(&j) = chain
            .iter()
            .find(|&&j| r.states[j].mass.is_some_and(|x| !close(x, high)))
        {
            r.issue(vec![Item::Unit(i),Item::Stream(j)],&format!("Back pressure implies {high:.5} kg/s. Using specified flow for balances. Clear the flow or back pressure."),true);
            continue;
        }
        for j in chain {
            r.states[j].mass = Some(high);
        }
    }
}
pub fn calculate(p: &Project, r: &mut Solution) {
    let mut blocked: Vec<_> = p.streams.iter().map(|s| invalid(s.pipe)).collect();
    for _ in 0..p.streams.len() {
        let mut progress = false;
        for (j, s) in p.streams.iter().enumerate() {
            if blocked[j] || r.states[j].pressure.is_some() {
                continue;
            }
            let u = &p.units[s.from];
            let mut inlet = u.spec.pressure;
            if u.kind != Kind::Feed {
                let ins = p.inputs(s.from);
                if ins.iter().any(|k| r.states[*k].pressure.is_none()) {
                    continue;
                }
                inlet = ins
                    .iter()
                    .map(|k| r.states[*k].pressure.unwrap())
                    .fold(f64::INFINITY, f64::min);
            }
            let x = &mut r.states[j];
            let w = x.mix.unwrap();
            let mass = x.mass.unwrap();
            let (drop, v) = pipe(p.data, w, mass, s.pipe);
            x.loss = drop;
            x.velocity = v;
            let pressure = inlet + change(u) - drop;
            x.pressure = Some(pressure);
            if u.kind == Kind::Pump {
                x.shaft = mass / p.data.density(w) * u.spec.pressure / u.spec.efficiency;
            }
            if !pressure.is_finite()
                || pressure <= 0.
                || inlet + change(u) <= 0.
                || inlet <= 0.
                || !x.shaft.is_finite()
            {
                x.pressure = None;
                x.shaft = 0.;
                x.velocity = 0.;
                x.loss = 0.;
                r.issue(vec![Item::Stream(j),Item::Unit(s.from)],"Invalid absolute pressure or pump input. Check bore, flow, elevation and pressure settings. Mass and thermal results remain available.",true);
                blocked[j] = true;
                continue;
            }
            progress = true;
        }
        if !progress {
            break;
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn pressure_warning_keeps_balance() {
        let mut p = Project::example();
        p.streams[0].pipe.diameter = 2.;
        let r = solve(&p);
        assert!(!r.failed() && !r.issues.is_empty());
        assert_eq!(r.states[2].mass, Some(3.));
        assert!(r.balance.is_some());
    }
    #[test]
    fn pressure_inverse_and_pump_work() {
        let mut p = Project::default();
        for k in [Kind::Feed, Kind::Pump, Kind::Outlet] {
            p.add(k, [0.; 2]);
        }
        p.connect(0, Some(1), [0.; 2]);
        p.connect(1, Some(2), [0.; 2]);
        p.streams[0].mass = Some(2.);
        p.streams[0].temp = Some(20.);
        p.streams[1].pipe.rise = 2.;
        let r = solve(&p);
        assert!(!r.failed());
        let out = r.states[1];
        assert!(close(out.shaft, 200. / 997. / 0.75));
        assert!(close(out.loss - r.states[0].loss, 2. * 9.80665 * 0.997));
        p.units[2].spec.target = out.pressure;
        p.streams[0].mass = None;
        assert!(close(solve(&p).states[1].mass.unwrap(), 2.));
        p.streams[0].mass = Some(4.);
        let conflict = solve(&p);
        assert!(!conflict.failed() && conflict.issues.iter().any(|i| i.warning));
        assert_eq!(conflict.states[1].mass, Some(4.));
    }
    #[test]
    fn both_products_close_balances() {
        for k in [Kind::Column, Kind::Separator, Kind::Splitter] {
            let mut p = Project::default();
            for kind in [Kind::Feed, k, Kind::Outlet, Kind::Outlet] {
                p.add(kind, [0.; 2]);
            }
            p.connect(0, Some(1), [0.; 2]);
            p.connect(1, Some(2), [0.; 2]);
            p.connect(1, Some(3), [0.; 2]);
            for m in &catalog()[1..4] {
                p.add_material(m).unwrap();
            }
            p.streams[0].mix = base([0., 0.4, 0.6, 0.], 0.);
            p.streams[0].mass = Some(1.);
            p.streams[0].temp = Some(25.);
            let r = solve(&p);
            assert!(!r.failed(), "{r:?}");
            assert!(r.balance.unwrap().iter().all(|v| v.abs() < 1e-8));
            if k == Kind::Column {
                let expected = 0.36 / (0.36 + 0.60 * 9. / (9. + 2.4_f64.powi(6)));
                assert!(close(r.states[1].mix.unwrap()[1], expected));
            }
        }
    }
}

#[test]
fn bad_pipe_is_local() {
    let mut p = Project::default();
    for i in 0..2 {
        let a = p.add(Kind::Feed, [0.; 2]);
        let b = p.add(Kind::Outlet, [0.; 2]);
        p.connect(a, Some(b), [0.; 2]);
        p.streams[i].mass = Some(1.);
        p.streams[i].temp = Some(20.);
    }
    p.streams[0].pipe.diameter = 0.;
    p.streams[1].mass = None;
    p.units[3].spec.target = Some(145.);
    let r = solve(&p);
    assert!(!r.failed(), "{r:?}");
    assert!(r.states[0].pressure.is_none());
    assert!(close(r.states[1].pressure.unwrap(), 145.));
}
