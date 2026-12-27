//! Vector geometry shared by the library, cursor, canvas and PDF exporter.
use super::*;
use Variant::*;

impl Drawing {
    pub fn equipment_symbol(&mut self, kind: Kind, v: Variant, p: Pos2, bfd: bool, c: Color32) {
        if bfd || v == Standard || !Variant::choices(kind).contains(&v) {
            self.symbol(kind, p, bfd, c);
            return;
        }
        let at = |x, y| p + vec2(x, y);
        let mut pen = Pen {
            drawing: self,
            origin: p,
            colour: c,
        };
        if kind != Kind::Splitter && kind != Kind::Column {
            pen.path(&[(-42., 0.), (42., 0.)]);
        }
        match kind {
            Kind::Valve => pen.valve(v),
            Kind::Pump => pen.pump(v),
            Kind::Reactor => match v {
                Pfr => {
                    pen.box_at(0., 0., 66., 30.);
                    for y in [-8., 0., 8.] {
                        pen.path(&[(-29., y), (29., y)]);
                    }
                    for x in [-29., 29.] {
                        pen.path(&[(x, -15.), (x, 15.)]);
                    }
                }
                Cstr => {
                    pen.box_at(0., 0., 44., 48.);
                    pen.path(&[(0., -27.), (0., 12.)]);
                    pen.box_at(0., -30., 12., 8.);
                    pen.path(&[(-14., 7.), (14., 16.), (14., 7.), (-14., 16.), (-14., 7.)]);
                }
                _ => {
                    pen.oval(0., 0., 24., 27., Color32::WHITE);
                    pen.path(&[(-14., -5.), (14., -5.), (8., -11.)]);
                    pen.path(&[(14., 5.), (-14., 5.), (-8., 11.)]);
                }
            },
            Kind::Compressor => match v {
                Turbine => pen.polygon(&[(-27., -14.), (27., -27.), (27., 27.), (-27., 14.)]),
                Turbo | AxialCompressor => {
                    pen.polygon(&[(-27., -27.), (27., -14.), (27., 14.), (-27., 27.)]);
                    if v == Turbo {
                        pen.path(&[(-16., -12.), (14., 0.), (-16., 12.)]);
                    } else {
                        for x in [-12., 0., 12.] {
                            pen.path(&[(x, -15.), (x, 15.)]);
                        }
                    }
                }
                _ => {
                    pen.oval(0., 0., 26., 26., Color32::WHITE);
                    match v {
                        Fan => {
                            for s in [-1., 1.] {
                                pen.polygon(&[(0., 0.), (-9., 20. * s), (9., 20. * s)]);
                            }
                        }
                        RadialFan => pen.polygon(&[(-12., -20.), (22., 0.), (-12., 20.)]),
                        PistonCompressor => {
                            pen.box_at(0., 0., 32., 20.);
                            pen.path(&[(-5., -10.), (-5., 10.)]);
                            pen.path(&[(-5., 0.), (16., 0.)]);
                        }
                        ScrewCompressor => {
                            for y in [-8., 4.] {
                                pen.path(&[(-14., y + 8.), (0., y - 4.), (14., y + 8.)]);
                            }
                        }
                        _ => {
                            pen.oval(0., 0., 10., 10., Color32::WHITE);
                            pen.path(&[(0., -26.), (30., -26.), (30., -14.), (22., -14.)]);
                        }
                    }
                }
            },
            Kind::Tank => pen.tank(v),
            Kind::Column => pen.column(v),
            Kind::HeatExchanger => pen.exchanger(v),
            Kind::Mixer => {
                pen.box_at(0., 0., 54., 32.);
                for x in [-26., -8., 10.] {
                    pen.path(&[(x, -15.), (x + 16., 15.)]);
                    pen.path(&[(x, 15.), (x + 16., -15.)]);
                }
            }
            Kind::Splitter => {
                pen.path(&[(-42., 0.), (0., 0.)]);
                pen.path(&[(42., -18.), (0., -18.), (0., 18.), (42., 18.)]);
                pen.oval(0., 0., 4., 4., c);
            }
            Kind::Filter if v == Strainer => {
                pen.polygon(&[(-25., 0.), (-12., 0.), (17., 27.), (10., 34.)]);
                pen.path(&[(7., 36.), (20., 24.)]);
                for x in [-12., -5., 2., 9.] {
                    pen.path(&[(x, x + 23.), (x + 4., x + 19.)]);
                }
            }
            Kind::Filter => {
                pen.polygon(&[(-17., -12.), (17., -12.), (11., 24.), (-11., 24.)]);
                pen.path(&[(-23., -15.), (23., -15.)]);
                for y in [-4., 3., 10., 17.] {
                    pen.path(&[(-10., y), (10., y)]);
                }
            }
            _ => self.symbol(kind, at(0., 0.), false, c),
        }
    }
}

