use eframe::egui::*;
#[path = "symbols.rs"]
mod symbols;
use crate::ui::theme::*;
use flowsim::*;
pub const VIEWS: [&str; 3] = ["PFD", "BFD", "P&ID"];
pub enum Mark {
    Line(Vec<Pos2>, Color32, f32),
    Area(Vec<Pos2>, Color32, Color32),
    Label(Pos2, String, f32, Color32, Option<f32>),
}
#[derive(Default)]
pub struct Drawing(pub Vec<Mark>);
impl Drawing {
    pub fn line(&mut self, p: Vec<Pos2>, c: Color32, w: f32) {
        self.0.push(Mark::Line(p, c, w));
    }
    fn area(&mut self, p: Vec<Pos2>, fill: Color32, c: Color32) {
        self.0.push(Mark::Area(p, fill, c));
    }
    fn rect(&mut self, r: Rect, fill: Color32, c: Color32) {
        self.area(
            vec![
                r.left_top(),
                r.right_top(),
                r.right_bottom(),
                r.left_bottom(),
            ],
            fill,
            c,
        )
    }
    pub fn text(&mut self, p: Pos2, t: impl Into<String>, size: f32, c: Color32) {
        self.0.push(Mark::Label(p, t.into(), size, c, None));
    }
    pub fn paint(&self, painter: &Painter, origin: Pos2, z: f32) {
        let map = |p: &Pos2| origin + p.to_vec2() * z;
        for mark in &self.0 {
            match mark {
                Mark::Line(ps, c, w) => {
                    painter.add(Shape::line(
                        ps.iter().map(map).collect(),
                        Stroke::new((w * z).max(1.), *c),
                    ));
                }
                Mark::Area(ps, f, c) => {
                    painter.add(Shape::convex_polygon(
                        ps.iter().map(map).collect(),
                        *f,
                        Stroke::new((1.4 * z).max(1.), *c),
                    ));
                }
                Mark::Label(p, t, size, c, limit) => {
                    let mut px =
                        (size * z)
                            .round()
                            .max(if z < 0.55 || limit.is_some() { 1. } else { 12. });
                    if let Some(width) = limit {
                        let available = width * z;
                        while px > 1.
                            && painter
                                .layout_no_wrap(t.clone(), FontId::proportional(px), *c)
                                .size()
                                .x
                                > available
                        {
                            px -= 1.;
                        }
                    }
                    painter.text(
                        map(p),
                        Align2::CENTER_CENTER,
                        t,
                        FontId::proportional(px),
                        *c,
                    );
                }
            }
        }
    }
    pub fn bounds(&self) -> Rect {
        let mut r = Rect::NOTHING;
        for m in &self.0 {
            match m {
                Mark::Line(ps, ..) | Mark::Area(ps, ..) => {
                    for p in ps {
                        r.extend_with(*p)
                    }
                }
                Mark::Label(p, t, size, _, _) => {
                    r = r.union(Rect::from_center_size(
                        *p,
                        vec2(t.len() as f32 * size * 0.6, *size * 1.3),
                    ))
                }
            }
        }
        if r.is_positive() {
            r.expand(44.)
        } else {
            Rect::from_min_size(Pos2::ZERO, vec2(880., 500.))
        }
    }
    pub fn symbol(&mut self, k: Kind, p: Pos2, bfd: bool, c: Color32) {
        let at = |x, y| p + vec2(x, y);
        if bfd {
            self.rect(Rect::from_center_size(p, vec2(84., 48.)), PALE, c);
            let label = k.label();
            let mut line = |point, text: &str| {
                self.0
                    .push(Mark::Label(point, text.into(), 12., c, Some(75.)))
            };
            if let Some((first, second)) = label.split_once(' ') {
                line(p - vec2(0., 9.), first);
                line(p + vec2(0., 9.), second);
            } else {
                line(p, &label);
            }
            return;
        }
        match k {
            Kind::Feed | Kind::Outlet => {
                let f = PALE;
                self.area(
                    vec![
                        at(-42., -14.),
                        at(19., -14.),
                        at(42., 0.),
                        at(19., 14.),
                        at(-42., 14.),
                    ],
                    f,
                    c,
                );
                self.text(
                    at(-6., 0.),
                    if k == Kind::Feed { "FEED" } else { "OUT" },
                    12.,
                    c,
                );
            }
            Kind::Mixer => {
                self.area(vec![at(-42., -36.), at(42., 0.), at(-42., 36.)], PALE, c);
                self.text(at(-14., 0.), "M", 19., c);
            }
            Kind::Reactor => {
                self.line(vec![at(-42., 0.), at(42., 0.)], c, 2.);
                self.rect(Rect::from_center_size(p, vec2(42., 52.)), PALE, c);
                self.text(p, "R", 17., c);
            }
            Kind::Compressor => {
                self.line(vec![at(-42., 0.), at(42., 0.)], c, 2.);
                self.area(
                    vec![at(-27., -27.), at(27., -14.), at(27., 14.), at(-27., 27.)],
                    PALE,
                    c,
                );
            }
            Kind::Pump => {
                self.line(vec![at(-42., 0.), at(42., 0.)], c, 2.);
                self.area(vec![at(-29., 32.), at(0., 0.), at(29., 32.)], PALE, c);
                self.area(
                    (0..32)
                        .map(|i| {
                            let a = i as f32 * std::f32::consts::TAU / 32.;
                            at(26. * a.cos(), 26. * a.sin())
                        })
                        .collect(),
                    PALE,
                    c,
                );
                self.area(vec![at(-12., -15.), at(21., 0.), at(-12., 15.)], PALE, c);
            }
            Kind::Valve | Kind::Filter => {
                self.line(vec![at(-42., 0.), at(42., 0.)], c, 2.);
                if k == Kind::Valve {
                    for x in [-26., 26.] {
                        self.area(vec![at(x, 17.), at(x, -17.), p], PALE, c);
                    }
                    self.line(vec![p, at(0., -23.)], c, 2.);
                    self.line(vec![at(-10., -23.), at(10., -23.)], c, 2.);
                } else {
                    self.area(
                        vec![at(-28., 0.), at(0., -28.), at(28., 0.), at(0., 28.)],
                        PALE,
                        c,
                    );
                    for y in -3..=3 {
                        let y = y as f32 * 6.;
                        self.line(vec![at(0., y), at(0., y + 3.)], c, 2.);
                    }
                }
            }
            Kind::Splitter => {
                self.area(vec![at(-42., 0.), at(42., -32.), at(42., 32.)], PALE, c);
                self.text(at(15., 0.), "S", 18., c);
            }
            Kind::Tank | Kind::Column | Kind::Separator => {
                if k.products() == 2 {
                    for y in [-18., 18.] {
                        self.line(vec![at(0., y), at(42., y)], c, 2.);
                    }
                }
                self.line(
                    vec![at(-42., 0.), at(if k == Kind::Tank { 42. } else { 0. }, 0.)],
                    c,
                    2.,
                );
                let mut ps = vec![];
                for i in 0..=32 {
                    let a = i as f32 * std::f32::consts::TAU / 32.;
                    ps.push(at(
                        25. * a.cos(),
                        a.sin() * 10. + if i <= 16 { 27. } else { -27. },
                    ));
                }
                ps.push(at(25., -27.));
                self.area(ps, PALE, c);
                if k == Kind::Column {
                    for y in [-24., -12., 0., 12., 24.] {
                        self.line(vec![at(-24., y), at(24., y)], c, 1.3);
                    }
                }
                if k == Kind::Separator {
                    self.line(vec![at(-24., 0.), at(24., 0.)], c, 1.3);
                }
            }
            Kind::HeatExchanger => {
                self.line(vec![at(-42., 0.), at(42., 0.)], c, 2.);
                self.area(
                    (0..32)
                        .map(|i| {
                            let a = i as f32 * std::f32::consts::TAU / 32.;
                            at(30. * a.cos(), 30. * a.sin())
                        })
                        .collect(),
                    PALE,
                    c,
                );
                self.line(
                    vec![at(-21., 20.), at(-11., -11.), at(11., 11.), at(21., -20.)],
                    c,
                    2.,
                );
            }
        }
    }
}
pub fn sync_geometry(p: &mut Project, v: usize) {
    for u in &mut p.units {
        u.pos = [u.pos[v]; 3];
    }
    for s in &mut p.streams {
        s.bend = [s.bend[v]; 3];
        s.end = [s.end[v]; 3];
    }
}
pub fn port(p: &Project, i: usize, v: usize, out: bool) -> Pos2 {
    Pos2::from(p.units[i].pos[v]) + vec2(if out { 42. } else { -42. }, 0.)
}
pub fn product_port(p: &Project, i: usize, v: usize, lower: bool) -> Pos2 {
    let mut a = port(p, i, v, true);
    if p.units[i].kind.products() == 2 {
        a.y += if lower { 18. } else { -18. };
    }
    a
}
pub fn route(p: &Project, j: usize, v: usize) -> Vec<Pos2> {
    let s = &p.streams[j];
    let a = product_port(p, s.from, v, s.lower);
    let Some(i) = s.to else {
        let b = Pos2::from(s.end[v]);
        return vec![a, pos2(b.x, a.y), b];
    };
    let mut ins = p.inputs(i);
    ins.sort_by_key(|k| p.streams[*k].role != LineRole::Recycle);
    let index = ins.iter().position(|x| *x == j).unwrap();
    let mut b = port(p, i, v, false);
    if ins.len() > 1 {
        b.y += 36. * (index as f32 / (ins.len() - 1) as f32 - 0.5);
    }
    if b.x < a.x + 36. {
        let y = if s.role == LineRole::Recycle {
            p.units.iter().map(|u| u.pos[v][1]).fold(a.y, f32::min) - 88.
        } else {
            a.y.min(b.y) - 78.
        };
        return vec![
            a,
            a + vec2(16., 0.),
            pos2(a.x + 16., y),
            pos2(b.x - 16., y),
            b - vec2(16., 0.),
            b,
        ];
    }
    let x = s.bend[v]
        .unwrap_or((a.x + b.x) / 2.)
        .clamp(a.x + 12., b.x - 12.);
    vec![a, pos2(x, a.y), pos2(x, b.y), b]
}
pub fn flow(s: &Stream, v: f64) -> String {
    let i = s.rate_index();
    // Show mass-balance steps on the same time basis as the chosen flow.
    if i < MASS.len() {
        return s.total_flow(Data::default(), None, v);
    }
    let unit = VOLUME.iter().chain(MOLAR).nth(i - MASS.len());
    let mass_index = match unit.and_then(|(u, _)| u.rsplit_once('/')) {
        Some((_, "h" | "hr")) => 1,
        Some((_, "min")) => 2,
        Some((_, "day")) => 3,
        _ => 0,
    };
    quantity(MASS, mass_index, v)
}
pub fn component_flow(s: &Stream, data: Data, mix: Mix, k: usize, mass: f64) -> String {
    if s.rate_index() >= MASS.len() + VOLUME.len() && data.molar(mix) {
        let mut pure = [0.; N];
        pure[k] = 1.;
        s.total_flow(data, Some(pure), mass * mix[k])
    } else {
        flow(s, mass * mix[k])
    }
}
#[test]
fn dry_air_workbook_uses_molar_rates_and_preserves_small_component_masses() {
    let p = Project::air_example();
    let s = &p.streams[0];
    assert_eq!(
        component_flow(s, p.data, s.mix, 0, s.mass.unwrap()),
        "11.000 mol/h"
    );
    assert_eq!(
        component_flow(s, p.data, s.mix, 1, s.mass.unwrap()),
        "99.000 mol/h"
    );
    assert_eq!(flow(s, 0.00005), "0.1800 kg/h");
}
pub fn temperature(s: &Stream, v: f64) -> String {
    if s.kelvin {
        format!("{:.2} K", v + 273.15)
    } else if s.fahrenheit {
        format!("{:.2} °F", v * 1.8 + 32.)
    } else {
        format!("{v:.2} °C")
    }
}
pub fn diagram(p: &Project, r: &Solution, v: usize, labels: bool) -> Drawing {
    let mut d = Drawing::default();
    if v == 1 {
        let mut groups = std::collections::BTreeMap::new();
        for unit in &p.units {
            if !unit.block.trim().is_empty() {
                let area = groups.entry(&unit.block).or_insert(Rect::NOTHING);
                area.extend_with(unit.pos[v].into());
            }
        }
        for (name, bounds) in groups {
            let area = bounds.expand2(vec2(62., 78.));
            d.rect(area, CHROME, LINE);
            d.text(area.center_top() + vec2(0., 16.), name, 15., BLUE);
        }
    }
    for (j, s) in p.streams.iter().enumerate() {
        let path = route(p, j, v);
        let a = path[0];
        let b = *path.last().unwrap();
        let c = if s.to.is_none() {
            BLUE
        } else {
            match s.role {
                LineRole::Process => INK,
                LineRole::Recycle => TEAL,
                LineRole::Purge => AMBER,
                LineRole::Bypass => Color32::from_rgb(193, 166, 243),
            }
        };
        d.line(path.clone(), c, 1.8);
        if s.to.is_some() {
            d.area(vec![b, b + vec2(-9., -4.), b + vec2(-9., 4.)], c, c);
        }
        let two_products = p.units[s.from].kind.products() == 2;
        let near_source = two_products && (b.y - a.y).abs() < 80.;
        let mid = if path.len() == 6 {
            path[2].lerp(path[3], 0.5)
        } else if a.y == b.y && path.len() == 4 {
            a.lerp(b, 0.5)
        } else if two_products
            && !near_source
            && path.len() == 4
            && b.x - path[2].x >= path[1].x - a.x
        {
            path[2].lerp(b, 0.5)
        } else {
            a.lerp(path[1], 0.5)
        };
        let state = r.states.get(j).copied().unwrap_or_default();
        let title = if v == 2 {
            let k = s.pipe.units[1].min(METRES.len() - 1);
            let diameter = s.pipe.diameter / 1000. / METRES[k];
            let bore = format!("{diameter:.5}");
            format!(
                "{} / {} {}",
                s.tag,
                bore.trim_end_matches('0').trim_end_matches('.'),
                LENGTH_UNITS[k]
            )
        } else {
            s.tag.clone()
        };
        let height = if v == 2 && !s.valve.is_empty() {
            38.
        } else {
            14.
        };
        let title = if s.role == LineRole::Process {
            title
        } else {
            format!("{title} · {:?}", s.role)
        };
        // Short horizontal runs leave too little space between the elbow
        // and the outlet tag. Keep the readout beside the vertical leg.
        let beside = v == 0
            && two_products
            && !s.pin
            && path.len() == 4
            && (b.y - a.y).abs() >= 100.
            && (path[1].x - a.x).abs().max((b.x - path[2].x).abs()) < 120.;
        let label_anchor = if beside {
            path[1].lerp(path[2], 0.5) + vec2(70., 0.)
        } else {
            mid
        };
        let label_offset = if beside {
            vec2(0., -14.)
        } else if two_products && s.lower && v != 2 {
            vec2(0., 14.)
        } else if v == 2 && two_products && s.lower && !near_source {
            // Keep the lower branch label away from the upper port.
            vec2(0., 16.)
        } else {
            vec2(0., -height)
        };
        d.text(label_anchor + label_offset, title, 13., c);
        if v == 2 {
            d.instrumentation(s, mid);
            if s.pipe.rise != 0. {
                let k = s.pipe.units[3].min(METRES.len() - 1);
                d.text(
                    mid - vec2(0., height + 17.),
                    format!("Rise {:+.3} {}", s.pipe.rise / METRES[k], LENGTH_UNITS[k]),
                    12.,
                    BLUE,
                );
            }
        }
        if v == 0 && !r.failed() {
            let values = [
                state
                    .mass
                    .map(|x| s.phase_flow(p.data, state.mix, x, state.phase_density)),
                state.temp.map(|x| temperature(s, x)),
            ];
            if s.pin {
                let dir = if s.lower { 1. } else { -1. };
                let center = mid + vec2(0., dir * 78.);
                d.line(
                    vec![mid + vec2(0., dir * 24.), mid + vec2(0., dir * 40.)],
                    LINE,
                    1.,
                );
                d.rect(Rect::from_center_size(center, vec2(170., 76.)), PALE, BLUE);
                d.rect(
                    Rect::from_center_size(center - vec2(0., 27.), vec2(170., 22.)),
                    PALE,
                    BLUE,
                );
                d.text(
                    center - vec2(0., 27.),
                    format!("{}   /   Results", s.tag),
                    12.,
                    BLUE,
                );
                for (k, t) in ["Flow", "Temp"].iter().enumerate() {
                    d.text(
                        center + vec2(0., -3. + k as f32 * 23.),
                        format!("{t}     {}", values[k].as_deref().unwrap_or("-")),
                        14.,
                        INK,
                    );
                }
            } else if labels {
                for (k, t) in values.iter().enumerate() {
                    if let Some(t) = t {
                        let dy = if beside {
                            6. + 19. * k as f32
                        } else if two_products {
                            let sign = if s.lower { 1. } else { -1. };
                            sign * (33. + 19. * k as f32)
                        } else {
                            16. + 19. * k as f32
                        };
                        d.text(label_anchor + vec2(0., dy), t, 13., TEAL);
                    }
                }
            }
        }
    }
    for n in p.notes.iter().filter(|n| n.view == v) {
        let a = Pos2::from(n.pos);
        if n.leader {
            let end = a + vec2(-50., 45.);
            d.line(vec![a + vec2(0., 11.), end], BLUE, 1.2);
            d.area(
                vec![end, end + vec2(4., -8.), end + vec2(9., -2.)],
                BLUE,
                BLUE,
            );
        }
        d.text(a, &n.text, 15., BLUE);
    }
    for u in &p.units {
        let a = Pos2::from(u.pos[v]);
        d.equipment_symbol(u.kind, u.equipment.variant, a, v == 1, INK);
        let offset = if v == 1 {
            vec2(0., 37.)
        } else {
            match u.kind {
                Kind::Feed | Kind::Outlet => vec2(-6., 27.),
                Kind::Valve => vec2(0., 30.),
                Kind::Filter | Kind::HeatExchanger => vec2(0., 41.),
                Kind::Pump | Kind::Splitter => vec2(0., 45.),
                _ => vec2(0., 50.),
            }
        };
        d.text(a + offset, &u.tag, 15., INK);
    }
    d
}
impl Drawing {
    fn instrumentation(&mut self, s: &Stream, mid: Pos2) {
        let valve = mid + vec2(22., 0.);
        if !s.valve.is_empty() {
            for side in [-12., 12.] {
                self.area(
                    vec![valve, valve + vec2(side, -9.), valve + vec2(side, 9.)],
                    PALE,
                    INK,
                );
            }
            self.text(valve - vec2(0., 19.), &s.valve, 11., INK);
        }
        if s.instrument.is_empty() {
            return;
        }
        let center = mid + vec2(-24., 54.);
        self.line(vec![mid + vec2(-24., 0.), center], INK, 1.);
        let ring = (0..36)
            .map(|i| {
                let a = std::f32::consts::TAU * i as f32 / 36.;
                center + vec2(a.cos(), a.sin()) * 22.
            })
            .collect();
        self.area(ring, PALE, INK);
        if let Some((code, number)) = s.instrument.split_once('-') {
            self.text(center - vec2(0., 7.), code, 11., INK);
            self.text(center + vec2(0., 7.), number, 11., INK);
        } else {
            self.text(center, &s.instrument, 10., INK);
        }
        if s.signal && !s.valve.is_empty() {
            for i in 0..3 {
                let a = center + vec2(22. + i as f32 * 8., 0.);
                self.line(vec![a, a + vec2(5., 0.)], BLUE, 1.4);
            }
            for i in 0..5 {
                let a = valve + vec2(0., 54. - i as f32 * 7.);
                self.line(vec![a, a - vec2(0., 4.)], BLUE, 1.4);
            }
            self.line(vec![valve, valve + vec2(0., 18.)], INK, 1.);
        }
    }
}

