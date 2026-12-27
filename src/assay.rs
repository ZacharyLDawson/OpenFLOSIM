use super::*;

const API_SOURCE: &str = "https://www.eia.gov/tools/glossary/index.php?id=API_gravity";
const TBP_SOURCE: &str = "https://courses.ems.psu.edu/fsc432/node/611";

fn api_gravity(sg: f64) -> Option<f64> {
    let api = 141.5 / sg - 131.5;
    (sg.is_finite() && sg > 0. && api.is_finite()).then_some(api)
}

#[derive(Clone, Copy)]
struct Point {
    percent: f64,
    temperature: f64,
}

fn curve(text: &str) -> Result<Vec<Point>, String> {
    let mut points = Vec::<Point>::new();
    let mut first = true;
    for (index, line) in text.trim_start_matches('\u{feff}').lines().enumerate() {
        let n = index + 1;
        if line.trim().is_empty() {
            continue;
        }
        let mut fields = line.split([',', ';', '\t']).map(str::trim);
        let (Some(vol), Some(temp), None) = (fields.next(), fields.next(), fields.next()) else {
            return Err(format!("Row {n} needs two columns, volume % then °C."));
        };
        if first {
            first = false;
            if vol.to_lowercase().contains("vol")
                && ["temp", "tbp", "°c"]
                    .iter()
                    .any(|k| temp.to_lowercase().contains(k))
            {
                continue;
            }
        }
        let (Ok(percent), Ok(temperature)) = (
            vol.trim_end_matches('%').trim().parse::<f64>(),
            temp.parse::<f64>(),
        ) else {
            return Err(format!(
                "Check both numbers on row {n}. Use decimal points."
            ));
        };
        if !(0.0..=100.).contains(&percent) || !temperature.is_finite() || temperature <= -273.15 {
            return Err(format!(
                "Row {n} needs 0–100 vol % and a temperature above absolute zero."
            ));
        }
        if points
            .last()
            .is_some_and(|p| p.percent >= percent || p.temperature >= temperature)
        {
            return Err(format!("Both columns must increase strictly at row {n}."));
        }
        points.push(Point {
            percent,
            temperature,
        });
    }
    if points.len() < 2 {
        return Err("Enter two or more measured points.".into());
    }
    Ok(points)
}

fn cut_points(points: &[Point], limits: &str) -> Result<Vec<Point>, String> {
    let mut result = Vec::<Point>::new();
    for field in limits.split([',', ';', '\t']) {
        let Ok(t) = field.trim().parse::<f64>() else {
            return Err("Enter cut temperatures separated by commas.".into());
        };
        if result.last().is_some_and(|p| t <= p.temperature) {
            return Err("List cut temperatures in strictly increasing order.".into());
        }
        let Some(pair) = points
            .windows(2)
            .find(|w| (w[0].temperature..=w[1].temperature).contains(&t))
        else {
            return Err(format!(
                "Cut {t} °C is outside the assay. No extrapolation."
            ));
        };
        let (a, b) = (pair[0], pair[1]);
        let fraction = (t - a.temperature) / (b.temperature - a.temperature);
        let percent = a.percent + fraction * (b.percent - a.percent);
        result.push(Point {
            percent,
            temperature: t,
        });
    }
    Ok(result)
}

fn yields(cuts: &[Point], flow: f64) -> Vec<(String, f64, f64)> {
    let mut start = 0.;
    let mut lower = None;
    let mut rows = Vec::new();
    for cut in cuts {
        let label = match lower {
            None => format!("Up to {}", cut.temperature),
            Some(t) => format!("{t} to {}", cut.temperature),
        };
        let percent = cut.percent - start;
        rows.push((label, percent, percent / 100. * flow));
        start = cut.percent;
        lower = Some(cut.temperature);
    }
    if let Some(t) = lower {
        rows.push((
            format!("Above {t}"),
            100. - start,
            (100. - start) / 100. * flow,
        ));
    }
    rows
}

#[derive(Default)]
pub struct Panel {
    pub open: bool,
    sg: String,
    flow: String,
    data: String,
    limits: String,
}

impl Panel {
    pub fn show(&mut self, ctx: &Context) {
        if !self.open {
            return;
        }
        let mut visible = true;
        Window::new("Petroleum characterisation")
            .open(&mut visible)
            .default_width(620.)
            .vscroll(true)
            .show(ctx, |ui| self.inputs(ui));
        self.open = visible;
    }
    fn inputs(&mut self, ui: &mut Ui) {
        heading(ui, "Bulk gravity");
        ui.horizontal_wrapped(|ui| {
            ui.label("Specific gravity at 60 °F / 60 °F");
            ui.add(TextEdit::singleline(&mut self.sg).desired_width(86.));
            if let Some(api) = self.sg.trim().parse().ok().and_then(api_gravity) {
                ui.strong(format!("{api:.2} °API"));
            } else if !self.sg.is_empty() {
                ui.colored_label(RED, "Enter a positive number.");
            }
        });
        ui.weak("°API = 141.5 / SG − 131.5. Gravity is independent of volume yields.");
        ui.separator();
        heading(ui, "True boiling point curve");
        ui.label("Paste cumulative volume distilled (%) and TBP (°C) as CSV or tab-separated rows. Use the same volume reference conditions for the feed.");
        ScrollArea::vertical()
            .id_salt("tbp_data")
            .max_height(140.)
            .show(ui, |ui| {
                ui.add(
                    TextEdit::multiline(&mut self.data)
                        .desired_width(f32::INFINITY)
                        .desired_rows(4)
                        .code_editor()
                        .hint_text("vol_percent,temp_C"),
                );
            });
        ui.horizontal_wrapped(|ui| {
            ui.label("Cuts (°C)");
            ui.add(
                TextEdit::singleline(&mut self.limits)
                    .desired_width(220.)
                    .hint_text("Comma-separated limits"),
            );
            ui.label("Feed (m³/h)");
            ui.add(
                TextEdit::singleline(&mut self.flow)
                    .desired_width(90.)
                    .hint_text("Optional"),
            );
        });
        if !self.data.trim().is_empty() {
            if let Err(problem) = self.results(ui) {
                ui.colored_label(RED, problem);
            }
        }
        ui.separator();
        ui.weak("Session only. Linear interpolation within the measured range. Yields assume ideal, sharp cuts and volume closure. The final bin includes residue.");
        ui.horizontal_wrapped(|ui| {
            ui.hyperlink_to("EIA • API gravity", API_SOURCE);
            ui.hyperlink_to("Penn State • TBP cut yields", TBP_SOURCE);
        });
    }

