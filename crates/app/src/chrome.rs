use crate::glass::{button, Kind};
use crate::motion::phase;
use crate::{icons, App, Fresh, Page};
use eframe::egui::*;

pub fn resize(ctx: &Context) {
    use viewport::ResizeDirection::*;
    let Some(p) = ctx.pointer_hover_pos() else { return };
    let r = ctx.content_rect();
    let side = |v: f32, max: f32| if v < 5. { -1 } else if v > max - 5. { 1 } else { 0 };
    let (direction, icon) = match (side(p.x, r.width()), side(p.y, r.height())) {
        (-1, -1) => (NorthWest, CursorIcon::ResizeNwSe),
        (1, 1) => (SouthEast, CursorIcon::ResizeNwSe),
        (1, -1) => (NorthEast, CursorIcon::ResizeNeSw),
        (-1, 1) => (SouthWest, CursorIcon::ResizeNeSw),
        (0, -1) => (North, CursorIcon::ResizeVertical),
        (0, 1) => (South, CursorIcon::ResizeVertical),
        (-1, 0) => (West, CursorIcon::ResizeHorizontal),
        (1, 0) => (East, CursorIcon::ResizeHorizontal),
        _ => return,
    };
    ctx.set_cursor_icon(icon);
    if ctx.input(|i| i.pointer.primary_pressed()) {
        ctx.send_viewport_cmd(ViewportCommand::BeginResize(direction));
    }
}

fn tool(ui: &mut Ui, name: &str, c: crate::look::Colors) -> bool {
    let (r, response) = ui.allocate_exact_size(vec2(38., 30.), Sense::click());
    let hover = ui.ctx().animate_bool_with_time(response.id.with("hover"), response.hovered(), ui.style().animation_time);
    let p = ui.painter();
    if hover > 0. {
        let fill = if name == "Close" { Color32::from_rgb(192, 45, 68) } else { c.hover };
        p.rect_filled(r.shrink(4. * (1. - hover)), 6, fill.gamma_multiply(hover));
    }
    let mid = r.center() - vec2(0., if response.is_pointer_button_down_on() { -1. } else { hover });
    let color = if name == "Close" && response.hovered() { Color32::WHITE } else { c.fg };
    let stroke = Stroke::new(1.5_f32, color);
    let line = |x, y, a, b| p.line_segment([mid + vec2(x, y), mid + vec2(a, b)], stroke);
    match name {
        "Close" => {
            line(-5., -5., 5., 5.);
            line(5., -5., -5., 5.);
        }
        "Minimize" => {
            line(-5., 0., 5., 0.);
        }
        _ => {
            p.rect_stroke(Rect::from_center_size(mid, Vec2::splat(10.)), 2, stroke, StrokeKind::Middle);
        }
    }
    response.widget_info(|| WidgetInfo::labeled(WidgetType::Button, true, name));
    response.on_hover_text(name).clicked()
}

fn row(ui: &mut Ui, r: Rect, add: impl FnOnce(&mut Ui)) {
    ui.scope_builder(UiBuilder::new().max_rect(r).layout(Layout::left_to_right(Align::Center)), |ui| {
        ui.spacing_mut().item_spacing.x = 5.;
        add(ui);
    });
}

