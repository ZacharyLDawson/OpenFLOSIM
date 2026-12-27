use super::*;

// Fixed classroom worksheet. All mass rates are in kg/h.
const FEED: f64 = 2400.0 * 1.0;
const SOLIDS: f64 = 2400.0 * 800.0 / 1_000_000.0;
const CAKE: f64 = SOLIDS / 0.20;
const FILTRATE: f64 = FEED - CAKE;

pub fn show(ui: &mut Ui, visible: &mut bool) {
    ui.horizontal(|ui| {
        ui.label(RichText::new("Rotary drum filter").size(20.).strong());
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            if ui.button("Back to preview").clicked() {
                *visible = false;
            }
        });
    });
    ui.label("Solved mass balance   /   All spores leave in the wet cake.");
    ui.add_space(6.);
    let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), 145.), Sense::hover());
    let p = ui.painter();
    p.rect_filled(rect, 3., Color32::from_rgb(246, 250, 253));
    p.rect_stroke(rect, 3., Stroke::new(1_f32, LINE), StrokeKind::Inside);
    let at = |x: f32, y: f32| rect.min + vec2(x * rect.width(), y);
    let label = |x, y, t: &str, c| {
        p.text(
            at(x, y),
            Align2::CENTER_CENTER,
            t,
            FontId::proportional(15.),
            c,
        );
    };
    let stroke = Stroke::new(1.6_f32, INK);
    p.arrow(at(0.245, 72.), vec2(rect.width() * 0.095, 0.), stroke);
    p.line_segment([at(0.54, 72.), at(0.61, 72.)], stroke);
    p.line_segment([at(0.61, 36.), at(0.61, 108.)], stroke);
    for y in [36., 108.] {
        p.arrow(at(0.61, y), vec2(rect.width() * 0.075, 0.), stroke);
    }
    let block = Rect::from_min_max(at(0.34, 43.), at(0.54, 101.));
    p.rect_filled(block, 3., PALE);
    p.rect_stroke(block, 3., stroke, StrokeKind::Inside);
    label(0.44, 72., "Drum filter", INK);
    label(0.13, 60., "Feed liquor", INK);
    label(0.13, 84., "2,400 L/h", BLUE);
    label(0.83, 23., "Wet cake · 20 wt%", INK);
    label(0.83, 46., &format!("{CAKE:.1} kg/h"), BLUE);
    label(0.83, 95., "Spore-free filtrate", INK);
    label(0.83, 118., &format!("{FILTRATE:.1} kg/h"), TEAL);
    heading(ui, "Calculation");
    Grid::new("filter_balance")
        .striped(true)
        .spacing(vec2(18., 7.))
        .show(ui, |ui| {
            for (name, expression, result) in [
                ("Feed", "2,400 L/h × 1 kg/L", FEED),
                ("Spores", "2,400 L/h × 800 mg/L ÷ 10⁶", SOLIDS),
                ("Wet cake", "1.92 kg/h ÷ 0.20", CAKE),
                ("Filtrate", "2,400 kg/h − 9.60 kg/h", FILTRATE),
            ] {
                ui.strong(name);
                ui.label(expression);
                ui.colored_label(TEAL, format!("{result:.2} kg/h"));
                ui.end_row();
            }
        });
    ui.add_space(8.);
    ui.label(
        RichText::new(format!("Filtrate flow   {FILTRATE:.1} kg/h"))
            .size(19.)
            .strong()
            .color(TEAL),
    );
    ui.label("The cake includes both spores and retained liquid. The feed density is 1 g/cm³, equivalent to 1 kg/L.");
}
#[test]
fn worksheet_totals() {
    assert!((FILTRATE - 2390.4).abs() < 1e-9);
    assert!((CAKE - SOLIDS - 7.68).abs() < 1e-9);
}
