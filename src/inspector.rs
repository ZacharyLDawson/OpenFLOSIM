use super::*;

fn pipe(ui: &mut Ui, p: &mut Pipe) {
    heading(ui, "Pipe geometry");
    let units = LENGTH_UNITS;
    let metres = METRES;
    for (i, (label, x, base, min)) in [
        ("Length", &mut p.length, 1., 0.),
        ("Bore", &mut p.diameter, 0.001, 0.01),
        ("Roughness", &mut p.roughness, 0.001, 0.),
        ("Elevation", &mut p.rise, 1., -1e6),
    ]
    .into_iter()
    .enumerate()
    {
        ui.horizontal(|ui| {
            ui.add_sized([80., 22.], Label::new(label));
            let choice = &mut p.units[i];
            let index = (*choice).min(units.len() - 1);
            let factor = base / metres[index];
            let mut displayed = *x * factor;
            if ui
                .add_sized(
                    [80., 22.],
                    DragValue::new(&mut displayed)
                        .speed(0.002)
                        .range(min * factor..=1e6 * factor)
                        .max_decimals(8),
                )
                .changed()
            {
                *x = displayed / factor;
            }
            ComboBox::from_id_salt(label)
                .width(48.)
                .selected_text(units[index])
                .show_ui(ui, |ui| {
                    for (k, unit) in units.iter().enumerate() {
                        ui.selectable_value(choice, k, *unit);
                    }
                });
        });
    }
    ui.weak(
        "Positive elevation is uphill. Physical dimensions are independent of canvas position.",
    );
}
fn selector(ui: &mut Ui, units: Scales, index: &mut usize) {
    ComboBox::from_id_salt(units[0].0)
        .width(99.)
        .selected_text(scale(units, *index).0)
        .show_ui(ui, |ui| {
            for (i, (unit, _)) in units.iter().enumerate() {
                ui.selectable_value(index, i, *unit);
            }
        });
}
fn number(ui: &mut Ui, x: &mut f64, f: f64, min: f64, max: f64) {
    let mut value = *x * f;
    let speed = if value == 0. {
        0.01 * f
    } else {
        (value.abs() * 0.003).max(1e-7)
    };
    if ui
        .add_sized(
            [112., 24.],
            DragValue::new(&mut value)
                .speed(speed)
                .range(min * f..=max * f)
                .max_decimals(10),
        )
        .changed()
    {
        *x = value / f;
    }
}
fn measure(ui: &mut Ui, x: &mut f64, units: Scales, index: &mut usize, min: f64, max: f64) {
    ui.horizontal(|ui| {
        number(ui, x, scale(units, *index).1, min, max);
        selector(ui, units, index);
    });
}
fn flow_field(ui: &mut Ui, s: &mut Stream, state: State, data: Data, feed: bool) {
    let mix = if feed { Some(s.mix) } else { state.mix };
    let mut fixed = s.mass.is_some();
    ui.horizontal(|ui| {
        ui.strong("Flow");
        if ui.checkbox(&mut fixed, "Specified").changed() {
            s.mass = fixed.then_some(state.mass.unwrap_or(1.));
        }
    });
    let i = s.rate_index();
    let (label, f) = s.phase_rate(i, data, mix, state.phase_density);
    ui.horizontal(|ui| {
        if let Some(m) = &mut s.mass {
            number(ui, m, f, 0., 1e9);
        } else if let Some(m) = state.mass {
            ui.colored_label(TEAL, format!("{:.6}", m * f));
        } else {
            ui.weak("Unknown");
        }
        ComboBox::from_id_salt("rate")
            .width(106.)
            .selected_text(label)
            .show_ui(ui, |ui| {
                let mut k = 0;
                for (name, units) in [("Mass", MASS), ("Volume", VOLUME), ("Amount", MOLAR)] {
                    ui.strong(name);
                    for (unit, _) in units {
                        if ui
                            .add_enabled(
                                k < MASS.len()
                                    || mix.is_some_and(|w| {
                                        if k < MASS.len() + VOLUME.len() {
                                            state.phase_density.is_some()
                                                || s.available_density(data, w).is_some()
                                        } else {
                                            data.molar(w)
                                        }
                                    }),
                                Button::selectable(k == i, *unit),
                            )
                            .clicked()
                        {
                            s.flow_unit = Some(k);
                            s.hourly = k == 1;
                        }
                        k += 1;
                    }
                }
            });
    });
    if mix.is_none() {
        ui.weak("Run for volume and molar units. Showing mass flow until composition is known.");
    } else if state.phase_density.is_some() {
        ui.weak("Volume uses the calculated density at this phase condition.");
    } else if mix.is_some_and(|w| s.available_density(data, w).is_none()) {
        ui.weak("Volume units need density. Enter it under Components → Project.");
    } else if i >= MASS.len() {
        ui.weak("Converted using stream composition and available property data.");
    }
}
fn equipment_options(ui: &mut Ui, u: &mut Unit, expanded: bool, mass_only: bool) {
    let e = &mut u.equipment;
    let kind = u.kind;
    if kind == Kind::Reactor {
        if !mass_only {
            ui.weak("Switch on Mass balance only for this reactor.");
        }
        ui.label("Reactor model");
        let label = |v: Variant| {
            if v == Variant::Standard {
                "Fixed conversion".to_owned()
            } else {
                v.label(kind)
            }
        };
        ComboBox::from_id_salt("reaction_model")
            .selected_text(label(e.variant))
            .width(ui.available_width())
            .show_ui(ui, |ui| {
                for v in
                    std::iter::once(Variant::Standard).chain(Variant::choices(kind).iter().copied())
                {
                    ui.selectable_value(&mut e.variant, v, label(v));
                }
            });
        return;
    }
    if expanded && !Variant::choices(kind).is_empty() {
        ui.label(if kind == Kind::Compressor {
            "Gas machine"
        } else {
            "Drawing symbol"
        });
        ComboBox::from_id_salt("pid_symbol")
            .selected_text(e.variant.label(kind))
            .width(ui.available_width())
            .show_ui(ui, |ui| {
                for variant in
                    std::iter::once(Variant::Standard).chain(Variant::choices(kind).iter().copied())
                {
                    ui.selectable_value(&mut e.variant, variant, variant.label(kind));
                }
            });
    }
    if !expanded && e.variant != Variant::Standard {
        ui.label(e.variant.label(kind));
    }
    match kind {
        Kind::Compressor => {
            if mass_only {
                ui.weak("Switch off Mass balance only for pressure, temperature and shaft work.");
            } else {
                ui.label("Ideal gas • adiabatic");
                ui.weak("Feed → machine → outlet. Use mass or molar flow. Pipe losses excluded.");
                ui.label(if e.variant == Variant::Turbine {
                    "Expansion ratio (in / out)"
                } else {
                    "Pressure ratio (out / in)"
                });
                ui.add(
                    DragValue::new(&mut e.gas_ratio)
                        .speed(0.005)
                        .range(1.0..=100.),
                );
                ui.label("Isentropic efficiency");
                ui.add(Slider::new(&mut u.spec.efficiency, 0.01..=1.));
                ui.checkbox(&mut e.gas_confirmed, "I supplied gas-phase Cp");
                ui.weak("Use gas heat capacities over the operating range. Liquid data will give incorrect results.");
            }
        }
        Kind::Valve if !mass_only && (expanded || e.use_kv) => {
            ui.checkbox(&mut e.use_kv, "Use liquid Kv");
            if e.use_kv {
                ui.add(
                    DragValue::new(&mut e.kv)
                        .range(0.001..=1e6)
                        .speed(0.1)
                        .prefix("Full-open Kv  "),
                );
                ui.add(
                    Slider::new(&mut e.opening, 0.1..=100.)
                        .suffix(" %")
                        .text("Opening"),
                );
                ComboBox::from_id_salt("trim")
                    .selected_text(match e.characteristic {
                        Characteristic::Linear => "Linear",
                        Characteristic::EqualPercentage => "Equal percentage",
                        Characteristic::QuickOpening => "Quick opening",
                    })
                    .show_ui(ui, |ui| {
                        ui.selectable_value(
                            &mut e.characteristic,
                            Characteristic::Linear,
                            "Linear",
                        );
                        ui.selectable_value(
                            &mut e.characteristic,
                            Characteristic::EqualPercentage,
                            "Equal percentage",
                        );
                        ui.selectable_value(
                            &mut e.characteristic,
                            Characteristic::QuickOpening,
                            "Quick opening",
                        );
                    });
                if e.characteristic == Characteristic::EqualPercentage {
                    ui.weak("Rangeability 50:1");
                }
                if e.variant == Variant::Check {
                    ui.add(
                        DragValue::new(&mut e.cracking_kpa)
                            .range(0.0..=1e6)
                            .prefix("Cracking  ")
                            .suffix(" kPa"),
                    );
                }
                ui.label(format!("Effective Kv   {:.4}", e.effective_kv()));
                ui.weak("Forward liquid flow. Kv in m³/h of water at 1 bar differential.");
            }
        }
        Kind::Pump if !mass_only && (expanded || e.use_curve) => {
            ui.checkbox(&mut e.use_curve, "Use centrifugal pump curve");
            if e.use_curve {
                ui.label("Reference speed data");
                ui.add(
                    DragValue::new(&mut e.shutoff_head)
                        .prefix("Shut-off head  ")
                        .suffix(" m")
                        .range(0.001..=1e5)
                        .speed(0.1),
                );
                ui.add(
                    DragValue::new(&mut e.runout_flow)
                        .prefix("Zero-head flow  ")
                        .suffix(" m³/h")
                        .range(0.001..=1e8)
                        .speed(0.1),
                );
                ui.add(
                    Slider::new(&mut e.speed, 1.0..=200.)
                        .suffix(" %")
                        .text("Speed"),
                );
                ui.weak("Quadratic head curve with affinity scaling and constant efficiency.");
            }
        }
        Kind::Tank if expanded => {
            ui.label("Straight cylindrical shell");
            ui.add(
                DragValue::new(&mut e.diameter)
                    .prefix("Inside diameter  ")
                    .suffix(" m")
                    .range(0.001..=1e4)
                    .speed(0.01),
            );
            ui.add(
                DragValue::new(&mut e.length)
                    .prefix("Shell length  ")
                    .suffix(" m")
                    .range(0.001..=1e4)
                    .speed(0.01),
            );
            ui.label(format!("Shell capacity   {:.4} m³", e.vessel_volume()));
            ui.weak("Excludes end caps and internals.");
        }
        Kind::Column if expanded && u.spec.product.is_none() => {
            let packed = matches!(e.variant, Variant::Packed | Variant::Structured);
            let pitch = if packed { "HETP  " } else { "Tray spacing  " };
            ui.add(
                DragValue::new(&mut e.stage_pitch)
                    .prefix(pitch)
                    .suffix(" m")
                    .range(0.001..=50.)
                    .speed(0.01),
            );
            let height = if packed {
                u.spec.stages
            } else {
                u.spec.stages.saturating_sub(1)
            } as f64
                * e.stage_pitch;
            ui.label(format!("Active height   {height:.3} m"));
            if !packed {
                ui.weak("One ideal stage per tray. Height spans first to last tray.");
            }
        }
        _ => {}
    }
}
fn reaction_editor(ui: &mut Ui, e: &mut Equipment, names: &[String]) {
    let r = &mut e.reaction;
    for (label, index) in [
        ("Reactant A", &mut r.reactant),
        ("Product B", &mut r.product),
    ] {
        ui.label(label);
        ComboBox::from_id_salt(label)
            .selected_text(
                index
                    .and_then(|k| names.get(k))
                    .map_or("Select component", String::as_str),
            )
            .width(ui.available_width())
            .show_ui(ui, |ui| {
                for (k, name) in names.iter().enumerate() {
                    ui.selectable_value(index, Some(k), name);
                }
            });
    }
    if e.variant == Variant::Equilibrium {
        ui.weak("Ideal A ⇌ B, equal molar masses. Enter standard reaction Gibbs energy at T.");
        ui.label("Temperature");
        ui.add(
            DragValue::new(&mut r.temperature_k)
                .range(0.01..=1e5)
                .suffix(" K"),
        );
        ui.label("Standard ΔG°");
        ui.add(
            DragValue::new(&mut r.gibbs_kj_mol)
                .speed(0.01)
                .suffix(" kJ/mol"),
        );
    } else {
        ui.weak("Lumped A → B. Each kilogram of A converted produces one kilogram of B. Other components pass through.");
        if e.variant == Variant::Standard {
            ui.label("Conversion of A");
            ui.add(
                DragValue::new(&mut r.conversion_pct)
                    .range(0.0..=100.)
                    .speed(0.1)
                    .suffix(" %"),
            );
        } else {
            ui.label("First-order rate constant");
            ui.add(
                DragValue::new(&mut r.rate_per_s)
                    .range(0.0..=1e9)
                    .speed(0.001)
                    .suffix(" 1/s"),
            );
            ui.label("Residence time");
            ui.add(
                DragValue::new(&mut r.residence_s)
                    .range(1e-9..=1e12)
                    .speed(0.1)
                    .suffix(" s"),
            );
            ui.weak("Isothermal, constant volumetric flow.");
        }
    }
}
fn equipment(ui: &mut Ui, u: &mut Unit, d: &mut DisplayUnits, names: &[String]) {
    let spec = &mut u.spec;
    let kind = u.kind;
    if kind == Kind::Separator {
        if spec.flash.is_some() {
            return;
        }
        let mut on = spec.cake.is_some();
        if ui
            .checkbox(&mut on, "Specify retentate / cake solids")
            .changed()
        {
            spec.cake = on.then_some(CakeSpec {
                solid: 1.min(names.len() - 1),
                ..Default::default()
            });
            if on {
                spec.product = None;
            }
        }
        if let Some(rule) = &mut spec.cake {
            ComboBox::from_label("Solid")
                .selected_text(&names[rule.solid.min(names.len() - 1)])
                .show_ui(ui, |ui| {
                    for (i, name) in names.iter().enumerate() {
                        ui.selectable_value(&mut rule.solid, i, name);
                    }
                });
            ui.label("Solids in lower outlet");
            ui.add(
                DragValue::new(&mut rule.solids)
                    .speed(0.1)
                    .suffix(" wt %")
                    .range(0.001..=100.),
            );
            ui.label("Feed solids captured");
            ui.add(
                DragValue::new(&mut rule.capture)
                    .speed(0.1)
                    .suffix(" %")
                    .range(0.001..=100.),
            );
            ui.weak(
                "Lower outlet is the retentate or cake. Upper outlet is the permeate or filtrate.",
            );
            return;
        }
    }
    if matches!(kind, Kind::Column | Kind::Separator) {
        let mut on = spec.product.is_some();
        if ui
            .checkbox(&mut on, "Specify purity and recovery")
            .changed()
        {
            spec.product = on.then_some(ProductSpec {
                component: names.iter().position(|n| n == "Methanol").unwrap_or(0),
                ..Default::default()
            });
        }
        if let Some(rule) = &mut spec.product {
            ComboBox::from_label("Key component")
                .selected_text(&names[rule.component.min(names.len() - 1)])
                .show_ui(ui, |ui| {
                    for (i, name) in names.iter().enumerate() {
                        ui.selectable_value(&mut rule.component, i, name);
                    }
                });
            ui.label("Overhead purity by mass");
            ui.add(
                DragValue::new(&mut rule.purity)
                    .speed(0.1)
                    .suffix(" wt %")
                    .range(0.001..=100.),
            );
            ui.label("Share of feed component to bottoms");
            ui.add(
                DragValue::new(&mut rule.bottoms)
                    .speed(0.1)
                    .suffix(" %")
                    .range(0.0..=99.999),
            );
            return;
        }
    }
    match kind {
        Kind::Reactor => reaction_editor(ui, &mut u.equipment, names),
        Kind::Feed | Kind::Pump | Kind::Valve | Kind::Filter => {
            if kind == Kind::Valve && u.equipment.use_kv {
                return;
            }
            if kind == Kind::Pump && u.equipment.use_curve {
                ui.add(Slider::new(&mut spec.efficiency, 0.01..=1.).text("Efficiency"));
                return;
            }
            ui.label(match kind {
                Kind::Feed => "Supply pressure (absolute)",
                Kind::Pump => "Pump pressure rise",
                _ => "Pressure drop",
            });
            measure(ui, &mut spec.pressure, PRESSURE, &mut d.pressure, 0., 1e6);
            if kind == Kind::Pump {
                ui.add(Slider::new(&mut spec.efficiency, 0.01..=1.).text("Efficiency"));
            }
        }
        Kind::Outlet => {
            let mut fixed = spec.target.is_some();
            if ui.checkbox(&mut fixed, "Set back pressure").changed() {
                spec.target = fixed.then_some(101.325);
            }
            if let Some(value) = &mut spec.target {
                ui.label("Absolute pressure");
                measure(ui, value, PRESSURE, &mut d.pressure, 0.001, 1e6);
                ui.weak(
                    "Leave flows unspecified on a single feed-to-outlet path to solve for flow.",
                );
            }
        }
        Kind::Column => {
            ui.label("Binary shortcut • total reflux selectivity");
            ui.add(Slider::new(&mut spec.stages, 1..=40).text("Ideal stages"));
            ui.add(Slider::new(&mut spec.volatility, 1.01..=6.).text("Relative volatility"));
            if let Some(b) = names.iter().position(|n| n == "Benzene") {
                ui.add(Slider::new(&mut spec.recovery[b], 0.01..=0.99).text("Benzene recovery"));
            }
            ui.weak("Benzene + toluene only. Products returned to feed temperature. Reboiler and condenser loads excluded.");
        }
        Kind::Splitter => {
            ui.add(Slider::new(&mut spec.recovery[0], 0.01..=0.99).text("Top split"));
        }
        Kind::Separator => {
            ui.label("Fraction to upper outlet");
            for (i, x) in spec.recovery.iter_mut().take(names.len()).enumerate() {
                ui.add(Slider::new(x, 0.0..=1.).text(&names[i]));
            }
        }
        _ => {}
    }
}
fn field(
    ui: &mut Ui,
    name: &str,
    input: &mut Option<f64>,
    result: Option<f64>,
    alt: &mut bool,
    kelvin: Option<&mut bool>,
    units: [&str; 2],
    scale: f64,
    offset: f64,
) {
    let mut kelvin = kelvin;
    ui.push_id(name, |ui| {
        let mut fixed = input.is_some();
        ui.horizontal(|ui| {
            ui.strong(name);
            if ui.checkbox(&mut fixed, "Specified").changed() {
                *input = fixed.then_some(result.unwrap_or(if name == "Flow" { 1. } else { 25. }));
            }
        });
        ui.horizontal(|ui| {
            let use_k = kelvin.as_deref().copied().unwrap_or(false);
            let (a, b) = if use_k {
                (1., 273.15)
            } else if *alt {
                (scale, offset)
            } else {
                (1., 0.)
            };
            if let Some(x) = input {
                let mut value = *x * a + b;
                if ui
                    .add_sized(
                        [113., 24.],
                        DragValue::new(&mut value)
                            .speed(0.1)
                            .max_decimals(7)
                            .range(-1e10..=1e10),
                    )
                    .changed()
                {
                    *x = (value - b) / a;
                }
            } else if let Some(x) = result {
                ui.colored_label(TEAL, format!("{:.5}", x * a + b));
            } else {
                ui.weak("Unknown");
            }
            ComboBox::from_id_salt("units")
                .width(74.)
                .selected_text(if use_k { "K" } else { units[*alt as usize] })
                .show_ui(ui, |ui| {
                    for (i, t) in units.iter().enumerate() {
                        if ui
                            .selectable_label(!use_k && *alt == (i == 1), *t)
                            .clicked()
                        {
                            *alt = i == 1;
                            if let Some(k) = kelvin.as_deref_mut() {
                                *k = false;
                            }
                        }
                    }
                    if let Some(k) = kelvin.as_deref_mut() {
                        if ui.selectable_label(use_k, "K").clicked() {
                            *k = true;
                        }
                    }
                });
        });
        if !fixed && result.is_some() {
            ui.colored_label(TEAL, "Calculated");
        }
    });
}
fn composition(
    ui: &mut Ui,
    s: &mut Stream,
    state: State,
    feed: bool,
    search: &mut String,
    names: &[String],
    data: Data,
) {
    heading(ui, "Composition");
    let molar = (if feed { Some(s.mix) } else { state.mix }).is_some_and(|w| data.molar(w));
    let mut mole = s.mole && molar;
    ui.horizontal(|ui| {
        if ui.selectable_value(&mut mole, false, "Mass %").clicked() {
            s.mole = false;
        }
        if ui
            .add_enabled(molar, Button::selectable(mole, "Mole %"))
            .clicked()
        {
            s.mole = true;
            mole = true;
        }
    });
    let Some(w) = (if feed { Some(s.mix) } else { state.mix }) else {
        ui.weak("Run to calculate composition.");
        return;
    };
    let mut fractions = if mole { convert(w, true, data.mw) } else { w };
    if feed {
        ui.add(
            TextEdit::singleline(search)
                .hint_text("Filter fluids…")
                .desired_width(220.),
        );
    }
    for k in 0..names.len() {
        if feed && !names[k].to_lowercase().contains(&search.to_lowercase()) {
            continue;
        }
        ui.horizontal(|ui| {
            ui.add_sized([74., 22.], Label::new(&names[k]).truncate())
                .on_hover_text(&names[k]);
            if mole && data.mw[k] == 0. {
                ui.weak("Mass only");
                return;
            }
            if feed {
                let mut value = fractions[k] * 100.;
                if ui
                    .add(
                        DragValue::new(&mut value)
                            .speed(0.5)
                            .range(0.0..=100.)
                            .max_decimals(5),
                    )
                    .changed()
                {
                    let rest: f64 = (0..names.len())
                        .filter(|j| *j != k)
                        .map(|j| fractions[j])
                        .sum();
                    let other = (0..names.len()).find(|&j| j != k && (!mole || data.mw[j] > 0.));
                    if rest == 0. && other.is_none() {
                        return;
                    }
                    for (j, x) in fractions.iter_mut().enumerate() {
                        *x = if j == k {
                            value / 100.
                        } else if rest > 0. {
                            *x / rest * (1. - value / 100.)
                        } else if Some(j) == other {
                            1. - value / 100.
                        } else {
                            0.
                        };
                    }
                    s.concentration = false;
                    s.mix = if mole {
                        convert(fractions, false, data.mw)
                    } else {
                        fractions
                    };
                }
                if ui.small_button("Pure").clicked() {
                    s.concentration = false;
                    s.mix = [0.; N];
                    s.mix[k] = 1.;
                }
            } else {
                ui.label(format!("{:.4}%", fractions[k] * 100.));
            }
        });
    }
    if feed {
        ui.weak("Editing a percentage redistributes the remainder. Use Pure to switch fluids.");
    }
    if !molar {
        ui.weak("Bulk materials use mass and liquid volume units.");
    }
}
impl App {
    pub fn fluid_data(&mut self, ctx: &Context) {
        if !self.fluids {
            return;
        }
        Window::new("Components   /   Properties")
            .default_width(760.)
            .open(&mut self.fluids)
            .show(ctx, |ui| {
                let panel=&mut self.materials;
 panel.tabs(ui,self.p.names.len());
 if panel.tab!=0{panel.body(ui,&mut self.p);return;}
 let mut remove=None;let data=&mut self.p.data;
 let names=&self.p.names;
 ui.label("Zero means unspecified. Molar units need g/mol and volume units need density.");
 ui.weak("Supply density, heat capacity and viscosity for each component used in full liquid calculations.");
 ScrollArea::vertical().max_height(350.).show(ui,|ui|{
                Grid::new("data").striped(true).show(ui, |ui| {
                    let d = &mut self.p.display;
                    ui.strong("Component");ui.strong("g/mol");
                    for (title, table, index) in [
                        ("Heat capacity", HEAT_CAP, &mut d.cp),
                        ("Density", DENSITY, &mut d.density),
                        ("Viscosity", VISCOSITY, &mut d.viscosity),
                    ] {
                        ui.vertical(|ui| {
                            ui.strong(title);
                            selector(ui, table, index);
                        });
                    }
                    ui.end_row();
                    for (k, name) in names.iter().enumerate() {
                        ui.add_sized([180.,24.],Label::new(name).truncate()).on_hover_text(name);
                        number(ui,&mut data.mw[k],1.,0.,1e9);
                        number(ui, &mut data.cp[k], scale(HEAT_CAP, d.cp).1, 0., 1e6);
                        number(ui, &mut data.rho[k], scale(DENSITY, d.density).1, 0., 1e6);
                        number(
                            ui,
                            &mut data.mu[k],
                            scale(VISCOSITY, d.viscosity).1,
                            0.,
                            1e6,
                        );
                        if ui.small_button("Remove").clicked(){remove=Some(k);}
                        ui.end_row();
                    }
                });
                });ui.label("Mass-weighted Cp and viscosity, additive liquid volumes.");
 if let Some(k)=remove{panel.message=match self.p.remove_material(k){Ok(())=>{self.ribbon.clipboard=None;"Removed. Undo restores the component.".into()},Err(e)=>e.into()};}
 ui.colored_label(BLUE,&panel.message);
            });
    }
}
impl App {
    pub fn inspector(&mut self, root: &mut Ui) {
        let ctx = &root.ctx().clone();
        if self.floating {
            let mut open = true;
            let title = self
                .selected
                .map(|i| format!("Properties   /   {}", self.tag(i)))
                .unwrap_or_else(|| "Properties".into());
            Window::new(title)
                .id(Id::unique("floating_properties"))
                .default_size(vec2(390., 490.))
                .min_width(285.)
                .open(&mut open)
                .show(ctx, |ui| {
                    if ui.button("Dock right").clicked() {
                        self.floating = false;
                    }
                    self.property_body(ui);
                });
            if !open {
                self.floating = false;
            }
        } else {
            Panel::right("properties")
                .default_size(285.)
                .size_range(258.0..=440.)
                .show(root, |ui| {
                    ui.horizontal(|ui| {
                        ui.strong(RichText::new("Properties").color(BLUE));
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            if ui.small_button("Pop out").clicked() {
                                self.floating = true;
                            }
                        });
                    });
                    ui.separator();
                    self.property_body(ui);
                });
        }
    }
    fn property_body(&mut self, ui: &mut Ui) {
        ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
                if let Some(i)=self.ribbon.active_note{
                    let n=&mut self.p.notes[i];
                    heading(ui,"Drawing note");
                    ui.add(TextEdit::singleline(&mut n.text).char_limit(90));
                    ui.checkbox(&mut n.leader,"Leader arrow");
                    if ui.button("Delete note").clicked(){self.ribbon.active_note=None;self.p.notes.remove(i);}
                    return
                }
                let Some(item) = self.selected else {
                    ui.strong("New streams");
                    pipe(ui, &mut self.p.defaults);
                    ui.add_space(10.);
                    ui.label("Click a blue outlet and then a green inlet, or drag between them. Click empty space for a loose end.");
                    return;
                };
                ui.push_id(format!("{item:?}"), |ui| {
                    ui.horizontal(|ui| {
                        let tag = match item {
                            Item::Unit(i) => &mut self.p.units[i].tag,
                            Item::Stream(j) => &mut self.p.streams[j].tag,
                        };
                        ui.label("Tag");
                        ui.add(TextEdit::singleline(tag).desired_width(126.).char_limit(20));
                        if ui.button("Delete").clicked() {
                            self.remove();
                        }
                    });
                    if self.selected.is_none() {
                        return;
                    }
                    for issue in &self.r.issues {
                        if issue.targets.contains(&item) {
                            ui.colored_label(if issue.warning{Color32::from_rgb(135,84,10)}else{RED}, &issue.message);
                        }
                    }
                    ui.horizontal(|ui| {
                        ui.selectable_value(&mut self.calc, false, "Inputs & results");
                        ui.selectable_value(&mut self.calc, true, "Show calculation");
                    });
                    if self.calc {
                        self.calculation(ui, item);
                        return;
                    }
                    let j = match item {
                        Item::Stream(j) => Some(j),
                        Item::Unit(i) => {
                            let u = &mut self.p.units[i];
                            let kind = u.kind;
                            heading(ui,&kind.label());
                            flash_inputs(ui,u,self.advanced);
                            equipment_options(ui,u,self.advanced||self.view==2,self.p.mass_only);
                            if !self.p.mass_only || !matches!(kind,Kind::Feed|Kind::Outlet|Kind::Pump|Kind::Valve|Kind::Filter){equipment(ui,u,&mut self.p.display,&self.p.names);}
                            if let Some(saved)=&u.detached{
                                ui.label("Disconnected • retained composition");
                                for (k,w) in saved.mix.iter().enumerate(){if *w>0.{ui.label(format!("{} {:.3} mass %",self.p.names[k],100.*w));}}
                            }
                            if self.view == 1 {
                                ui.label("Block group");
                                ui.add(TextEdit::singleline(&mut u.block).char_limit(24).hint_text("Shared group name"));
                            }
                            if kind == Kind::HeatExchanger {
                                ui.label("Heat duty • negative for cooling");
                                measure(ui,&mut u.duty,POWER,&mut self.p.display.duty,-1e9,1e9);
                            }
                            if kind == Kind::Tank {
                                ui.label("Well-mixed, steady level, no accumulation.");
                            }
                            let ins = self.p.inputs(i);
                            flash_results(ui,&self.p,&self.r,i,&ins);
                            let outputs=self.p.outputs(i);
                            let out=outputs.first().copied();
                            for j in ins.iter().copied().chain(outputs){
                                let label=if ins.contains(&j){"Inlet"}else if kind.products()==1{"Outlet"}else if self.p.streams[j].lower{"Bottom"}else{"Top"};
                                if ui.link(format!("{label}    {}", self.p.streams[j].tag)).clicked() {
                                    self.select(Item::Stream(j));
                                }
                            }
                            if !kind.accepts(ins.len()) && kind != Kind::Feed && ins.is_empty() {
                                ui.weak("Connect a stream.");
                            }
                            if kind == Kind::Mixer && ins.len() < 2 {
                                ui.weak("Connect two or more feeds.");
                            }
                            if kind == Kind::Outlet {
                                ins.first().copied()
                            } else {
                                out
                            }
                        }
                    };
                    let Some(j) = j else {
                        ui.weak("Connect the port on the canvas to edit stream values.");
                        return;
                    };
                    let s = &mut self.p.streams[j];
                    let feed = self.p.units[s.from].kind == Kind::Feed;
                    let state = if self.r.failed() {
                        State::default()
                    } else {
                        self.r.states.get(j).copied().unwrap_or_default()
                    };
                    heading(ui, &format!("Stream   /   {}", s.tag));
                    if ui.button("Components…").clicked(){self.fluids=true;}
                    stream_controls(ui,s,state,feed,self.p.data,&mut self.p.display,self.p.mass_only,self.view,&mut self.search,&self.p.names);
                    ui.collapsing("Pipe details", |ui| pipe(ui, &mut s.pipe));
                    if let Some(i) = s.to {
                        if ui.button("Disconnect inlet").clicked() {
                            s.end = self.p.units[i].pos.map(|[x, y]| [x - 110., y]);
                            s.to = None;
                        }
                    }
                });
            });
    }
    fn calculation(&self, ui: &mut Ui, item: Item) {
        let i = match item {
            Item::Unit(i) => i,
            Item::Stream(j) => self.p.streams[j].from,
        };
        let ins = self.p.inputs(i);
        let out = self.p.output(i);
        let outputs = self.p.outputs(i);
        if let Some(steps) = cake_steps(&self.p, &self.r, i) {
            heading(ui, "Solids recovery");
            for (n, step) in steps.iter().enumerate() {
                ui.label(format!("{}.  {step}", n + 1));
                ui.add_space(3.);
            }
        }
        if let Some(f) = self.p.units[i].spec.flash {
            heading(ui, "Peng–Robinson flash");
            ui.label(format!("At {:.2} K and {:.2} kPa absolute, iterate K = φ liquid / φ vapour until both phases have equal component fugacities.", f.kelvin,f.kpa));
            if let Some(w) = ins
                .first()
                .and_then(|&j| self.r.states.get(j))
                .and_then(|s| s.mix)
            {
                if let Ok(s) = f.split(&self.p, w) {
                    ui.label(format!(
                        "Rachford–Rice vapour fraction β = {:.6} mol/mol after {} iterations.",
                        s.result.vapour, s.result.iterations
                    ));
                    for k in s.indices {
                        ui.label(format!(
                            "{} to vapour = β y / z = {:.4} %",
                            self.p.names[k],
                            s.recovery[k] * 100.
                        ));
                    }
                }
            }
        }
        heading(ui, "Steady-state balance");
        ui.label("Total mass in = total mass out");
        ui.label("Component flow = flow × mass fraction");
        if !self.p.mass_only {
            ui.label("Enthalpy flow = mass flow × Cp × temperature");
            ui.label(if self.p.units[i].kind == Kind::Compressor {
                "Enthalpy in + shaft input = enthalpy out"
            } else {
                "Enthalpy in + heat duty = enthalpy out"
            });
        }
        if self.r.failed() || self.r.states.is_empty() {
            ui.weak("Run a connected flowsheet to see values.");
            return;
        }
        let mut sum = 0.;
        let mut energy = 0.;
        for j in ins.iter().copied().chain(outputs.iter().copied()) {
            let x = self.r.states[j];
            let sign = if outputs.contains(&j) { -1. } else { 1. };
            heading(
                ui,
                &format!(
                    "{}   /   {}",
                    self.p.streams[j].tag,
                    if sign > 0. { "In" } else { "Out" }
                ),
            );
            let m = x.mass.unwrap();
            let w = x.mix.unwrap();
            ui.label(flow(&self.p.streams[j], m));
            sum += sign * m;
            for k in 0..self.p.names.len() {
                if w[k] > 0. {
                    ui.label(format!(
                        "{}   {}",
                        self.p.names[k],
                        flow(&self.p.streams[j], m * w[k])
                    ));
                }
            }
            if let Some(q) = x.heat() {
                energy += sign * q;
                ui.label(format!(
                    "{m:.4} × {:.4} × {:.3}\n= {q:.4} kW",
                    x.cp,
                    x.temp.unwrap()
                ));
            } else {
                if !self.p.mass_only {
                    ui.weak("Temperature unknown");
                }
            }
        }
        if let Some(j) = out.filter(|_| !ins.is_empty()) {
            if outputs.len() == 2 {
                let top = self.r.states[outputs[0]].mass.unwrap();
                let bottom = self.r.states[outputs[1]].mass.unwrap();
                let unit = &self.p.streams[ins[0]];
                ui.strong(format!(
                    "Top {} + bottom {} = {}",
                    flow(unit, top),
                    flow(unit, bottom),
                    flow(unit, top + bottom)
                ));
                ui.label(format!("Mass error {sum:.3e} kg/s"));
                if let Some(rule) = self.p.units[i].spec.product {
                    let feed = self.r.states[ins[0]];
                    let key = feed.mass.unwrap() * feed.mix.unwrap()[rule.component];
                    let unit = &self.p.streams[ins[0]];
                    ui.label(format!(
                        "{} fed = {}",
                        self.p.names[rule.component],
                        flow(unit, key)
                    ));
                    ui.label(format!(
                        "To bottoms = {} × {}% = {}",
                        flow(unit, key),
                        rule.bottoms,
                        flow(unit, key * rule.bottoms / 100.)
                    ));
                    ui.label(format!(
                        "Total overhead = {} / {}% = {}",
                        flow(unit, key * (1. - rule.bottoms / 100.)),
                        rule.purity,
                        flow(unit, top)
                    ));
                } else if self.p.units[i].kind == Kind::Column {
                    ui.label("Fenske shortcut. Top recovery odds for benzene divided by toluene recovery odds = relative volatility raised to the ideal stage count.");
                }
                return;
            }
            if self.p.units[i].kind == Kind::Reactor {
                let e = &self.p.units[i].equipment;
                let rule = &e.reaction;
                let (Some(a), Some(b)) = (rule.reactant, rule.product) else {
                    return;
                };
                let inlet = self.r.states[ins[0]];
                let outlet = self.r.states[j];
                let flow = outlet.mass.unwrap();
                let net = flow * (outlet.mix.unwrap()[b] - inlet.mix.unwrap()[b]);
                heading(ui, "Reaction balance");
                ui.label(match e.variant {
                    Variant::Equilibrium => "K = exp(−ΔG° / RT) = xB / xA",
                    Variant::Cstr => "Conversion = kτ / (1 + kτ)",
                    Variant::Pfr => "Conversion = 1 − exp(−kτ)",
                    _ => "Conversion specified by mass",
                });
                if e.variant != Variant::Equilibrium && inlet.mix.unwrap()[a] > 0. {
                    ui.label(format!(
                        "Conversion   {:.4} %",
                        100. * net / (flow * inlet.mix.unwrap()[a])
                    ));
                }
                ui.label(format!("Net {} formed   {net:.6} kg/s", self.p.names[b]));
                ui.label(format!(
                    "{} out   {:.6} kg/s",
                    self.p.names[a],
                    flow * outlet.mix.unwrap()[a]
                ));
                ui.label(format!(
                    "{} out   {:.6} kg/s",
                    self.p.names[b],
                    flow * outlet.mix.unwrap()[b]
                ));
                return;
            }
            if self.p.units[i].kind == Kind::Compressor && !self.p.mass_only {
                heading(ui, "Ideal gas • adiabatic");
                let x = self.r.states[j];
                ui.label("Isentropic temperature ratio = (P₂ / P₁)^(R / Cp), in kelvin.");
                ui.label(if self.p.units[i].equipment.variant == Variant::Turbine {
                    "Temperature drop = ideal drop × efficiency"
                } else {
                    "Temperature rise = ideal rise / efficiency"
                });
                ui.label("Shaft input = mass flow × Cp × temperature change");
                if let (Some(t), Some(inlet), Some(m)) =
                    (x.temp, self.r.states[ins[0]].temp, x.mass)
                {
                    ui.strong(format!(
                        "{m:.4} × {:.4} × ({t:.3} − {inlet:.3}) = {:.4} kW",
                        x.cp, x.shaft
                    ));
                }
                ui.weak("Constant gas Cp. Negative work means power exported. No pipe losses or phase change.");
                return;
            }
            let duty = if self.p.units[i].kind == Kind::HeatExchanger {
                self.p.units[i].duty
            } else {
                0.
            };
            heading(ui, "Outlet calculation");
            let terms = ins
                .iter()
                .map(|k| format!("{:.4}", self.r.states[*k].mass.unwrap()))
                .collect::<Vec<_>>()
                .join(" + ");
            let x = self.r.states[j];
            let mass = x.mass.unwrap();
            ui.label(format!("{terms} = {mass:.4} kg/s"));
            if self.r.balance.is_some() {
                let incoming = ins
                    .iter()
                    .map(|k| self.r.states[*k].heat().unwrap())
                    .sum::<f64>();
                ui.label("Temperature = (enthalpy in + duty) / (outlet flow × outlet Cp)");
                ui.label(format!(
                    "({incoming:.3} + {duty:.3}) / ({mass:.4} × {:.4})",
                    x.cp
                ));
                ui.strong(format!("Outlet   {:.4} °C", x.temp.unwrap()));
            }
            heading(ui, "Residuals");
            ui.label(format!("Mass   {sum:.3e} kg/s"));
            if self.r.balance.is_some() {
                ui.label(format!(
                    "Duty   {duty:.3} kW\nEnergy   {:.3e} kW",
                    energy + duty
                ));
            }
        }
        ui.separator();
        if self.p.mass_only {
            ui.weak("Mass balance only. Temperature and pipe pressure are excluded.");
        } else if ins.iter().chain(&outputs).any(|&j| self.r.states[j].gas) {
            ui.weak("Ideal gas with constant gas-phase heat capacity.");
        } else {
            ui.weak("Incompressible liquid. Constant mass-weighted Cp in kJ/(kg K), enthalpy reference 0 °C. No phase change, heat of mixing or shaft heating. Pressure and shaft power are calculated separately.");
        }
    }
}

