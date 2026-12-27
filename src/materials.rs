mod search;
use super::*;
use std::sync::mpsc::{self, Receiver};

#[derive(Default)]
pub struct Panel {
    pub tab: usize,
    query: String,
    draft: Material,
    pub message: String,
    pending: Option<Receiver<(String, Result<(String, f64), String>)>>,
    feed: Option<usize>,
    reload: bool,
    related: bool,
    chosen: usize,
    amounts: Mix,
    mole: bool,
    balance: usize,
    density: Option<f64>,
}
impl Panel {
    #[cfg(feature = "ui-check")]
    pub fn check_search(&mut self) {
        self.query = "ethane".into();
        self.tab = 1;
    }
    pub fn tabs(&mut self, ui: &mut Ui, count: usize) {
        ui.horizontal_wrapped(|ui| {
            for (i, label) in [
                "Project",
                "Find components",
                "Custom material",
                "Feed composition",
                "Mass concentration",
            ]
            .iter()
            .enumerate()
            {
                if i > 0 {
                    ui.separator();
                }
                if ui
                    .add(
                        Button::selectable(self.tab == i, *label)
                            .stroke(Stroke::new(1., if self.tab == i { BLUE } else { LINE }))
                            .min_size(vec2(0., 28.)),
                    )
                    .clicked()
                {
                    self.tab = i;
                    self.message.clear();
                    self.reload = true;
                }
            }
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                ui.strong(format!("{count} / {N}"));
            });
        });
        ui.separator();
    }
    fn add(&mut self, p: &mut Project, m: &Material) {
        self.message = match p.add_material(m) {
            Ok(()) => format!("Added {}. Set percentages in Feed composition.", m.name),
            Err(e) => e.into(),
        };
    }
    pub fn body(&mut self, ui: &mut Ui, p: &mut Project) {
        match self.tab {
            1 => self.library(ui, p),
            2 => {
                if p.mass_only {
                    ui.label("Mass balance only • enter a name. Add molar mass for mole fractions or molar flow.");
                } else {
                    ui.label("Enter a name and heat capacity. Add the properties for your feed type below.");
                }
                if p.mass_only {
                    ui.collapsing("Peng–Robinson hydrocarbons", |ui| {
                        ui.weak("Adds identity and molar mass for a binary flash.");
                        ui.horizontal_wrapped(|ui| {
                            for &(name, _, _, _, mw) in &thermo::HC {
                                if ui
                                    .add_enabled(
                                        p.index(name).is_none(),
                                        Button::new(format!("+ {name}")),
                                    )
                                    .clicked()
                                {
                                    self.add(
                                        p,
                                        &Material {
                                            name: name.into(),
                                            mw,
                                            ..Default::default()
                                        },
                                    );
                                }
                            }
                        });
                    });
                }
                let d = &mut self.draft;
                Grid::new("new_material")
                    .spacing(vec2(16., 9.))
                    .show(ui, |ui| {
                        ui.label("Name");
                        if ui
                            .add(TextEdit::singleline(&mut d.name).char_limit(70))
                            .changed()
                        {
                            d.mw = 0.;
                            self.message.clear();
                        }
                        ui.end_row();
                        let liquid = if p.mass_only {
                            "  •  optional"
                        } else {
                            "  •  liquid feeds"
                        };
                        let molar = if p.mass_only {
                            "  •  optional"
                        } else {
                            "  •  direct compressor feeds or mole units"
                        };
                        let thermal = if p.mass_only { "  •  optional" } else { "" };
                        for (name, val, unit, hint) in [
                            ("Molar mass", &mut d.mw, "g/mol", molar),
                            ("Density", &mut d.rho, "kg/m³", liquid),
                            ("Heat capacity", &mut d.cp, "kJ/(kg K)", thermal),
                            ("Dynamic viscosity", &mut d.mu, "mPa s", liquid),
                        ] {
                            ui.label(name);
                            ui.add_sized(
                                [150., 24.],
                                DragValue::new(val)
                                    .max_decimals(8)
                                    .range(0.0..=1e6)
                                    .speed(0.01),
                            );
                            ui.label(format!("{unit}{hint}"));
                            ui.end_row();
                        }
                    });
                ui.weak("Leave optional values at zero to enter them later under Project. Volume conversions require density.");
                if ui
                    .add_enabled(
                        self.pending.is_none() && !d.name.trim().is_empty(),
                        Button::new("Look up molar mass on PubChem"),
                    )
                    .on_hover_text("Sends only this compound name to PubChem")
                    .clicked()
                {
                    let name = d.name.trim().to_owned();
                    let (tx, rx) = mpsc::channel();
                    self.pending = Some(rx);
                    self.message = "Searching PubChem…".into();
                    std::thread::spawn(move || {
                        let r = lookup(&name);
                        let _ = tx.send((name, r));
                    });
                }
                if let Some(rx) = &self.pending {
                    ui.ctx()
                        .request_repaint_after(std::time::Duration::from_millis(120));
                    if let Ok((name, result)) = rx.try_recv() {
                        self.pending = None;
                        if name != d.name.trim() {
                            self.message =
                                "Name changed. Run the lookup again for this material.".into();
                        } else {
                            self.message = match result {
                                Ok((formula, mw)) => {
                                    d.mw = mw;
                                    format!("PubChem returned {formula} · {mw} g/mol. Verify the compound before adding.")
                                }
                                Err(e) => e,
                            };
                        }
                    }
                }
                ui.separator();
                ui.horizontal(|ui| {
                    if ui.button("Add to project").clicked() {
                        let material = self.draft.clone();
                        self.add(p, &material);
                    }
                    if ui.button("Clear").clicked() {
                        self.draft = Material::default();
                        self.message.clear();
                    }
                });
            }
            _ => self.recipe(ui, p),
        }
        ui.separator();
        ui.colored_label(BLUE, &self.message);
    }
    pub fn for_feed(&mut self, j: usize, s: &Stream, tab: usize) {
        self.tab = tab;
        self.message.clear();
        self.feed = Some(j);
        self.mole = s.mole;
        self.reload = true;
    }
    fn library(&mut self, ui: &mut Ui, p: &mut Project) {
        ui.horizontal(|ui| {
            if ui
                .add(
                    TextEdit::singleline(&mut self.query)
                        .desired_width(345.)
                        .hint_text("Name, formula or CAS number"),
                )
                .changed()
            {
                self.related = false;
                self.chosen = 0;
            }
            if ui.button("Clear").clicked() {
                self.query.clear();
                self.chosen = 0;
                self.related = false;
            }
        });
        let mut matches = search::find(&self.query);
        let exact = matches.iter().take_while(|m| m.exact(&self.query)).count();
        ui.horizontal(|ui| {
            if exact > 0 && matches.len() > exact {
                ui.strong(format!(
                    "{exact} exact match{}",
                    if exact == 1 { "" } else { "es" }
                ));
                ui.checkbox(
                    &mut self.related,
                    format!("Show {} related results", matches.len() - exact),
                );
                if !self.related {
                    matches.truncate(exact);
                }
            } else {
                ui.strong(format!("{} results", matches.len()));
            }
            ui.weak("Reference data at 25 °C");
        });
        ui.separator();
        if matches.is_empty() {
            ui.label("No matches. Use Custom material to add a new compound.");
        }
        if matches.is_empty() {
            return;
        }
        if self.chosen >= matches.len() {
            self.chosen = 0;
        }
        ui.columns(2, |cols| {
            let left = &mut cols[0];
            left.label(theme::title("Component"));
            ScrollArea::vertical()
                .id_salt(("catalog", &self.query, self.related))
                .max_height(248.)
                .auto_shrink([false, false])
                .show_rows(left, 26., matches.len(), |ui, range| {
                    for i in range {
                        let m = &matches[i].material;
                        if ui
                            .add(
                                Button::selectable(i == self.chosen, &m.name)
                                    .min_size(vec2(0., 26.))
                                    .truncate(),
                            )
                            .on_hover_text(&m.reference)
                            .clicked()
                        {
                            self.chosen = i;
                        }
                    }
                });
            let record = matches[self.chosen];
            let m = &record.material;
            let ui = &mut cols[1];
            ui.label(theme::title(&m.name).color(BLUE));
            ui.separator();
            let mut identity = m.reference.split('·').map(str::trim);
            let cas = identity.next().unwrap_or_default();
            let formula = identity.next().unwrap_or_default();
            Grid::new("reference_values")
                .striped(true)
                .spacing(vec2(14., 7.))
                .show(ui, |ui| {
                    for (key, value) in [
                        (
                            "Phase",
                            if record.gas { "Gas" } else { "Liquid" }.to_owned(),
                        ),
                        ("CAS number", cas.to_owned()),
                        ("Formula", formula.to_owned()),
                        (
                            "Molar mass",
                            if m.mw > 0. {
                                format!("{:.4} g/mol", m.mw)
                            } else {
                                "Bulk solution".into()
                            },
                        ),
                        ("Heat capacity", format!("{:.4} kJ/(kg K)", m.cp)),
                        (
                            "Density",
                            if record.gas {
                                "Unavailable".into()
                            } else {
                                format!("{:.3} kg/m³", m.rho)
                            },
                        ),
                        (
                            "Viscosity",
                            if record.gas {
                                "Unavailable".into()
                            } else {
                                format!("{:.5} mPa s", m.mu)
                            },
                        ),
                    ] {
                        ui.weak(key);
                        ui.label(if value.is_empty() {
                            "—".into()
                        } else {
                            value
                        });
                        ui.end_row();
                    }
                });
            ui.separator();
            let used = p.index(&m.name).is_some();
            if ui
                .add_enabled(
                    !used && p.names.len() < N,
                    Button::new(if used {
                        "In project"
                    } else {
                        "+ Add to project"
                    })
                    .fill(BUTTON)
                    .min_size(vec2(142., 30.)),
                )
                .clicked()
            {
                self.add(p, m);
            }
            if record.gas {
                ui.weak("NIST gas heat capacity at 25 °C");
            }
        });
    }
    fn concentration(&mut self, ui: &mut Ui, p: &mut Project, j: usize) {
        let s = &mut p.streams[j];
        if self.feed != Some(j) {
            self.amounts = s
                .available_density(p.data, s.mix)
                .map(|rho| s.mix.map(|x| x * rho))
                .unwrap_or([0.; N]);
            self.density = s.density;
            self.balance = p.names.iter().position(|n| n == "Water").unwrap_or(0);
            self.feed = Some(j);
        }
        if p.names.len() < 2 {
            ui.label(
                "Add another material under Find components or Custom material to prepare a mixture.",
            );
        }
        self.balance = self.balance.min(p.names.len() - 1);
        ui.horizontal(|ui| {
            ui.label("Balance fluid");
            ComboBox::from_id_salt("balance")
                .selected_text(&p.names[self.balance])
                .show_ui(ui, |ui| {
                    for (k, n) in p.names.iter().enumerate() {
                        if ui.selectable_value(&mut self.balance, k, n).changed() {
                            self.message.clear();
                        }
                    }
                });
            ui.label("Units");
            ComboBox::from_id_salt("conc")
                .selected_text(scale(DENSITY, p.display.density).0)
                .show_ui(ui, |ui| {
                    for (i, (unit, _)) in DENSITY.iter().enumerate() {
                        ui.selectable_value(&mut p.display.density, i, *unit);
                    }
                });
        });
        ui.weak("Enter component mass per final mixture volume. The balance fluid fills the remaining volume.");
        let (unit, f) = scale(DENSITY, p.display.density);
        ui.horizontal(|ui| {
            let mut on = self.density.is_some();
            if ui.checkbox(&mut on, "Measured mixture density").changed() {
                self.density = on.then(|| s.available_density(p.data, s.mix).unwrap_or_default());
                self.message.clear();
            }
            if let Some(rho) = &mut self.density {
                let mut v = *rho * f;
                if ui
                    .add(
                        DragValue::new(&mut v)
                            .suffix(format!(" {unit}"))
                            .speed(0.1 * f)
                            .range(0.0..=1e6 * f)
                            .max_decimals(9),
                    )
                    .changed()
                {
                    *rho = v / f;
                    self.message.clear();
                }
            }
        });
        if s.available_density(p.data, s.mix).is_none() {
            let Some(rho) = self.density.filter(|rho| *rho > 0.) else {
                ui.weak("Enter the measured mixture density or supply missing component densities under Project.");
                return;
            };
            if self.amounts.iter().all(|x| *x == 0.) {
                self.amounts = s.mix.map(|x| x * rho);
            }
        }
        let preview = p
            .data
            .from_concentrations_at(self.amounts, self.balance, self.density);
        let rho = preview.map(|w| self.density.unwrap_or_else(|| p.data.density(w)));
        if let Some((w, rho)) = preview.zip(rho) {
            self.amounts[self.balance] = w[self.balance] * rho;
        }
        ScrollArea::vertical().max_height(260.).show(ui, |ui| {
            Grid::new("concentration").striped(true).show(ui, |ui| {
                ui.strong("Component");
                ui.strong("Concentration");
                ui.strong("Mass %");
                ui.end_row();
                for (k, n) in p.names.iter().enumerate() {
                    ui.label(n);
                    if k == self.balance {
                        ui.colored_label(
                            TEAL,
                            preview
                                .map(|_| quantity(DENSITY, p.display.density, self.amounts[k]))
                                .unwrap_or_else(|| "Over capacity".into()),
                        );
                    } else {
                        let mut v = self.amounts[k] * f;
                        if ui
                            .add(
                                DragValue::new(&mut v)
                                    .suffix(format!(" {unit}"))
                                    .speed(0.1 * f)
                                    .range(0.0..=1e12)
                                    .max_decimals(9),
                            )
                            .changed()
                        {
                            self.amounts[k] = v / f;
                            self.message.clear();
                        }
                    }
                    ui.label(
                        preview
                            .map(|w| format!("{:.6}", 100. * w[k]))
                            .unwrap_or_default(),
                    );
                    ui.end_row();
                }
            });
        });
        if let Some((w, rho)) = preview.zip(rho) {
            ui.label(format!(
                "Mixture density   {}",
                quantity(DENSITY, p.display.density, rho)
            ));
            if ui.button("Apply to feed").clicked() {
                s.apply_mixture(p.data, w, self.density);
                s.concentration = true;
                s.mole = false;
                self.message = format!(
                    "Applied to {} as mass fractions. Property edits preserve those fractions.",
                    s.tag
                );
            }
        } else {
            ui.colored_label(
                RED,
                if self.density == Some(0.) {
                    "Enter a positive measured density."
                } else if self.density.is_none()
                    && (!p.data.has_density(self.amounts) || p.data.rho[self.balance] == 0.)
                {
                    "Enter missing component densities under Project or use a measured mixture density."
                } else {
                    "Component amounts exceed the available mass or volume."
                },
            );
        }
    }
    fn recipe(&mut self, ui: &mut Ui, p: &mut Project) {
        let feeds: Vec<_> = p
            .streams
            .iter()
            .enumerate()
            .filter_map(|(j, s)| (p.units[s.from].kind == Kind::Feed).then_some(j))
            .collect();
        let Some(&first) = feeds.first() else {
            ui.label("Connect a feed stream to enter its composition.");
            return;
        };
        let mut j = self.feed.filter(|i| feeds.contains(i)).unwrap_or(first);
        ui.horizontal(|ui| {
            ComboBox::from_id_salt("feed")
                .selected_text(&p.streams[j].tag)
                .show_ui(ui, |ui| {
                    for &i in &feeds {
                        let s = &p.streams[i];
                        ui.selectable_value(
                            &mut j,
                            i,
                            format!("{}  /  {}", p.units[s.from].tag, s.tag),
                        );
                    }
                });
            if self.tab != 4
                && (ui
                    .selectable_value(&mut self.mole, false, "Mass %")
                    .changed()
                    | ui.selectable_value(&mut self.mole, true, "Mole %")
                        .changed())
            {
                self.feed = None;
            }
            if ui.button("Reload feed").clicked() {
                self.feed = None;
            }
            if ui.button("Clear entries").clicked() {
                self.feed = Some(j);
                self.amounts = [0.; N];
            }
        });
        if std::mem::take(&mut self.reload) {
            self.feed = None;
        }
        if self.tab == 4 {
            self.concentration(ui, p, j);
            return;
        }
        let s = &mut p.streams[j];
        if self.feed != Some(j) {
            if self.mole && !p.data.molar(s.mix) {
                self.mole = false;
                self.message = "This feed contains a bulk material. Use mass percentages.".into();
            }
            self.amounts = if self.mole {
                convert(s.mix, true, p.data.mw)
            } else {
                s.mix
            }
            .map(|x| 100. * x);
            self.feed = Some(j);
        }
        ScrollArea::vertical()
            .id_salt("recipe")
            .max_height(300.)
            .show(ui, |ui| {
                Grid::new("amounts").striped(true).show(ui, |ui| {
                    for (k, name) in p.names.iter().enumerate() {
                        ui.label(name);
                        let enabled = !self.mole || p.data.mw[k] > 0.;
                        if ui
                            .add_enabled(
                                enabled,
                                DragValue::new(&mut self.amounts[k])
                                    .range(0.0..=100.)
                                    .suffix(" %")
                                    .max_decimals(7)
                                    .speed(0.1),
                            )
                            .changed()
                        {
                            self.message.clear();
                        }
                        if !enabled {
                            ui.weak("Mass only");
                        }
                        ui.end_row();
                    }
                });
            });
        let total: f64 = self.amounts.iter().sum();
        let ready =
            (total - 100.).abs() < 1e-6 && self.amounts[p.names.len()..].iter().all(|x| *x == 0.);
        ui.horizontal(|ui| {
            ui.colored_label(
                if ready { TEAL } else { RED },
                format!("Total  {total:.6} %"),
            );
            if ui
                .add_enabled(ready, Button::new("Apply to feed"))
                .clicked()
            {
                let w = self.amounts.map(|x| x / total);
                s.concentration = false;
                s.mix = if self.mole {
                    convert(w, false, p.data.mw)
                } else {
                    w
                };
                s.mole = self.mole;
                self.message = format!("Applied to {}", s.tag);
            }
        });
        ui.weak("Enter exactly 100%. Switching basis or feed reloads saved values.");
    }
}

