use super::*;
impl Project {
    pub fn loop_example() -> Self {
        use Kind::*;
        let mut p = Self::default();
        for (kind, x, y) in [
            (Feed, 70., 296.),
            (Mixer, 260., 278.),
            (Splitter, 450., 278.),
            (HeatExchanger, 650., 200.),
            (Mixer, 850., 278.),
            (Splitter, 1040., 278.),
            (Outlet, 1240., 296.),
        ] {
            p.add(kind, [x, y]);
        }
        for (a, b, role) in [
            (0, 1, LineRole::Process),
            (1, 2, LineRole::Process),
            (2, 3, LineRole::Process),
            (2, 4, LineRole::Bypass),
            (3, 4, LineRole::Process),
            (5, 1, LineRole::Recycle),
            (4, 5, LineRole::Process),
            (5, 6, LineRole::Purge),
        ] {
            let j = p.connect(a, Some(b), [0.; 2]);
            p.streams[j].role = role;
        }
        p.streams.swap(3, 4);
        p.streams[0].mass = Some(1.);
        p.streams[0].temp = Some(20.);
        p.units[2].spec.recovery[0] = 0.75;
        p.units[3].duty = 41.8;
        p.units[5].spec.recovery[0] = 0.5;
        p
    }
}
// Tear each marked return into a temporary sink and source. The source
// estimate is updated from the sink until all component rates close.
pub(super) fn iterate(p: &Project) -> Solution {
    let mut q = p.clone();
    let n = p.streams.len();
    let mut cuts = vec![];
    // Require a real return path before introducing a temporary source.
    for (j, s) in p
        .streams
        .iter()
        .enumerate()
        .filter(|(_, s)| s.role == LineRole::Recycle)
    {
        let Some(dest) = s.to else { continue };
        let mut pending = vec![dest];
        let mut seen = vec![false; p.units.len()];
        while let Some(i) = pending.pop() {
            if seen[i] {
                continue;
            }
            seen[i] = true;
            pending.extend(
                p.streams
                    .iter()
                    .filter(|x| x.from == i)
                    .filter_map(|x| x.to),
            );
        }
        if !seen[s.from] {
            let mut r = Solution::default();
            r.issue(
                vec![Item::Stream(j)],
                "A recycle must return upstream. Connect the loop or choose Process.",
                false,
            );
            return r;
        }
    }
    let seed = p
        .streams
        .iter()
        .find(|s| p.units[s.from].kind == Kind::Feed);
    for (j, s) in p.streams.iter().enumerate() {
        if s.role != LineRole::Recycle || s.to.is_none() {
            continue;
        }
        let sink = q.add(Kind::Outlet, [0.; 2]);
        let source = q.add(Kind::Feed, [0.; 2]);
        q.streams[j].to = Some(sink);
        let k = q.connect(source, s.to, [0.; 2]);
        let x = &mut q.streams[k];
        x.pipe = Pipe {
            length: 0.,
            ..Pipe::default()
        };
        x.mass = Some(1e-7);
        x.mix = seed.map_or(s.mix, |f| f.mix);
        x.temp = seed.and_then(|f| f.temp);
        cuts.push(j);
    }
    let targets = || cuts.iter().copied().map(Item::Stream).collect();
    for step in 1..=512 {
        let mut r = forward(&q, false);
        r.states.truncate(n);
        for issue in &mut r.issues {
            for t in &mut issue.targets {
                match *t {
                    Item::Unit(i) if i >= p.units.len() => {
                        *t = Item::Stream(cuts[(i - p.units.len()) / 2])
                    }
                    Item::Stream(i) if i >= n => *t = Item::Stream(cuts[i - n]),
                    _ => {}
                }
            }
        }
        if r.failed() {
            return r;
        }
        let mut done = true;
        for (idx, &j) in cuts.iter().enumerate() {
            let x = r.states[j];
            let guess = &mut q.streams[n + idx];
            let near = |a: f64, b: f64| (a - b).abs() <= 1e-11 * a.abs().max(b.abs()).max(1.);
            done &= near(x.mass.unwrap(), guess.mass.unwrap())
                && x.mix
                    .unwrap()
                    .iter()
                    .zip(guess.mix)
                    .all(|(a, b)| near(*a, b))
                && (p.mass_only
                    || match (x.temp, guess.temp) {
                        (Some(a), Some(b)) => near(a, b),
                        (None, None) => true,
                        _ => false,
                    });
            guess.mass = x.mass;
            guess.mix = x.mix.unwrap();
            guess.temp = x.temp;
        }
        if done {
            // Recalculate pressures on the original graph. No synthetic supply
            // pressure should escape into results downstream of a loop.
            if !p.mass_only {
                hydraulics::calculate(p, &mut r);
                r.issue(targets(),&format!("Recycle converged in {step} iterations. Loop pressure and dependent pressures require a network model and are unavailable."),true);
                if r.balance.is_some() {
                    let mut b = [0.; 3];
                    let mut components = [0.; N];
                    for (s, x) in p.streams.iter().zip(&r.states) {
                        let sign = (p.units[s.from].kind == Kind::Feed) as i32
                            - (p.units[s.to.unwrap()].kind == Kind::Outlet) as i32;
                        let m = sign as f64 * x.mass.unwrap();
                        b[0] += m;
                        b[1] += sign as f64 * x.heat().unwrap();
                        if p.units[s.from].kind == Kind::Compressor {
                            b[1] += x.shaft;
                        }
                        for (c, w) in components.iter_mut().zip(x.mix.unwrap()) {
                            *c += m * w;
                        }
                    }
                    b[1] += p
                        .units
                        .iter()
                        .filter(|u| u.kind == Kind::HeatExchanger)
                        .map(|u| u.duty)
                        .sum::<f64>();
                    b[2] = components.into_iter().map(f64::abs).fold(0., f64::max);
                    r.balance = Some(b);
                }
            }
            return r;
        }
    }
    let mut r = Solution::default();
    r.issue(targets(),"Recycle did not converge in 512 steps. Check split fractions, purge and feed specifications.",false);
    r
}
#[test]
fn loop_closes() {
    let mut p = Project::loop_example();
    let r = solve(&p);
    assert!(!r.failed(), "{r:?}");
    assert!(close(r.states[5].mass.unwrap(), 1.));
    assert!(close(r.states[4].mass.unwrap(), 0.5));
    assert!(close(r.states[7].temp.unwrap(), 30.));
    assert!(r.balance.unwrap().iter().all(|x| x.abs() < 1e-8));
    assert!(r.states[0].pressure.is_some() && r.states[7].pressure.is_none());
    p.mass_only = true;
    p.names = names();
    p.streams[0].mix = base([0.6, 0., 0., 0.4], 0.);
    let r = solve(&p);
    assert!(!r.failed());
    assert!(close(r.states[7].mix.unwrap()[3], 0.4));
}