struct Pen<'a> {
    drawing: &'a mut Drawing,
    origin: Pos2,
    colour: Color32,
}
impl Pen<'_> {
    fn points(&self, xy: &[(f32, f32)]) -> Vec<Pos2> {
        xy.iter().map(|&(x, y)| self.origin + vec2(x, y)).collect()
    }
    fn path(&mut self, xy: &[(f32, f32)]) {
        self.drawing.line(self.points(xy), self.colour, 1.7);
    }
    fn polygon(&mut self, xy: &[(f32, f32)]) {
        self.drawing
            .area(self.points(xy), Color32::WHITE, self.colour);
    }
    fn box_at(&mut self, x: f32, y: f32, w: f32, h: f32) {
        self.drawing.rect(
            Rect::from_center_size(self.origin + vec2(x, y), vec2(w, h)),
            Color32::WHITE,
            self.colour,
        );
    }
    fn oval(&mut self, x: f32, y: f32, w: f32, h: f32, fill: Color32) {
        let points = (0..32)
            .map(|i| {
                let angle = std::f32::consts::TAU * i as f32 / 32.;
                self.origin + vec2(x + w * angle.cos(), y + h * angle.sin())
            })
            .collect();
        self.drawing.area(points, fill, self.colour);
    }
    fn valve(&mut self, v: Variant) {
        if v == Check {
            self.polygon(&[(-18., -15.), (-18., 15.), (16., 0.)]);
            self.path(&[(16., -16.), (16., 16.)]);
            return;
        }
        for x in [-23., 23.] {
            let points = self.points(&[(x, -15.), (x, 15.), (0., 0.)]);
            self.drawing.area(
                points,
                if v == Needle && x < 0. {
                    self.colour
                } else {
                    Color32::WHITE
                },
                self.colour,
            );
        }
        match v {
            Gate => self.path(&[(0., -16.), (0., 16.)]),
            Globe => self.oval(0., 0., 6., 6., self.colour),
            Ball => self.oval(0., 0., 11., 11., Color32::WHITE),
            Plug => {
                self.oval(0., 0., 11., 11., Color32::WHITE);
                self.path(&[(-8., -8.), (8., 8.)]);
                self.path(&[(-8., 8.), (8., -8.)]);
            }
            Butterfly => {
                self.path(&[(-9., -16.), (9., 16.)]);
                self.oval(0., 0., 4., 4., self.colour);
            }
            Flanged => {
                for x in [-28., 28.] {
                    self.path(&[(x, -15.), (x, 15.)]);
                }
            }
            Diaphragm => {
                self.oval(0., -16., 22., 10., Color32::WHITE);
                self.path(&[(-22., -16.), (22., -16.)]);
            }
            _ => {
                self.path(&[(0., 0.), (0., -26.)]);
                match v {
                    Motor => {
                        self.box_at(0., -28., 20., 16.);
                        self.path(&[(-6., -23.), (-6., -33.), (0., -27.), (6., -33.), (6., -23.)]);
                    }
                    Solenoid => {
                        self.box_at(0., -28., 18., 14.);
                        self.path(&[(-8., -22.), (8., -34.)]);
                    }
                    Pneumatic => {
                        self.oval(0., -26., 16., 9., Color32::WHITE);
                        self.path(&[(-16., -26.), (16., -26.)]);
                    }
                    Handwheel => self.oval(0., -27., 15., 4., Color32::WHITE),
                    Gear => self.path(&[(0., -26.), (14., -26.), (14., -19.)]),
                    _ => self.path(&[(-9., -19.), (0., -30.), (9., -19.)]),
                }
            }
        }
    }
    fn pump(&mut self, v: Variant) {
        if matches!(v, Centrifugal | MotorPump | Positive) {
            self.polygon(&[(-27., 32.), (0., 0.), (27., 32.)]);
        }
        self.oval(0., 0., 25., 25., Color32::WHITE);
        match v {
            Centrifugal => {
                self.oval(-4., 0., 14., 14., Color32::WHITE);
                self.path(&[(5., -13.), (23., 0.), (5., 13.)]);
            }
            Inline => self.polygon(&[(-13., -18.), (21., 0.), (-13., 18.)]),
            Positive => {
                self.path(&[(-16., -16.), (16., 16.)]);
                self.path(&[(-16., 16.), (16., -16.)]);
            }
            GearPump | Rotary => {
                for x in [-10., 10.] {
                    self.oval(x, 0., 10., 10., Color32::WHITE);
                    if v == GearPump {
                        self.path(&[(x - 7., 0.), (x + 7., 0.)]);
                        self.path(&[(x, -7.), (x, 7.)]);
                    }
                }
            }
            Screw => {
                for y in [-4., 8.] {
                    self.path(&[(-17., y + 7.), (0., y - 7.), (17., y + 7.)]);
                }
            }
            DiaphragmPump => {
                self.polygon(&[(0., -24.), (24., 0.), (0., 24.), (-24., 0.)]);
                self.path(&[(0., -24.), (7., 0.), (0., 24.)]);
            }
            Piston => {
                self.path(&[(-16., 0.), (16., 0.)]);
                for x in [-16., 16.] {
                    self.path(&[(x, -14.), (x, 14.)]);
                }
            }
            Peristaltic => {
                for (x, y) in [(0., -12.), (-11., 7.), (11., 7.)] {
                    self.oval(x, y, 6., 6., PALE);
                }
            }
            MotorPump => self.path(&[(-13., 13.), (-13., -13.), (0., 0.), (13., -13.), (13., 13.)]),
            LiquidRing => self.oval(0., -6., 16., 16., Color32::WHITE),
            _ => {}
        }
    }
    fn tank(&mut self, v: Variant) {
        if v == Horizontal {
            self.oval(0., 0., 36., 18., Color32::WHITE);
            for x in [-20., 20.] {
                self.path(&[(x, 15.), (x, 25.)]);
            }
            return;
        }
        if matches!(v, Vertical | Jacketed | Agitated | Coil) {
            self.drawing
                .symbol(Kind::Tank, self.origin, false, self.colour);
            match v {
                Jacketed => {
                    for x in [-25., 25.] {
                        self.path(&[(x, -19.), (x * 1.25, -19.), (x * 1.25, 19.), (x, 19.)]);
                    }
                }
                Agitated => {
                    self.path(&[(0., -35.), (0., 16.)]);
                    self.path(&[(-16., 16.), (16., 16.)]);
                    self.box_at(0., -31., 16., 10.);
                }
                Coil => self.path(&[
                    (-25., -14.),
                    (15., -14.),
                    (15., -4.),
                    (-15., -4.),
                    (-15., 6.),
                    (15., 6.),
                    (15., 16.),
                    (-25., 16.),
                ]),
                _ => (),
            }
            return;
        }
        if v == DoubleWall {
            self.box_at(0., 0., 64., 60.);
        }
        if v == Dome {
            self.oval(0., -22., 27., 13., Color32::WHITE);
        }
        if v == Cone {
            self.polygon(&[(-27., -23.), (0., -36.), (27., -23.)]);
        }
        self.box_at(0., 0., 54., 46.);
        if v == Open {
            self.drawing.line(
                self.points(&[(-26., -23.), (26., -23.)]),
                Color32::WHITE,
                3.,
            );
        }
        if v == Floating {
            self.box_at(0., -10., 50., 6.);
        }
    }
    fn column(&mut self, v: Variant) {
        self.path(&[(-42., 0.), (0., 0.)]);
        for y in [-18., 18.] {
            self.path(&[(0., y), (42., y)]);
        }
        self.oval(0., 0., 20., 37., Color32::WHITE);
        self.box_at(0., 0., 40., 51.);
        if matches!(v, Packed | Structured) {
            for y in [-24., 0.] {
                self.path(&[(-19., y), (19., y + 24.)]);
                self.path(&[(19., y), (-19., y + 24.)]);
                if v == Structured {
                    self.path(&[
                        (-19., y + 12.),
                        (0., y + 24.),
                        (19., y + 12.),
                        (0., y),
                        (-19., y + 12.),
                    ]);
                }
            }
        } else {
            for i in 0..4 {
                let y = -18. + 12. * i as f32;
                let side = if i % 2 == 0 { 1. } else { -1. };
                if v == Sieve {
                    for x in [-17., -8., 1., 10.] {
                        self.path(&[(x, y), (x + 6., y)]);
                    }
                } else {
                    self.path(&[(-20. * side, y), (13. * side, y), (13. * side, y + 6.)]);
                    if v == BubbleCap {
                        for x in [-7., 5.] {
                            self.path(&[
                                (x - 3., y),
                                (x - 3., y - 4.),
                                (x + 3., y - 4.),
                                (x + 3., y),
                            ]);
                        }
                    }
                }
            }
        }
    }
    fn exchanger(&mut self, v: Variant) {
        self.box_at(0., 0., 64., 36.);
        match v {
            Shell | UTube => {
                for y in [-10., 0., 10.] {
                    self.path(&[(-23., y), (23., y)]);
                }
                self.path(&[(-23., -18.), (-23., 18.)]);
                if v == UTube {
                    self.path(&[(23., -10.), (27., -5.), (27., 5.), (23., 10.)]);
                } else {
                    self.path(&[(23., -18.), (23., 18.)]);
                }
            }
            Plate | PlateFin => {
                for x in [-24., -16., -8., 0., 8., 16., 24.] {
                    self.path(&[(x - 4., 16.), (x + 4., -16.)]);
                }
                if v == PlateFin {
                    for y in [-8., 0., 8.] {
                        self.path(&[(-30., y), (30., y)]);
                    }
                }
            }
            AirCooled => {
                self.oval(0., 0., 15., 15., Color32::WHITE);
                for (x, y) in [(0., -14.), (12., 7.), (-12., 7.)] {
                    self.polygon(&[(0., 0.), (x, y), (x * 0.7 - y * 0.4, y * 0.7 + x * 0.4)]);
                }
            }
            DoublePipe => self.box_at(0., 0., 64., 16.),
            Heater => self.path(&[
                (-32., 0.),
                (-21., -12.),
                (-7., 12.),
                (7., -12.),
                (21., 12.),
                (32., 0.),
            ]),
            CoilExchanger => {
                for x in [-20., 0., 20.] {
                    self.oval(x, 0., 10., 12., Color32::WHITE);
                }
            }
            _ => (),
        }
    }
}

#[test]
fn all_variants_have_persisted_vector_symbols() {
    for kind in [
        Kind::Valve,
        Kind::Pump,
        Kind::Compressor,
        Kind::Reactor,
        Kind::Tank,
        Kind::Column,
        Kind::HeatExchanger,
        Kind::Filter,
        Kind::Mixer,
        Kind::Splitter,
    ] {
        for &v in Variant::choices(kind) {
            let mut d = Drawing::default();
            d.equipment_symbol(kind, v, Pos2::ZERO, false, INK);
            assert!(d.0.len() >= 2);
            assert_eq!(
                serde_json::from_str::<Variant>(&serde_json::to_string(&v).unwrap()).unwrap(),
                v
            );
        }
    }
}
