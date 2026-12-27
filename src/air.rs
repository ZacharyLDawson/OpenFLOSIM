use super::*;

const MOL_H: usize = MASS.len() + VOLUME.len() + 2;

impl Project {
    /// Humid air recycle on a 100 mol/h product basis. The separator
    /// represents an imposed water removal, without a dew-point calculation.
    pub fn air_example() -> Self {
        use Kind::*;
        let mut p = Self {
            mass_only: true,
            ..Default::default()
        };
        p.add_material(&Material {
            name: "Dry air".into(),
            mw: 28.97,
            ..Default::default()
        })
        .unwrap();
        for (kind, x, y, tag) in [
            (Feed, 80., 268., "Humid air"),
            (Mixer, 310., 250., "Mixer"),
            (Separator, 550., 250., "A/C"),
            (Splitter, 790., 232., "Flow divider"),
            (Outlet, 1030., 250., "Product air"),
            (Outlet, 790., 435., "Condensate"),
        ] {
            let i = p.add(kind, [x, y]);
            p.units[i].tag = tag.into();
        }
        for (from, to) in [(0, 1), (1, 2), (2, 3), (2, 5), (3, 1), (3, 4)] {
            let i = p.connect(from, Some(to), [0.; 2]);
            let s = &mut p.streams[i];
            s.mole = true;
            s.flow_unit = Some(MOL_H);
            s.temp = None;
        }
        p.streams[4].role = LineRole::Recycle;
        let feed = &mut p.streams[0];
        feed.mix = convert(base([0.1, 0.9, 0., 0.], 0.), false, p.data.mw);
        feed.mass = Some(110. / rate_scale(MOL_H, p.data, Some(feed.mix)).1);

        // 16.5 mol/h water in mixed air, 6.5 mol/h remain in the gas.
        p.units[2].spec.recovery[0] = 6.5 / 16.5;
        p.units[2].spec.recovery[1] = 1.;
        p.units[3].spec.recovery[0] = 550. / 650.;
        p.notes.push(Note {
            view: 0,
            pos: [330., 420.],
            text: "Specified recoveries and recycle split. No dew point or cooling duty.".into(),
            leader: false,
        });
        p
    }
}

#[test]
fn air_example_closes_recycle_on_a_molar_basis() {
    let p = Project::air_example();
    assert!(p.valid());
    let result = solve(&p);
    assert!(!result.failed(), "{result:?}");
    for (j, (expected_rate, water_fraction)) in [
        (110., 0.1),
        (660., 0.025),
        (650., 0.01),
        (10., 1.),
        (550., 0.01),
        (100., 0.01),
    ]
    .into_iter()
    .enumerate()
    {
        let x = result.states[j];
        let mol_h = x.mass.unwrap() * rate_scale(MOL_H, p.data, x.mix).1;
        let water = convert(x.mix.unwrap(), true, p.data.mw)[0];
        assert!((mol_h - expected_rate).abs() < 1e-5, "stream {j}: {mol_h}");
        assert!((water - water_fraction).abs() < 1e-8, "stream {j}: {water}");
        assert!(x.heat().is_none());
    }
}
