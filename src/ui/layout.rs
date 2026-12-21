//! Bound the two columns as one unit. All measurements are in logical points.
use super::*;

const CANVAS: Color32 = Color32::from_rgb(10, 10, 12);
const OUTLINE: Color32 = Color32::from_rgb(67, 67, 73);
const FOOTER: f32 = 76.;
const PAGE_HEIGHT: f32 = 632.;
const MIN_WIDTH: f32 = 852.;
const MIN_HEIGHT: f32 = 500.;
const MAX_WIDTH: f32 = 1204.;
const MAX_HEIGHT: f32 = 800.;

fn bounds(view: Rect) -> Rect {
    let inset = vec2(
        ((view.width() - 1040.) * 0.12).clamp(0., 14.),
        ((view.height() - 720.) * 0.2).clamp(0., 14.),
    );
    let available = view.shrink2(inset);
    let size = vec2(
        available.width().clamp(MIN_WIDTH, MAX_WIDTH),
        available.height().clamp(MIN_HEIGHT, MAX_HEIGHT),
    );
    let pos = view.min + ((view.size() - size) * 0.5).max(Vec2::ZERO).floor();
    Rect::from_min_size(pos, size)
}

impl Hub {
    pub(super) fn workspace(&mut self, ctx: &Context) {
        CentralPanel::default()
            .frame(Frame::NONE.fill(CANVAS))
            .show(ctx, |ui| {
                let view = ui.available_rect_before_wrap();
                let frame = bounds(view);
                // The outer scrollbars are only needed if the desktop is smaller than
                // the minimum layout, e.g. after changing monitors at high zoom.
                let overflow = [view.width() < frame.width(), view.height() < frame.height()];
                if overflow.iter().any(|b| *b) {
                    ScrollArea::new(overflow)
                        .id_salt("small-window")
                        .auto_shrink([false, false])
                        .show(ui, |ui| {
                            let (r, _) = ui.allocate_exact_size(frame.size(), Sense::hover());
                            self.draw_workspace(ui, r, 0);
                        });
                } else {
                    let radius = ((frame.left() - view.left()).min(frame.top() - view.top()) * 2.)
                        .clamp(0., 12.) as u8;
                    self.draw_workspace(ui, frame, radius);
                }
            });
    }

    fn draw_workspace(&mut self, ui: &mut Ui, frame: Rect, radius: u8) {
        let p = ui.painter().clone();
        let height = frame.height();
        let compact = frame.width() < 940.;
        let sidebar = if compact { 204. } else { 224. };
        let padding = if compact { 26. } else { 40. };
        let width = frame.width() - sidebar - 2. * padding;
        let origin = frame.min + vec2(sidebar + padding, 0.);
        let nav = Rect::from_min_size(frame.min, vec2(sidebar, height));
        p.rect_filled(frame, radius, BG);
        p.rect_filled(
            nav,
            CornerRadius {
                nw: radius,
                sw: radius,
                ..Default::default()
            },
            SIDE,
        );
        ui.scope_builder(UiBuilder::new().max_rect(nav), |ui| {
            ui.set_clip_rect(nav.intersect(ui.clip_rect()));
            self.sidebar(ui, nav.min, sidebar, height)
        });

        let body = Rect::from_min_max(pos2(nav.right(), frame.top()), frame.max - vec2(0., FOOTER));
        ui.scope_builder(UiBuilder::new().max_rect(body), |ui| {
            ui.set_clip_rect(body.intersect(ui.clip_rect()));
            // The inventory has its own scrolling list and adapts to the full window.
            if self.page == Page::Devices {
                self.devices(ui, origin, width, height);
            } else if body.height() < PAGE_HEIGHT {
                let scroll = &mut ui.spacing_mut().scroll;
                scroll.floating = false;
                scroll.bar_width = 5.;
                scroll.bar_outer_margin = 4.;
                ScrollArea::vertical()
                    .id_salt(("settings-body", std::mem::discriminant(&self.page)))
                    .max_height(body.height())
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        let (r, _) = ui.allocate_exact_size(
                            vec2(ui.available_width(), PAGE_HEIGHT),
                            Sense::hover(),
                        );
                        self.draw_page(ui, r.min + vec2(padding, 0.), width, height);
                    });
            } else {
                self.draw_page(ui, origin, width, height);
            }
        });
        let footer = Rect::from_min_max(body.left_bottom(), frame.max);
        ui.scope_builder(UiBuilder::new().max_rect(footer), |ui| {
            ui.set_clip_rect(footer.expand(1.).intersect(ui.clip_rect()));
            match self.page {
                Page::Mouse | Page::Headset => self.device_actions(ui, origin, width, height),
                Page::Hero => self.hero_actions(ui, origin, width, height),
                Page::Extra(k) => self.light_actions(ui, origin, width, height, k),
                _ => {}
            }
            self.status(ui, origin, width, height);
        });
        p.rect_stroke(
            frame,
            radius,
            Stroke::new(1_f32, OUTLINE),
            StrokeKind::Inside,
        );
    }

    fn draw_page(&mut self, ui: &mut Ui, o: Pos2, w: f32, h: f32) {
        match self.page {
            Page::Mouse | Page::Headset => self.device(ui, o, w),
            Page::Hero => self.g403(ui, o, w),
            Page::Extra(k) => self.extra(ui, o, w, k),
            Page::Settings => self.settings(ui, o, w, h),
            Page::Devices => return,
        }
        self.quick_row(ui, o);
    }
}
