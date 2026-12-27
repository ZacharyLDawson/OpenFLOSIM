//! Local WinUI palette adapted from code-leitianshuo/fluent-egui (theme.rs).
//! The reference targets eframe 0.35. Keep the app on a single egui version.
use eframe::egui::*;
use std::path::PathBuf;

pub const INK: Color32 = Color32::from_rgb(238, 241, 245);
pub const MUTED: Color32 = Color32::from_rgb(177, 186, 197);
pub const BLUE: Color32 = Color32::from_rgb(104, 193, 241);
pub const TEAL: Color32 = Color32::from_rgb(122, 210, 181);
pub const RED: Color32 = Color32::from_rgb(255, 137, 133);
pub const AMBER: Color32 = Color32::from_rgb(239, 188, 108);
pub const CANVAS: Color32 = Color32::from_rgb(24, 26, 30);
pub const CHROME: Color32 = Color32::from_rgb(32, 34, 38);
pub const PALE: Color32 = Color32::from_rgb(42, 45, 50);
pub const FIELD: Color32 = Color32::from_rgb(54, 58, 65);
pub const LINE: Color32 = Color32::from_rgb(74, 80, 88);
pub const ACTIVE: Color32 = Color32::from_rgb(42, 69, 87);
pub const BUTTON: Color32 = Color32::from_rgb(29, 104, 150);
pub const HEAVY: &str = "Segoe UI Semibold";
pub fn title(text: impl Into<String>) -> RichText {
    RichText::new(text)
        .family(FontFamily::Name(HEAVY.into()))
        .size(14.)
}

pub fn install(ctx: &Context) {
    let mut fonts = FontDefinitions::default();
    let dir = PathBuf::from(std::env::var_os("WINDIR").unwrap_or_else(|| "C:/Windows".into()))
        .join("Fonts");
    for (files, name, family) in [
        (&["segoeui.ttf"][..], "Segoe UI", FontFamily::Proportional),
        (
            &["seguisb.ttf", "segoeuib.ttf"][..],
            HEAVY,
            FontFamily::Name(HEAVY.into()),
        ),
        (
            &["CascadiaMono.ttf", "consola.ttf"][..],
            "Numbers",
            FontFamily::Monospace,
        ),
    ] {
        let mut chain = fonts
            .families
            .get(&family)
            .unwrap_or(&fonts.families[&FontFamily::Proportional])
            .clone();
        if let Some(bytes) = files.iter().find_map(|f| std::fs::read(dir.join(f)).ok()) {
            fonts
                .font_data
                .insert(name.into(), FontData::from_owned(bytes).into());
            chain.insert(0, name.into());
        }
        fonts.families.insert(family, chain);
    }
    ctx.set_fonts(fonts);
    ctx.set_theme(Theme::Dark);
    ctx.send_viewport_cmd(ViewportCommand::SetTheme(SystemTheme::Dark));
    let mut style = Style::default();
    for (key, size) in [
        (TextStyle::Button, 14.),
        (TextStyle::Body, 14.),
        (TextStyle::Monospace, 14.),
        (TextStyle::Small, 12.),
    ] {
        style.text_styles.get_mut(&key).unwrap().size = size;
    }
    style.text_styles.insert(
        TextStyle::Heading,
        FontId::new(18., FontFamily::Name(HEAVY.into())),
    );
    style.animation_time = 0.12;
    style.spacing.item_spacing = vec2(6., 5.);
    style.spacing.button_padding = vec2(8., 4.);
    style.spacing.interact_size = vec2(38., 25.);
    style.spacing.indent = 14.;
    style.spacing.scroll = style::ScrollStyle::solid();
    style.spacing.scroll.bar_width = 7.;
    style.spacing.window_margin = Margin::same(12);
    let mut v = Visuals::dark();
    v.text_options.font_hinting = true;
    v.weak_text_color = Some(MUTED);
    v.panel_fill = CHROME;
    v.window_fill = PALE;
    v.window_stroke = Stroke::new(1_f32, LINE);
    v.window_corner_radius = 6.into();
    v.menu_corner_radius = 4.into();
    v.extreme_bg_color = CANVAS;
    v.faint_bg_color = PALE;
    v.text_edit_bg_color = Some(CANVAS);
    v.hyperlink_color = BLUE;
    v.warn_fg_color = AMBER;
    v.error_fg_color = RED;
    v.selection.bg_fill = ACTIVE;
    v.selection.stroke = Stroke::new(1_f32, BLUE);
    let widgets = &mut v.widgets;
    for (widget, bg, edge, text) in [
        (&mut widgets.noninteractive, PALE, LINE, INK),
        (&mut widgets.inactive, FIELD, LINE, INK),
        (
            &mut widgets.hovered,
            Color32::from_rgb(65, 71, 80),
            MUTED,
            Color32::WHITE,
        ),
        (&mut widgets.active, ACTIVE, BLUE, INK),
        (&mut widgets.open, ACTIVE, BLUE, INK),
    ] {
        widget.bg_fill = bg;
        widget.weak_bg_fill = bg;
        widget.bg_stroke = Stroke::new(1_f32, edge);
        widget.fg_stroke = Stroke::new(1_f32, text);
        widget.expansion = 0.;
        widget.corner_radius = 3.into();
    }
    style.visuals = v;
    ctx.set_global_style(style);
}