fn stream_controls(
    ui: &mut Ui,
    s: &mut Stream,
    state: State,
    feed: bool,
    data: Data,
    display: &mut DisplayUnits,
    mass_only: bool,
    view: usize,
    search: &mut String,
    names: &[String],
) {
    ComboBox::from_label("Line type")
        .selected_text(format!("{:?}", s.role))
        .show_ui(ui, |ui| {
            for role in [
                LineRole::Process,
                LineRole::Recycle,
                LineRole::Purge,
                LineRole::Bypass,
            ] {
                ui.selectable_value(&mut s.role, role, format!("{role:?}"));
            }
        });
    match s.role {
        LineRole::Recycle => {
            ui.weak("Return to an upstream mixer. Leave return flow and temperature calculated.");
        }
        LineRole::Purge => {
            ui.weak("Route a splitter branch to an outlet. Set the fraction on the splitter.");
        }
        LineRole::Bypass => {
            ui.weak("Route a splitter branch around equipment to a mixer.");
        }
        _ => {}
    }
    flow_field(ui, s, state, data, feed);
    if !mass_only {
        field(
            ui,
            "Temperature",
            &mut s.temp,
            state.temp,
            &mut s.fahrenheit,
            Some(&mut s.kelvin),
            ["°C", "°F"],
            1.8,
            32.,
        );
    }
    if !mass_only {
        if let Some(kpa) = state.pressure {
            ui.horizontal(|ui| {
                ui.label("Pressure units");
                selector(ui, PRESSURE, &mut display.pressure);
            });
            let pressure = |x| quantity(PRESSURE, display.pressure, x);
            ui.colored_label(TEAL, format!("Delivery   {} abs", pressure(kpa)));
            if state.gas {
                ui.weak("Ideal gas • pipe losses excluded");
            } else {
                ui.label(format!(
                    "Pipe Δp   {}   •   {:.3} m/s",
                    pressure(state.loss),
                    state.velocity
                ));
            }
            if state.shaft != 0. {
                ui.label(format!(
                    "Shaft input   {}",
                    quantity(POWER, display.duty, state.shaft)
                ));
            }
        }
    }
    ui.checkbox(&mut s.pin, "Pin results to flowsheet");
    if view == 2 {
        heading(ui, "P&ID symbols");
        ui.label("Valve tag");
        ui.add(
            TextEdit::singleline(&mut s.valve)
                .char_limit(10)
                .hint_text("e.g. FV-101"),
        );
        ui.label("Instrument tag");
        ui.add(
            TextEdit::singleline(&mut s.instrument)
                .char_limit(10)
                .hint_text("e.g. FIC-101"),
        );
        if !s.instrument.is_empty() && !s.valve.is_empty() {
            ui.checkbox(&mut s.signal, "Control signal to valve");
        }
        ui.weak("Tags add drawing symbols only. Clear a tag to remove its symbol.");
    }
    composition(ui, s, state, feed, search, names, data);
    if let Some(w) = if feed { Some(s.mix) } else { state.mix } {
        ui.collapsing("Density & mass concentrations", |ui| {
            if let Some(rho)=state.phase_density {
                selector(ui,DENSITY,&mut display.density);
                ui.strong(format!("Phase density   {}",quantity(DENSITY,display.density,rho)));
                for (name,fraction) in names.iter().zip(w){if fraction>0.{ui.label(format!("{name}   {}",quantity(DENSITY,display.density,rho*fraction)));}}
                return;
            }
            let rho = s.available_density(data, w);
            selector(ui, DENSITY, &mut display.density);
            if feed && rho.is_none() {
                ui.weak("Enter component densities in Components → Project or a measured density under Mass concentration.");
                return;
            }
            if feed {
                let balance = names.iter().position(|n| n == "Water").unwrap_or(0);
                let mut on = s.density.is_some();
                if ui.checkbox(&mut on, "Measured mixture density").changed() {
                    s.set_density(data, if on { rho } else { None }, balance);
                }
                if let Some(mut value) = s.density {
                    let before = value;
                    number(ui, &mut value, scale(DENSITY, display.density).1, 1e-3, 1e6);
                    if value != before {
                        s.set_density(data, Some(value), balance);
                    }
                }
            }
            let Some(rho) = s.available_density(data, w) else {
                ui.weak("Enter component densities in Components → Project to see mass concentrations.");
                return;
            };
            let density = |x| quantity(DENSITY, display.density, x);
            ui.strong(format!("Mixture   {}", density(rho)));
            for (name, fraction) in names.iter().zip(w) {
                if fraction > 0. {
                    ui.label(format!("{name}   {}", density(rho * fraction)));
                }
            }
        });
    }
}