    fn results(&self, ui: &mut Ui) -> Result<(), String> {
        let points = curve(&self.data)?;
        let cuts = cut_points(&points, &self.limits);
        plot(ui, &points, cuts.as_deref().unwrap_or_default());
        let cuts = cuts?;
        let flow = if self.flow.trim().is_empty() {
            None
        } else {
            Some(
                self.flow
                    .trim()
                    .parse::<f64>()
                    .ok()
                    .filter(|v| v.is_finite() && *v >= 0.)
                    .ok_or("Enter a non-negative feed volume rate.")?,
            )
        };
        let mut csv = String::from("Range_C,Yield_vol_percent,Flow_m3_per_h\n");
        Grid::new("tbp_results")
            .striped(true)
            .min_col_width(125.)
            .show(ui, |ui| {
                ui.strong("Range (°C)");
                ui.strong("Yield (vol %)");
                ui.strong("Flow (m³/h)");
                ui.end_row();
                for (label, yield_pct, rate) in yields(&cuts, flow.unwrap_or(0.)) {
                    csv.push_str(&format!(
                        "{label},{yield_pct},{}\n",
                        flow.map(|_| rate.to_string()).unwrap_or_default()
                    ));
                    ui.label(label);
                    ui.label(format!("{yield_pct:.3}"));
                    ui.label(flow.map_or_else(|| "—".into(), |_| format!("{rate:.3}")));
                    ui.end_row();
                }
            });
        if ui.button("Copy yields as CSV").clicked() {
            ui.ctx().copy_text(csv);
        }
        Ok(())
    }
}

fn plot(ui: &mut Ui, points: &[Point], cuts: &[Point]) {
    let (bounds, _) =
        ui.allocate_exact_size(vec2(ui.available_width().max(280.), 166.), Sense::hover());
    let rect = Rect::from_min_max(bounds.min + vec2(74., 14.), bounds.max - vec2(22., 28.));
    let low = points[0].temperature;
    let high = points[points.len() - 1].temperature;
    let pos = |pct: f64, t: f64| {
        pos2(
            rect.left() + rect.width() * (pct / 100.) as f32,
            rect.bottom() - rect.height() * ((t - low) / (high - low)) as f32,
        )
    };
    let p = ui.painter();
    for i in 0..=4 {
        let t = low + (high - low) * i as f64 / 4.;
        let x = i as f64 * 25.;
        p.line_segment([pos(0., t), pos(100., t)], Stroke::new(1_f32, LINE));
        p.text(
            pos(0., t) - vec2(5., 0.),
            Align2::RIGHT_CENTER,
            format!("{t:.1} °C"),
            FontId::proportional(12.),
            INK,
        );
        p.text(
            pos(x, low) + vec2(0., 5.),
            Align2::CENTER_TOP,
            format!("{x:.0}%"),
            FontId::proportional(12.),
            INK,
        );
    }
    for pt in cuts {
        p.add(Shape::line(
            vec![
                pos(0., pt.temperature),
                pos(pt.percent, pt.temperature),
                pos(pt.percent, low),
            ],
            Stroke::new(1_f32, BLUE),
        ));
    }
    let curve: Vec<_> = points
        .iter()
        .map(|s| pos(s.percent, s.temperature))
        .collect();
    for &pt in &curve {
        p.circle_filled(pt, 2.8, TEAL);
    }
    p.add(Shape::line(curve, Stroke::new(2_f32, TEAL)));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn gravity_reference() {
        assert_eq!(api_gravity(1.), Some(10.));
        assert!(api_gravity(0.).is_none());
        assert!(api_gravity(f64::INFINITY).is_none());
    }

    #[test]
    fn partial_assay_with_residue() {
        let p = curve("vol_percent,temp_C\n5,100\n45,200\n85,400").unwrap();
        let c = cut_points(&p, "150,200,300").unwrap();
        let rows = yields(&c, 200.);
        assert_eq!(
            rows.iter().map(|r| r.1).collect::<Vec<_>>(),
            vec![25., 20., 20., 35.]
        );
        assert_eq!(rows.iter().map(|r| r.2).sum::<f64>(), 200.);
        assert!(cut_points(&p, "50").is_err());
        assert!(cut_points(&p, "150,150").is_err());
    }

    #[test]
    fn invalid_assays() {
        assert!(curve("5%\t30\n20%\t60").is_ok());
        for text in [
            "5,30\n5,60",
            "10,30\n20,15",
            "10,30\n101,60",
            "5,40\n15,NaN",
            "0,30\n5,30",
        ] {
            assert!(curve(text).is_err());
        }
    }
}
