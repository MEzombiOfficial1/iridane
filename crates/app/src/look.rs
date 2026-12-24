use crate::motion::{mix, phase};
use eframe::egui::*;
use std::sync::Arc;

#[derive(Clone, Copy)]
pub struct Colors {
    pub bg: Color32,
    pub fg: Color32,
    pub dim: Color32,
    pub accent: Color32,
    pub red: Color32,
    pub edge: Color32,
    pub bar: Color32,
    pub hover: Color32,
    pub live: Color32,
    pub warn: Color32,
}

impl Colors {
    pub fn new(light: bool) -> Self {
        let [bg, fg, dim, accent, red, edge, bar, hover, live, warn] = if light {
            [0xffffffu32, 0x24212c, 0x696576, 0x6944db, 0xbb2041, 0xdedce7, 0xf3f3f5, 0xe6e4ee, 0x1f8a4c, 0xa86500]
        } else {
            [0x101011, 0xf1f1f2, 0x929296, 0xdadade, 0xff818b, 0x28282a, 0x080809, 0x202022, 0x6fd39a, 0xf0b45c]
        }
        .map(|x| {
            let [_, r, g, b] = x.to_be_bytes();
            Color32::from_rgb(r, g, b)
        });
        Self { bg, fg, dim, accent, red, edge, bar, hover, live, warn }
    }

    pub fn animated(ctx: &Context, light: bool) -> Self {
        let t = phase(ctx, "theme", light);
        let (a, b) = (Self::new(false), Self::new(true));
        Self {
            bg: mix(a.bg, b.bg, t),
            fg: mix(a.fg, b.fg, t),
            dim: mix(a.dim, b.dim, t),
            accent: mix(a.accent, b.accent, t),
            red: mix(a.red, b.red, t),
            edge: mix(a.edge, b.edge, t),
            bar: mix(a.bar, b.bar, t),
            hover: mix(a.hover, b.hover, t),
            live: mix(a.live, b.live, t),
            warn: mix(a.warn, b.warn, t),
        }
    }

    pub fn card(&self) -> Color32 {
        mix(self.bg, self.hover, 0.45)
    }
}

pub fn apply(ctx: &Context, c: Colors, light: bool, reduced: bool) {
    let mut style = (*ctx.style()).clone();
    let mut v = if light { Visuals::light() } else { Visuals::dark() };
    v.override_text_color = Some(c.fg);
    v.weak_text_color = Some(c.dim);
    v.window_fill = c.bar;
    v.panel_fill = c.bg;
    v.hyperlink_color = c.accent;
    v.error_fg_color = c.red;
    v.extreme_bg_color = c.hover;
    v.widgets.inactive.bg_fill = c.hover;
    v.widgets.inactive.weak_bg_fill = Color32::TRANSPARENT;
    v.widgets.active.weak_bg_fill = c.hover;
    v.widgets.open.weak_bg_fill = c.hover;
    v.widgets.hovered.weak_bg_fill = c.hover;
    for w in [&mut v.widgets.inactive, &mut v.widgets.hovered, &mut v.widgets.active, &mut v.widgets.open] {
        w.corner_radius = CornerRadius::same(8);
        w.bg_stroke = Stroke::NONE;
        w.fg_stroke = Stroke::new(1.5_f32, c.fg);
        w.expansion = 0.;
    }
    v.widgets.noninteractive.bg_stroke = Stroke::new(1_f32, c.edge);
    v.window_stroke = Stroke::new(1_f32, c.edge);
    v.window_corner_radius = CornerRadius::same(12);
    v.menu_corner_radius = CornerRadius::same(10);
    v.selection.stroke = Stroke::new(1_f32, c.fg);
    v.selection.bg_fill = Color32::from_gray(if light { 209 } else { 61 });
    style.visuals = v;
    style.animation_time = if reduced { 0. } else { 0.14 };
    style.text_styles.insert(TextStyle::Button, FontId::proportional(14.));
    style.text_styles.insert(TextStyle::Body, FontId::proportional(14.));
    style.spacing.button_padding = vec2(8., 5.);
    style.spacing.interact_size.y = 29.;
    if *ctx.style() != style {
        ctx.set_style(style);
    }
}

pub fn fonts(ctx: &Context) {
    let folder = std::path::PathBuf::from(std::env::var_os("WINDIR").unwrap_or("C:\\Windows".into())).join("Fonts");
    let mut fonts = FontDefinitions::default();
    fonts.font_data.insert("fredoka".into(), Arc::new(FontData::from_static(include_bytes!("../assets/FredokaOne-Regular.ttf"))));
    let mut order = vec!["fredoka".to_string()];
    for (name, file) in [("text", "segoeui.ttf"), ("symbols", "seguisym.ttf")] {
        if let Ok(data) = std::fs::read(folder.join(file)) {
            fonts.font_data.insert(name.into(), Arc::new(FontData::from_owned(data)));
            order.push(name.into());
        }
    }
    fonts.families.get_mut(&FontFamily::Proportional).unwrap().splice(0..0, order);
    ctx.set_fonts(fonts);
}

pub fn title(ui: &mut Ui, text: &str) {
    ui.label(RichText::new(text).size(17.));
}

pub fn small(text: impl Into<String>, c: Colors) -> RichText {
    RichText::new(text).size(12.5).color(c.dim)
}

pub fn card(ui: &mut Ui, c: Colors, add: impl FnOnce(&mut Ui)) -> Response {
    Frame::new()
        .fill(c.card())
        .corner_radius(12)
        .inner_margin(16)
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            add(ui);
        })
        .response
}

pub fn row(ui: &mut Ui, title: &str, add: impl FnOnce(&mut Ui)) {
    ui.horizontal(|ui| {
        let width = ui.painter().layout_no_wrap(title.to_string(), FontId::proportional(14.), Color32::PLACEHOLDER).size().x;
        let (rect, _) = ui.allocate_exact_size(vec2(width.min(ui.available_width() * 0.6), 29.), Sense::hover());
        ui.put(rect, |ui: &mut Ui| ui.with_layout(Layout::left_to_right(Align::Center), |ui| ui.add(Label::new(title).truncate())).inner);
        ui.with_layout(Layout::right_to_left(Align::Center), add);
    });
    ui.add_space(4.);
}