fn lookup(name: &str) -> Result<(String, f64), String> {
    let encoded: String = name.bytes().map(|b| format!("%{b:02X}")).collect();
    let url=format!("https://pubchem.ncbi.nlm.nih.gov/rest/pug/compound/name/{encoded}/property/MolecularWeight,MolecularFormula/JSON");
    #[cfg(not(windows))]
    let mut cmd = std::process::Command::new("curl");
    #[cfg(windows)]
    let mut cmd = {
        use std::os::windows::process::CommandExt;
        let mut cmd = std::process::Command::new(
            PathBuf::from(std::env::var_os("SystemRoot").ok_or("Windows directory unavailable")?)
                .join("System32/curl.exe"),
        );
        cmd.creation_flags(0x08000000);
        cmd
    };
    let output = cmd
        .args([
            "-q",
            "-fsS",
            "--max-time",
            "10",
            "--max-filesize",
            "200000",
            &url,
        ])
        .output()
        .map_err(|_| "PubChem unavailable. Enter the properties manually.")?;
    let err = "No unique PubChem result. Check the name or enter the properties manually.";
    if !output.status.success() {
        return Err(err.into());
    }
    let json: serde_json::Value = serde_json::from_slice(&output.stdout).map_err(|_| err)?;
    let rows = json["PropertyTable"]["Properties"].as_array().ok_or(err)?;
    if rows.len() != 1 {
        return Err(err.into());
    }
    let r = &rows[0];
    let mw = r["MolecularWeight"]
        .as_str()
        .and_then(|x| x.parse::<f64>().ok())
        .filter(|x| *x > 0. && x.is_finite())
        .ok_or(err)?;
    Ok((r["MolecularFormula"].as_str().ok_or(err)?.into(), mw))
}
#[test]
#[ignore = "requires PubChem"]
fn live_lookup() {
    assert_eq!(lookup("acetone").unwrap().0, "C3H6O");
}
