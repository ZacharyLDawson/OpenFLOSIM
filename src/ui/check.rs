//! Optional native visual regression run. Only enabled by the ui-check feature
//! and OPENFLOSIM_UI_CHECK. Captures the wgpu surface, never the desktop.
use crate::*;
use std::time::Instant;

pub fn size() -> Option<[f32; 2]> {
    match std::env::var("OPENFLOSIM_UI_CHECK").ok()?.as_str() {
        "720" => Some([1280., 720.]),
        "1080" => Some([1920., 1080.]),
        _ => None,
    }
}
#[derive(Default)]
pub struct Check {
    pub disclosure: Option<bool>,
    last: Option<Instant>,
    times: Vec<f64>,
    frame: usize,
}
impl App {
    pub fn check_frame(&mut self, ctx: &Context, frame: &eframe::Frame) {
        let Some(size) = size() else { return };
        if ctx.current_pass_index() != 0 {
            return;
        }
        // Use 600 measured frames. Allow enough frames for the window to
        // open fully, then capture screenshots after measurement.
        let k = self.probe.frame;
        self.probe.frame += 1;
        ctx.request_repaint();
        let out = std::env::current_exe()
            .unwrap()
            .parent()
            .unwrap()
            .join(format!("ui-{}", size[1]));
        let now = Instant::now();
        if (50..=650).contains(&k) {
            if let Some(last) = self.probe.last {
                self.probe
                    .times
                    .push(now.duration_since(last).as_secs_f64() * 1000.);
            }
            self.probe.last = Some(now);
            self.probe.disclosure = Some((k / 52) % 2 == 0);
        }
        if (10..=651).contains(&k) {
            self.studies.open = k < 651;
            let mut state = collapsing_header::CollapsingState::load_with_default_open(
                ctx,
                Id::unique("analysis").with("collapsing"),
                true,
            );
            state.set_open(k == 651 || (k / 75) % 2 == 0);
            state.store(ctx);
            if k >= 50 {
                let step = if k % 60 < 30 { 1. } else { -1. };
                self.origin.x += step;
                self.z += 0.002 * step;
            }
        }
        match k {
            0 => {
                self.advanced = true;
                self.selected = Some(Item::Unit(0));
                self.dock.restore = true;
            }
            651 => {
                self.fit = true;
                self.probe.disclosure = Some(true);
                let times = &mut self.probe.times;
                times.sort_by(f64::total_cmp);
                let info = frame.wgpu_render_state().map(|r| r.adapter.get_info());
                let msg = format!(
                    "{info:?}\n{} UI frame intervals, median {:.2} ms, p95 {:.2} ms, max {:.2} ms, {} over 33.33 ms",
                    times.len(),
                    times[times.len() / 2],
                    times[times.len() * 95 / 100],
                    times.last().unwrap(),
                    times.iter().filter(|x| **x > 1000. / 30.).count()
                );
                std::fs::write(out.with_extension("txt"), msg).unwrap();
            }
            703 => {
                self.ribbon.tab = 3;
                self.studies.open = true;
            }
            740 => {
                self.studies.open = false;
                self.fluids = true;
                self.materials.check_search();
            }
            846 => {
                self.fluids = false;
                self.dock.reveal = Some(Pane::Pid);
            }
            862 => self.dock.full = Some(Pane::Properties),
            877 => {
                self.dock.full = None;
                self.dock.pop = Some(Pane::Properties);
            }
            960 => {
                self.dock.restore = true;
                self.ribbon.tab = 2;

                self.running = false;
                self.paused = true;
            }
            965 => self.ribbon.placing_note = true,
            989 => self.dock.hide = Some(Pane::Equipment),
            991 => {
                assert!(!self.dock.contains_panel(Pane::Equipment));
                self.dock.reveal = Some(Pane::Equipment);
            }
            994 => assert!(self.dock.contains_panel(Pane::Equipment)),
            995 => {
                self.active = false;
                self.preview = Some(Box::new(Preview::build(4)));
                self.preview_view = 1;
            }
            1032 => self.preview_view = 2,
            1070 => self.preview_view = 0,
            1110 => ctx.send_viewport_cmd(ViewportCommand::Close),
            _ => {}
        }
        if [700, 735, 832, 858, 872, 945, 985, 1020, 1055, 1090].contains(&k) {
            let path = out.with_extension(format!("{k}.png"));
            ctx.request_screenshot(move |img| {
                image::save_buffer(
                    &path,
                    img.as_raw(),
                    img.width() as u32,
                    img.height() as u32,
                    image::ColorType::Rgba8,
                )
                .unwrap();
            });
        }
    }
}
