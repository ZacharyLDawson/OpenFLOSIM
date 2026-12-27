use super::*;
use egui_dock::{DockArea, DockState, NodeIndex, TabViewer};
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, Eq, PartialEq, Hash, Serialize, Deserialize)]
pub enum Pane {
    Equipment,
    Project,
    Pfd,
    Bfd,
    Pid,
    Properties,
    Results,
    Workbook,
    History,
}
use Pane::*;
const PANES: [Pane; 9] = [
    Equipment, Project, Pfd, Bfd, Pid, Properties, Results, Workbook, History,
];
impl Pane {
    pub fn view(i: usize) -> Self {
        [Pfd, Bfd, Pid][i]
    }
    fn label(self) -> &'static str {
        match self {
            Equipment => "Equipment",
            Project => "Project",
            Pfd => "Flowsheet · PFD",
            Bfd => "BFD",
            Pid => "P&ID",
            Properties => "Properties",
            Results => "Results & messages",
            Workbook => "Stream workbook",
            History => "Resolved",
        }
    }
    fn drawing(self) -> bool {
        matches!(self, Pfd | Bfd | Pid)
    }
    fn place(self, tree: &mut DockState<Pane>) {
        if let Some(path) = tree.find_tab(&self) {
            let _ = tree.set_active_tab(path);
            if let Ok(leaf) = tree.leaf_mut(path.node_path()) {
                leaf.collapsed = false;
                leaf.tab_bar_hidden = false;
            }
            return;
        }
        let group: &[Pane] = match self {
            Pfd | Bfd | Pid => &[Pfd, Bfd, Pid],
            Results | Workbook | History => &[Results, Workbook, History],
            _ => &[],
        };
        if let Some(path) = group.iter().find_map(|t| tree.find_tab(t)) {
            if let Ok(leaf) = tree.leaf_mut(path.node_path()) {
                leaf.append_tab(self);
                leaf.collapsed = false;
                leaf.tab_bar_hidden = false;
            }
            return;
        }
        let anchor = tree
            .find_main_surface_tab(&Pfd)
            .map_or(NodeIndex::root(), |x| x.0);
        let side = |t: &DockState<Pane>, s: Pane| t.find_main_surface_tab(&s).map(|x| x.0);
        let project = side(tree, Project);
        let equipment = side(tree, Equipment);
        match self {
            Equipment if project.is_some() => {
                tree.main_surface_mut()
                    .split_above(project.unwrap(), 0.6, vec![self])
            }
            Project if equipment.is_some() => {
                tree.main_surface_mut()
                    .split_below(equipment.unwrap(), 0.6, vec![self])
            }
            Equipment | Project => tree.main_surface_mut().split_left(anchor, 0.24, vec![self]),
            Properties => tree
                .main_surface_mut()
                .split_right(anchor, 0.68, vec![self]),
            _ => tree
                .main_surface_mut()
                .split_below(NodeIndex::root(), 0.75, vec![self]),
        };
    }
}
fn initial() -> DockState<Pane> {
    let mut tree = DockState::new(vec![Pfd, Bfd, Pid]);
    let t = tree.main_surface_mut();
    let [top, _] = t.split_below(NodeIndex::root(), 0.80, vec![Results, Workbook, History]);
    let [middle, left] = t.split_left(top, 0.18, vec![Equipment]);
    t.split_right(middle, 0.705, vec![Properties]);
    t.split_below(left, 0.65, vec![Project]);
    tree
}
fn load_tree(bytes: &[u8]) -> Option<DockState<Pane>> {
    // A new or hidden leaf can have Rect::NOTHING. JSON represents those
    // infinite x/y bounds as null. DockArea recalculates them on first paint.
    fn fix_bounds(v: &mut serde_json::Value) {
        match v {
            serde_json::Value::Array(a) => a.iter_mut().for_each(fix_bounds),
            serde_json::Value::Object(o) => {
                for (key, value) in o {
                    if matches!(key.as_str(), "x" | "y") && value.is_null() {
                        *value = 0.into();
                    } else {
                        fix_bounds(value);
                    }
                }
            }
            _ => {}
        }
    }
    let mut value = serde_json::from_slice(bytes).ok()?;
    fix_bounds(&mut value);
    let tree: DockState<Pane> = serde_json::from_value(value).ok()?;
    tree.find_main_surface_tab(&Pfd)?;
    tree.iter_leaves()
        .all(|(_, n)| n.active.0 < n.tabs.len())
        .then_some(())?;
    Some(tree)
}
#[derive(Default)]
pub struct LayoutState {
    tree: Option<DockState<Pane>>,
    pub full: Option<Pane>,
    pub reveal: Option<Pane>,
    pub hide: Option<Pane>,
    pub pop: Option<Pane>,
    pub restore: bool,
    save_on_release: bool,
    stored: Vec<u8>,
    cameras: [Option<(Vec2, f32)>; 3],
}
impl LayoutState {
    pub fn contains_panel(&self, pane: Pane) -> bool {
        self.tree
            .as_ref()
            .is_none_or(|tree| tree.find_tab(&pane).is_some())
    }
}
impl App {
    pub fn pane_menu(&mut self, ui: &mut Ui) {
        ui.menu_button("Panels", |ui| {
            ui.strong("Show or hide panels");
            for pane in PANES {
                if pane == Pfd {
                    ui.separator();
                    if ui.button("Focus flowsheet (PFD)").clicked() {
                        self.dock.reveal = Some(Pfd);
                        ui.close();
                    }
                    continue;
                }
                let mut shown = self.dock.contains_panel(pane);
                if ui.tick_box(&mut shown, pane.label()).changed() {
                    if shown {
                        self.dock.reveal = Some(pane);
                    } else {
                        self.dock.hide = Some(pane);
                    }
                    ui.close();
                }
            }
            ui.separator();
            if ui.button("Reset layout").clicked() {
                self.dock.restore = true;
                ui.close();
            }
        })
        .response
        .on_hover_text("Show a panel or restore the default layout");
    }
    pub fn switch_view(&mut self, i: usize) {
        if self.view != i {
            self.dock.cameras[self.view] = Some((self.origin, self.z));
            self.view = i;
            if let Some((o, z)) = self.dock.cameras[i] {
                self.origin = o;
                self.z = z;
            } else {
                self.fit = true;
            }
            self.ribbon.active_note = None;
            self.ribbon.placing_note = false;
            self.drag = None;
            self.wire = None;
        }
    }
    pub fn workbench(&mut self, root: &mut Ui) {
        let file = recent_path().with_file_name("dock-v1.json");
        let mut tree = self.dock.tree.take().unwrap_or_else(|| {
            std::fs::read(&file)
                .ok()
                .and_then(|bytes| load_tree(&bytes))
                .unwrap_or_else(initial)
        });
        if self.dock.restore {
            tree = initial();
            self.dock = LayoutState::default();
            self.switch_view(0);
            self.fit = true;
            self.dock.save_on_release = true;
        }
        if let Some(tab) = self.dock.hide.take() {
            if let Some(path) = tree.find_tab(&tab) {
                let _ = tree.remove_tab(path);
                self.dock.full = None;
                self.dock.save_on_release = true;
            }
        }
        if let Some(tab) = self.dock.reveal.take() {
            self.dock.full = None;
            if tab.drawing() {
                self.switch_view(match tab {
                    Bfd => 1,
                    Pid => 2,
                    _ => 0,
                });
            }
            tab.place(&mut tree);
            self.dock.save_on_release = true;
        }
        if let Some(tab) = self.dock.pop.take() {
            self.dock.full = None;
            tab.place(&mut tree);
            if let Some(src) = tree.find_tab(&tab) {
                if src.surface.is_main() {
                    let size = vec2(410., 515.).min(root.available_size());
                    tree.detach_tab(src, Rect::from_center_size(root.max_rect().center(), size));
                }
            }
            self.dock.save_on_release = true;
        }
        if let Some(pane) = self.dock.full {
            root.horizontal(|ui| {
                ui.strong(pane.label());
                if ui.button("Restore layout").clicked() || ui.input(|i| i.key_pressed(Key::Escape))
                {
                    self.dock.full = None;
                    self.fit = true;
                }
            });
            self.pane(root, pane);
        } else {
            if let Some(tab) = tree.find_tab(&Pane::view(self.view)) {
                if let Ok(leaf) = tree.leaf(tab.node_path()) {
                    let active = leaf.tabs[leaf.active.0];
                    if active.drawing() {
                        self.switch_view(match active {
                            Bfd => 1,
                            Pid => 2,
                            _ => 0,
                        });
                    }
                }
            } else {
                self.switch_view(0);
                Pfd.place(&mut tree);
            }
            let style = theme::dock(root);
            DockArea::new(&mut tree)
                .style(style)
                .show_close_buttons(true)
                .show_leaf_collapse_buttons(true)
                .show_leaf_close_all_buttons(false)
                .show_inside(root, self);
        }
        if root.input(|i| i.pointer.any_released()) || self.dock.save_on_release {
            // Layout only, independent of process data and Undo.
            if let Ok(bytes) = serde_json::to_vec(&tree) {
                if self.dock.stored != bytes && write_file(&file, &bytes).is_ok() {
                    self.dock.stored = bytes;
                }
            }
            self.dock.save_on_release = false;
        }
        self.dock.tree = Some(tree);
    }
    fn pane(&mut self, ui: &mut Ui, pane: Pane) {
        ui.push_id(pane, |ui| {
            if pane.drawing() {
                let i = match pane {
                    Pfd => 0,
                    Bfd => 1,
                    _ => 2,
                };
                if i != self.view
                    && ui.rect_contains_pointer(ui.max_rect())
                    && ui.input(|i| i.pointer.any_pressed() || i.smooth_scroll_delta.y != 0.)
                {
                    self.switch_view(i);
                }
                if i == self.view {
                    self.canvas(ui);
                } else {
                    let d = diagram(&self.p, &self.r, i, !self.hide_values);
                    let rect = ui.max_rect();
                    let b = d.bounds();
                    let z = (rect.width() / b.width())
                        .min(rect.height() / b.height())
                        .clamp(0.1, 1.6);
                    d.paint(
                        &ui.painter_at(rect),
                        rect.center() - b.center().to_vec2() * z,
                        z,
                    );
                }
                return;
            }
            Frame::new().inner_margin(7).show(ui, |ui| match pane {
                Equipment => self.palette(ui),
                Project => self.explorer(ui),
                Properties => self.property_body(ui),
                Results | Workbook | History => self.console(ui, pane),
                _ => {}
            });
        });
    }
}
impl TabViewer for App {
    type Tab = Pane;
    fn id(&mut self, tab: &mut Pane) -> Id {
        Id::unique(("workbench", *tab))
    }
    fn title(&mut self, tab: &mut Pane) -> WidgetText {
        if *tab == Results && !self.r.issues.is_empty() {
            return format!("Results & messages ({})", self.r.issues.len()).into();
        }
        tab.label().into()
    }
    fn is_closeable(&self, tab: &Pane) -> bool {
        *tab != Pfd
    }
    fn allowed_in_windows(&self, tab: &mut Pane) -> bool {
        *tab != Pfd
    }
    fn scroll_bars(&self, _: &Pane) -> [bool; 2] {
        [false, false]
    }
    fn ui(&mut self, ui: &mut Ui, tab: &mut Pane) {
        self.pane(ui, *tab);
    }
    fn on_tab_button(&mut self, tab: &mut Pane, response: &Response) {
        if response.clicked() && tab.drawing() {
            self.switch_view(match tab {
                Bfd => 1,
                Pid => 2,
                _ => 0,
            });
        }
        if response.double_clicked() {
            self.dock.full = Some(*tab);
            self.fit = true;
        }
        response
            .clone()
            .on_hover_text("Drag to dock • Double-click to maximise");
    }
    fn context_menu(&mut self, ui: &mut Ui, tab: &mut Pane, _: egui_dock::NodePath) {
        if ui.button("Maximise panel").clicked() {
            self.dock.full = Some(*tab);
            self.fit = true;
            ui.close();
        }
        if *tab != Pfd && ui.button("Float panel").clicked() {
            self.dock.pop = Some(*tab);
            ui.close();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn close_and_reopen_every_optional_panel() {
        let mut tree = initial();
        for pane in PANES.into_iter().filter(|p| *p != Pfd) {
            let path = tree.find_tab(&pane).unwrap();
            tree.remove_tab(path);
            assert!(tree.find_tab(&pane).is_none());
            pane.place(&mut tree);
            pane.place(&mut tree);
            assert_eq!(
                tree.iter_leaves()
                    .flat_map(|(_, n)| &n.tabs)
                    .filter(|&&p| p == pane)
                    .count(),
                1
            );
        }
    }

    #[test]
    fn dock_persistence_keeps_closed_tabs_and_active_diagram() {
        let mut tree = initial();
        tree.remove_tab(tree.find_tab(&Workbook).unwrap());
        Pid.place(&mut tree);
        let bytes = serde_json::to_vec(&tree).unwrap();
        let loaded = load_tree(&bytes).unwrap();
        assert!(loaded.find_tab(&Workbook).is_none());
        let leaf = loaded
            .leaf(loaded.find_tab(&Pid).unwrap().node_path())
            .unwrap();
        assert_eq!(leaf.tabs[leaf.active.0], Pid);
    }
}