fn flash_inputs(ui: &mut Ui, u: &mut Unit, advanced: bool) {
    if u.kind == Kind::Separator && (advanced || u.spec.flash.is_some()) {
        let mut on = u.spec.flash.is_some();
        if ui.checkbox(&mut on, "Peng–Robinson flash").changed() {
            u.spec.flash = on.then_some(Default::default());
            if on {
                u.spec.product = None;
                u.spec.cake = None;
            }
        }
        if let Some(f) = &mut u.spec.flash {
            ui.weak("Binary mass balance at fixed temperature and pressure. Top vapour, bottom liquid. No duty or hydraulics.");
            ui.horizontal(|ui| {
                ui.label("Temperature");
                ui.add(
                    DragValue::new(&mut f.kelvin)
                        .suffix(" K")
                        .range(1.0..=2000.)
                        .speed(0.1),
                );
            });
            ui.horizontal(|ui| {
                ui.label("Pressure");
                ui.add(
                    DragValue::new(&mut f.kpa)
                        .suffix(" kPa abs")
                        .range(0.01..=100000.),
                );
            });
            ui.collapsing("Supported hydrocarbons", |ui| {
                for h in thermo::HC {
                    ui.label(format!("{}    {:.4} g/mol", h.0, h.4));
                }
            });
        }
    }
}
fn flash_results(ui: &mut Ui, p: &Project, r: &Solution, i: usize, ins: &[usize]) {
    if let Some(f) = p.units[i].spec.flash {
        if let Some(w) = ins
            .first()
            .and_then(|j| r.states.get(*j))
            .and_then(|x| x.mix)
        {
            if let Ok(split) = f.split(p, w) {
                let a = split.result;
                heading(ui, "Phase equilibrium");
                ui.label(format!("Vapour    {:.4} mol %", a.vapour * 100.));
                ui.label(format!(
                    "{} (mol %)   V {:.3}    L {:.3}",
                    p.names[split.indices[0]],
                    100. * a.vapour_y,
                    100. * a.liquid_x
                ));
                ui.label(format!("Z     V {:.4}    L {:.4}", a.zv, a.zl));
                ui.label(format!(
                    "Density (kg/m³)   V {:.3}    L {:.3}",
                    split.density[0], split.density[1]
                ));
                ui.weak(format!(
                    "{} iterations • zero binary interaction parameter",
                    a.iterations
                ));
            }
        }
    }
}
