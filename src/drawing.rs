use eframe::egui::*;
use flowsim::*;
pub const INK: Color32 = Color32::from_rgb(34, 55, 78);
pub const BLUE: Color32 = Color32::from_rgb(16, 93, 164);
pub const TEAL: Color32 = Color32::from_rgb(0, 119, 114);
pub const RED: Color32 = Color32::from_rgb(180, 48, 33);
pub const PALE: Color32 = Color32::from_rgb(232, 241, 249);
pub const LINE: Color32 = Color32::from_rgb(180, 196, 210);
pub const VIEWS: [&str; 3] = ["PFD", "BFD", "P&ID"];
pub enum Mark {
    Line(Vec<Pos2>, Color32, f32),
    Area(Vec<Pos2>, Color32, Color32),
    Label(Pos2, String, f32, Color32),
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
        self.0.push(Mark::Label(p, t.into(), size, c));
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
                        Stroke::new(1.4 * z, *c),
                    ));
                }
                Mark::Label(p, t, size, c) => {
                    painter.text(
                        map(p),
                        Align2::CENTER_CENTER,
                        t,
                        FontId::proportional(size * z),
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
                Mark::Label(p, t, size, _) => {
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
            self.text(p, format!("{k:?}"), 14., c);
            return;
        }
        match k {
            Kind::Feed | Kind::Outlet => {
                let f = if k == Kind::Feed {
                    Color32::from_rgb(215, 242, 236)
                } else {
                    PALE
                };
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
            Kind::Tank => {
                self.line(vec![at(-42., 0.), at(42., 0.)], c, 2.);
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
                self.rect(
                    Rect::from_min_max(at(-22., -3.), at(22., 23.)),
                    Color32::from_rgb(167, 208, 231),
                    PALE,
                );
                self.line(vec![at(-24., -3.), at(24., -3.)], BLUE, 1.);
            }
            Kind::Heater => {
                self.line(vec![at(-42., 0.), at(42., 0.)], c, 2.);
                self.area(
                    (0..32)
                        .map(|i| {
                            let a = i as f32 * std::f32::consts::TAU / 32.;
                            at(30. * a.cos(), 30. * a.sin())
                        })
                        .collect(),
                    Color32::from_rgb(255, 242, 213),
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
pub fn port(p: &Project, i: usize, v: usize, out: bool) -> Pos2 {
    Pos2::from(p.units[i].pos[v]) + vec2(if out { 42. } else { -42. }, 0.)
}
pub fn route(p: &Project, j: usize, v: usize) -> Vec<Pos2> {
    let s = &p.streams[j];
    let a = port(p, s.from, v, true);
    let Some(i) = s.to else {
        let b = Pos2::from(s.end[v]);
        return vec![a, pos2(b.x, a.y), b];
    };
    let ins = p.inputs(i);
    let index = ins.iter().position(|x| *x == j).unwrap();
    let mut b = port(p, i, v, false);
    if ins.len() > 1 {
        b.y += 36. * (index as f32 / (ins.len() - 1) as f32 - 0.5);
    }
    if b.x < a.x + 36. {
        let y = a.y.min(b.y) - 78.;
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
    if s.hourly {
        format!("{:.2} kg/h", v * 3600.)
    } else {
        format!("{v:.3} kg/s")
    }
}
pub fn temperature(s: &Stream, v: f64) -> String {
    if s.fahrenheit {
        format!("{:.2} °F", v * 1.8 + 32.)
    } else {
        format!("{v:.2} °C")
    }
}
pub fn diagram(p: &Project, r: &Solution, v: usize, labels: bool) -> Drawing {
    let mut d = Drawing::default();
    for (j, s) in p.streams.iter().enumerate() {
        let path = route(p, j, v);
        let a = path[0];
        let b = *path.last().unwrap();
        let c = if s.to.is_some() { INK } else { BLUE };
        d.line(path.clone(), c, 1.8);
        if s.to.is_some() {
            d.area(vec![b, b + vec2(-9., -4.), b + vec2(-9., 4.)], c, c);
        }
        let mid = if a.y == b.y && path.len() == 4 {
            a.lerp(b, 0.5)
        } else {
            a.lerp(path[1], 0.5)
        };
        let state = r.states.get(j).copied().unwrap_or_default();
        let title = if v == 2 {
            format!("{}  /  {} mm", s.tag, s.pipe.diameter)
        } else {
            s.tag.clone()
        };
        d.text(mid - vec2(0., 14.), title, 13., INK);
        if v != 1 && !r.failed() {
            let values = [
                state.mass.map(|x| flow(s, x)),
                state.temp.map(|x| temperature(s, x)),
            ];
            if s.pin {
                let center = mid - vec2(0., 78.);
                d.line(vec![mid - vec2(0., 24.), mid - vec2(0., 40.)], LINE, 1.);
                d.rect(
                    Rect::from_center_size(center, vec2(170., 76.)),
                    Color32::WHITE,
                    BLUE,
                );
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
                        d.text(mid + vec2(0., 16. + 19. * k as f32), t, 13., TEAL);
                    }
                }
            }
        }
    }
    for u in &p.units {
        let a = Pos2::from(u.pos[v]);
        d.symbol(
            u.kind,
            a,
            v == 1,
            if u.kind == Kind::Feed { TEAL } else { INK },
        );
        d.text(a + vec2(0., 54.), &u.tag, 15., INK);
    }
    d
}
