//! Equipment drawing variants and steady-state design relationships.
use super::*;

macro_rules! variants {
    ($($kind:ident => { $($item:ident : $name:literal),+ $(,)? }),+ $(,)?) => {
        #[derive(Debug, Default, Clone, Copy, PartialEq, Serialize, Deserialize)]
        pub enum Variant {
            #[default]
            Standard,
            $($($item,)+)+
        }
        impl Variant {
            pub fn choices(kind: Kind) -> &'static [Self] {
                match kind {
                    $(Kind::$kind => &[$(Self::$item,)+],)+
                    _ => &[],
                }
            }

            pub fn label(self, kind: Kind) -> String {
                match self {
                    Self::Standard => kind.label(),
                    $($(Self::$item => $name.to_owned(),)+)+
                }
            }
        }
    }
}

variants! {
    Valve => {
        Gate: "Gate valve", Globe: "Globe valve", Ball: "Ball valve",
        Butterfly: "Butterfly valve", Plug: "Plug valve", Needle: "Needle valve",
        Diaphragm: "Diaphragm valve", Check: "Check valve", Flanged: "Flanged valve",
        Pneumatic: "Pneumatic control valve", Motor: "Motorised valve", Solenoid: "Solenoid valve",
        Handwheel: "Handwheel valve", Gear: "Gear-operated valve",
    },
    Reactor => {
        Cstr: "CSTR", Pfr: "Plug flow reactor", Equilibrium: "Equilibrium reactor",
    },
    Compressor => {
        Turbo: "Centrifugal compressor", AxialCompressor: "Axial compressor",
        PistonCompressor: "Reciprocating compressor", ScrewCompressor: "Screw compressor",
        Fan: "Axial fan", RadialFan: "Radial fan", Blower: "Gas blower", Turbine: "Gas turbine expander",
    },
    Pump => {
        Centrifugal: "Centrifugal pump", Inline: "In-line pump", Positive: "Positive displacement pump",
        Rotary: "Rotary pump", GearPump: "Gear pump", Screw: "Screw pump",
        DiaphragmPump: "Diaphragm pump", Piston: "Piston pump", Peristaltic: "Peristaltic pump",
        MotorPump: "Motor-driven pump", LiquidRing: "Liquid ring pump",
    },
    Tank => {
        Horizontal: "Horizontal drum", Vertical: "Vertical vessel", Open: "Open tank",
        Covered: "Covered tank", Dome: "Dome roof tank", Cone: "Cone roof tank",
        Floating: "Floating roof tank", DoubleWall: "Double-wall tank",
        Jacketed: "Jacketed vessel", Agitated: "Agitated vessel", Coil: "Coil vessel",
    },
    Column => {
        Tray: "Tray column", Sieve: "Sieve tray column", BubbleCap: "Bubble cap column",
        Packed: "Packed column", Structured: "Structured packing",
    },
    HeatExchanger => {
        Shell: "Shell and tube", UTube: "U-tube exchanger", Plate: "Plate exchanger",
        PlateFin: "Plate-fin exchanger", AirCooled: "Air-cooled exchanger", CoilExchanger: "Coil exchanger",
        Heater: "Electric heater", DoublePipe: "Double-pipe exchanger",
    },
    Filter => { Strainer: "Y-strainer", Basket: "Basket strainer" },
    Mixer => { Static: "Static mixer" },
    Splitter => { Tee: "Flow divider" }
}

#[derive(Default, Clone, Copy, PartialEq, Serialize, Deserialize, Debug)]
pub enum Characteristic {
    #[default]
    Linear,
    EqualPercentage,
    QuickOpening,
}

#[derive(Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Equipment {
    pub variant: Variant,
    pub reaction: Reaction,
    pub gas_ratio: f64,
    pub gas_confirmed: bool,
    pub use_kv: bool,
    pub kv: f64,
    pub opening: f64,
    pub characteristic: Characteristic,
    pub cracking_kpa: f64,
    pub use_curve: bool,
    pub shutoff_head: f64,
    pub runout_flow: f64,
    pub speed: f64,
    pub diameter: f64,
    pub length: f64,
    pub stage_pitch: f64,
}

impl Default for Equipment {
    fn default() -> Self {
        Self {
            variant: Variant::Standard,
            reaction: Reaction::default(),
            gas_ratio: 1.1,
            gas_confirmed: false,
            use_kv: false,
            kv: 20.0,
            opening: 100.0,
            characteristic: Characteristic::Linear,
            cracking_kpa: 0.0,
            use_curve: false,
            shutoff_head: 15.0,
            runout_flow: 20.0,
            speed: 100.0,
            diameter: 1.5,
            length: 2.0,
            stage_pitch: 0.5,
        }
    }
}

impl Equipment {
    pub fn vessel_volume(&self) -> f64 {
        std::f64::consts::PI * self.diameter.powi(2) * self.length / 4.
    }

    pub fn effective_kv(&self) -> f64 {
        let x = self.opening / 100.0;
        let fraction = match self.characteristic {
            Characteristic::Linear => x,
            Characteristic::EqualPercentage => 50_f64.powf(x - 1.0),
            Characteristic::QuickOpening => x.sqrt(),
        };
        self.kv * fraction
    }

    // At nominal speed H = H0 (1 − (Q / Q0)²). Scale the curve by the
    // affinity laws H' = s² H(Q / s), with s the relative shaft speed.
    pub fn head(&self, flow_m3h: f64) -> f64 {
        self.shutoff_head * ((self.speed / 100.).powi(2) - (flow_m3h / self.runout_flow).powi(2))
    }
}