pub fn dock(ui: &Ui) -> egui_dock::Style {
    let mut s = egui_dock::Style::from_egui(ui.style());
    s.main_surface_border_stroke = Stroke::NONE;
    s.dock_area_padding = Some(Margin::ZERO);
    s.separator.width = 4.;
    s.separator.extra_interact_width = 5.;
    s.separator.color_idle = LINE;
    s.separator.color_hovered = BLUE;
    s.separator.color_dragged = BLUE;
    s.tab_bar.bg_fill = CANVAS;
    s.tab_bar.height = 31.;
    s.tab_bar.hline_color = LINE;
    s.tab_bar.inner_margin = Margin::symmetric(3, 0);
    s.tab.tab_body.bg_fill = CHROME;
    s.tab.tab_body.inner_margin = Margin::ZERO;
    s.tab.tab_body.stroke = Stroke::NONE;
    s.tab.tab_body.corner_radius = CornerRadius::ZERO;
    s.tab.active.bg_fill = PALE;
    s.tab.active.text_color = INK;
    s.tab.active.outline_color = LINE;
    s.tab.focused.bg_fill = ACTIVE;
    s.tab.focused.text_color = INK;
    s.tab.focused.outline_color = BLUE;
    s.tab.inactive.bg_fill = CANVAS;
    s.tab.inactive.text_color = MUTED;
    s.tab.hovered.bg_fill = FIELD;
    s.tab.hovered.text_color = INK;
    s.tab.hline_below_active_tab_name = true;
    s
}

pub trait TickBox {
    fn tick_box(&mut self, checked: &mut bool, label: impl Into<String>) -> Response;
}

impl TickBox for Ui {
    fn tick_box(&mut self, checked: &mut bool, label: impl Into<String>) -> Response {
        const SIDE: f32 = 15.;
        self.scope(|ui| {
            // Preserve native label layout, keyboard input and accessibility.
            let style = ui.style_mut();
            style.spacing.icon_width = SIDE;
            style.spacing.icon_spacing = 6.;
            let widgets = &mut style.visuals.widgets;
            for widget in [
                &mut widgets.inactive,
                &mut widgets.hovered,
                &mut widgets.active,
            ] {
                widget.bg_fill = Color32::TRANSPARENT;
                widget.bg_stroke = Stroke::NONE;
                widget.fg_stroke = Stroke::NONE;
            }
            let response = ui.checkbox(checked, RichText::new(label.into()).color(INK));
            if ui.is_rect_visible(response.rect) {
                let centre = response.rect.left_center() + vec2(SIDE * 0.5, 0.);
                let rect = Rect::from_center_size(centre, Vec2::splat(SIDE));
                let highlighted = response.hovered() || response.has_focus();
                let edge = if highlighted {
                    BLUE
                } else {
                    Color32::from_rgb(110, 120, 133)
                };
                let fill = if *checked {
                    Color32::from_rgb(58, 75, 90)
                } else {
                    PALE
                };
                let painter = ui.painter();
                painter.rect(rect, 3., fill, Stroke::new(1., edge), StrokeKind::Inside);
                if *checked {
                    let tick = [
                        centre + vec2(-4., 0.),
                        centre + vec2(-1.25, 2.75),
                        centre + vec2(4., -2.75),
                    ];
                    painter.add(Shape::line(tick.to_vec(), Stroke::new(1.8, INK)));
                }
            }
            response
        })
        .inner
    }
}