impl App {
    pub fn chrome(&mut self, ui: &mut Ui, maximized: bool) {
        let ctx = ui.ctx().clone();
        let c = self.colors;
        let mut area = ui.available_rect_before_wrap();
        let title = Rect::from_min_size(area.min, vec2(area.width(), 46.));
        let drag = ui.interact(title, Id::new("drag"), Sense::click_and_drag());
        if drag.drag_started() {
            ctx.send_viewport_cmd(ViewportCommand::StartDrag);
        }
        if drag.double_clicked() {
            ctx.send_viewport_cmd(ViewportCommand::Maximized(!maximized));
        }
        row(ui, Rect::from_min_size(title.min + vec2(8., 0.), vec2(44., 46.)), |ui| {
            let icon = if self.sidebar { "PanelLeftClose" } else { "PanelLeftOpen" };
            if icons::button(ui, icon, "Sidebar", 16., c.dim).clicked() {
                self.sidebar = !self.sidebar;
            }
        });
        let name = &self.config.profiles[self.status.active.min(self.config.profiles.len() - 1)].name;
        ui.painter().text(title.center(), Align2::CENTER_CENTER, name, FontId::proportional(14.), c.fg);
        row(ui, Rect::from_min_max(pos2(title.right() - 190., title.top()), title.max), |ui| {
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if tool(ui, "Close", c) {
                    ctx.send_viewport_cmd(ViewportCommand::Close);
                }
                if tool(ui, if maximized { "Restore" } else { "Maximize" }, c) {
                    ctx.send_viewport_cmd(ViewportCommand::Maximized(!maximized));
                }
                if tool(ui, "Minimize", c) {
                    ctx.send_viewport_cmd(ViewportCommand::Minimized(true));
                }
                ui.add_space(6.);
                let tint = crate::motion::mix(c.dim, c.live, phase(&ctx, "power", self.config.on));
                if icons::button(ui, "Power", "Lights", 16., tint).clicked() {
                    self.config.on = !self.config.on;
                }
            });
        });
        area.min.y += 50.;
        area = area.shrink2(vec2(5., 0.));
        let status = Rect::from_min_max(pos2(area.left(), area.bottom() - 30.), area.max);
        row(ui, status.shrink2(vec2(10., 0.)), |ui| self.footer(ui));
        area.max.y -= 31.;
        let open = phase(&ctx, "sidebar", self.sidebar);
        let width = 218. * open;
        if open > 0. {
            let side = Rect::from_min_size(area.min - vec2(218. - width, 0.), vec2(210., area.height()));
            ui.scope_builder(UiBuilder::new().max_rect(side), |ui| {
                ui.set_clip_rect(area.with_max_x(area.left() + width));
                ui.set_opacity(open);
                self.show_sidebar(ui);
            });
        }
        area.min.x += width;
        self.show_page(ui, area);
    }

    fn footer(&mut self, ui: &mut Ui) {
        let c = self.colors;
        let text = |s: String| RichText::new(s).size(13.).color(c.dim);
        let count = self.devices.len();
        ui.label(text(match (self.status.scanning, count) {
            (true, _) => "Searching".into(),
            (_, 0) => "No devices".into(),
            (_, 1) => "1 device".into(),
            _ => format!("{count} devices"),
        }));
        if self.status.game.is_some() {
            ui.label(RichText::new("In game").size(13.).color(c.live));
        }
        if let Some(rival) = self.status.rivals.first() {
            ui.label(RichText::new(format!("{rival} is running")).size(13.).color(c.warn));
        }
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            ui.label(text(format!("v{}", env!("CARGO_PKG_VERSION"))));
            ui.add_space(10.);
            match &self.fresh {
                Fresh::Found(update) => {
                    let update = update.clone();
                    if button(ui, &format!("Update To {}", update.version), Kind::Main).clicked() {
                        self.download(&ui.ctx().clone(), update);
                    }
                }
                Fresh::Loading(part) => {
                    ui.label(text(format!("Updating {:.0}%", part * 100.)));
                }
                Fresh::Ready(file) => {
                    let file = file.clone();
                    if button(ui, "Restart To Update", Kind::Main).clicked() {
                        self.install(&file);
                    }
                }
                _ => {}
            }
        });
    }

    fn show_page(&mut self, ui: &mut Ui, area: Rect) {
        let ctx = ui.ctx().clone();
        let id = Id::new("page");
        let now = ctx.input(|i| i.time);
        let page = self.page as u8;
        let (last, since) = ctx.data(|d| d.get_temp::<(u8, f64)>(id)).unwrap_or((page, now - 1.));
        let since = if last == page { since } else { now };
        ctx.data_mut(|d| d.insert_temp(id, (page, since)));
        let time = ui.style().animation_time;
        let t = if time > 0. { crate::motion::smooth(((now - since) as f32 / (time * 1.5)).min(1.)) } else { 1. };
        if t < 1. {
            ctx.request_repaint();
        }
        let shifted = area.translate(vec2(0., 8. * (1. - t)));
        ui.scope_builder(UiBuilder::new().max_rect(shifted).id_salt(page), |ui| {
            ui.set_clip_rect(area.expand(2.));
            ui.set_opacity(t);
            if self.page == Page::Lights {
                return self.lights(ui, shifted);
            }
            ScrollArea::vertical().auto_shrink([false, false]).id_salt(page).show(ui, |ui| {
                let side = ((ui.available_width() - 860.) * 0.5).max(8.);
                Frame::new().inner_margin(Margin { left: side as i8, right: side as i8, top: 4, bottom: 16 }).show(ui, |ui| {
                    ui.spacing_mut().item_spacing.y = 8.;
                    match self.page {
                        Page::Sync => self.sync(ui),
                        Page::Devices => self.hardware(ui),
                        _ => self.settings(ui),
                    }
                });
            });
        });
    }
}