// Snap the actual port pair. Mixer inlets can be offset from the symbol centre.
pub fn level(p: &mut Project, i: usize, v: usize, tolerance: f32) {
    let mut best = None;
    for (j, s) in p.streams.iter().enumerate() {
        if s.to.is_none() || (s.from != i && s.to != Some(i)) {
            continue;
        }
        let points = route(p, j, v);
        let dy = points.last().unwrap().y - points[0].y;
        if dy.abs() <= tolerance && best.is_none_or(|d: f32| dy.abs() < d.abs()) {
            best = Some(if s.from == i { dy } else { -dy });
        }
    }
    if let Some(dy) = best {
        p.units[i].pos[v][1] += dy;
    }
}
#[test]
fn column_labels_clear_product_lines() {
    let p = Project::column_example();
    let drawing = diagram(&p, &solve(&p), 0, true);
    for mark in drawing.0 {
        if let Mark::Label(pos, text, ..) = mark {
            if text.ends_with("kg/s") && pos.x > 400. {
                assert!((pos.y - 240.).abs() > 50.);
            }
        }
    }
}
#[test]
fn snaps_nearby_ports_only() {
    let mut p = Project::example();
    p.units[3].pos[2][1] += 8.;
    level(&mut p, 3, 2, 12.);
    assert_eq!(p.units[3].pos[2][1], 250.);
    p.units[3].pos[2][1] += 35.;
    level(&mut p, 3, 2, 12.);
    assert_eq!(p.units[3].pos[2][1], 285.);
    assert_eq!(p.streams[2].pipe.rise, 0.);
}

#[test]
fn linked_views_keep_routes() {
    let mut p = Project::pump_example();
    p.units[0].pos[1][1] = 123.;
    p.units[1].pos[1][1] = 123.;
    p.streams[0].bend[1] = Some(206.);
    sync_geometry(&mut p, 1);
    for v in 0..3 {
        assert_eq!(route(&p, 0, v), route(&p, 0, 1));
        assert!(route(&p, 0, v).iter().all(|xy| xy.y == 123.));
    }
    assert_eq!(p.streams[0].pipe.rise, 0.);
    assert_eq!(p.streams[1].pipe.rise, 4.);
}
