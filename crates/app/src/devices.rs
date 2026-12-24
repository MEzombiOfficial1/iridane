use crate::draw::kind_icon;
use crate::glass::{button, segmented, switch, Kind};
use crate::look::{card, row, title};
use crate::motion::Animated;
use crate::{icons, App};
use eframe::egui::*;
use lights::config::{Header, Part, PartKind};
use lights::device::Order as Wiring;
use lights::plan::{header, zone_key};

const KINDS: [PartKind; 3] = [PartKind::Fan, PartKind::Cooler, PartKind::Strip];

fn usual(kind: PartKind) -> usize {
    match kind {
        PartKind::Fan => 8,
        PartKind::Cooler => 12,
        PartKind::Strip => 30,
    }
}

impl App {
    pub fn hardware(&mut self, ui: &mut Ui) {
        let c = self.colors;
        ui.horizontal(|ui| {
            ui.label(RichText::new("Devices").size(24.));
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if button(ui, if self.status.scanning { "Searching" } else { "Search" }, Kind::Plain).clicked() {
                    self.desk.engine.rescan();
                }
            });
        });
        for device in self.devices.clone().iter() {
            card(ui, c, |ui| {
                ui.push_id(&device.id, |ui| {
                    let on = !self.config.hidden.contains(&device.id);
                    ui.horizontal(|ui| {
                        let (r, _) = ui.allocate_exact_size(vec2(24., 29.), Sense::hover());
                        icons::paint(ui.painter(), kind_icon(device.kind), r.center(), 18., if on { c.fg } else { c.dim });
                        ui.label(RichText::new(&device.name).size(17.));
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            if switch(ui, on, &device.name) {
                                if on {
                                    self.config.hidden.insert(device.id.clone());
                                } else {
                                    self.config.hidden.remove(&device.id);
                                }
                            }
                        });
                    });
                    if !on {
                        return;
                    }
                    for (z, zone) in device.zones.iter().enumerate() {
                        let key = zone_key(device, z);
                        ui.add_space(6.);
                        if zone.header {
                            self.header_card(ui, &key, &zone.name, zone.leds);
                        } else {
                            row(ui, &zone.name, |ui| {
                                self.find(ui, &format!("{key}|0"));
                                self.note(ui, &if zone.leds == 1 { "1 LED".into() } else { format!("{} LEDs", zone.leds) });
                            });
                        }
                    }
                });
            });
        }
        self.bridge_card(ui);
        self.wled_card(ui);
        for problem in self.status.problems.clone() {
            ui.label(RichText::new(problem).size(12.5).color(c.warn));
        }
    }

    fn find(&self, ui: &mut Ui, key: &str) {
        if icons::button(ui, "Eye", "Blink", 15., self.colors.dim).clicked() {
            self.desk.engine.flash(key);
        }
    }

    fn header_card(&mut self, ui: &mut Ui, key: &str, name: &str, most: usize) {
        let c = self.colors;
        let before = header(&self.config, key);
        let mut now = before.clone();
        ui.push_id(key, |ui| {
            Frame::new().fill(c.bg).corner_radius(10).inner_margin(12).show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.horizontal(|ui| {
                    ui.label(name);
                    let used: usize = now.parts.iter().map(|p| p.leds).sum();
                    ui.label(RichText::new(format!("{used} / {most}")).size(12.5).color(if used > most { c.red } else { c.dim }));
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if icons::button(ui, "Plus", "Add", 15., c.fg).clicked() {
                            let last = now.parts.last().copied().unwrap_or(Part { kind: PartKind::Fan, leds: 8 });
                            now.parts.push(last);
                        }
                        let shown = Wiring::ALL.iter().find(|o| o.0 == now.order).map_or("", |o| o.1);
                        ComboBox::from_id_salt("order").selected_text(shown).width(74.).show_ui(ui, |ui| {
                            for (order, name) in Wiring::ALL {
                                ui.selectable_value(&mut now.order, order, name);
                            }
                        });
                    });
                });
                let mut gone = None;
                for (at, part) in now.parts.iter_mut().enumerate() {
                    ui.push_id(at, |ui| {
                        ui.horizontal(|ui| {
                            let kind = KINDS.iter().position(|k| *k == part.kind).unwrap_or(0);
                            if let Some(picked) = segmented(ui, kind, &["Fan", "Cooler", "Strip"], "Kind") {
                                if part.leds == usual(part.kind) || part.leds == 40 {
                                    part.leds = usual(KINDS[picked]);
                                }
                                part.kind = KINDS[picked];
                            }
                            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                if icons::button(ui, "X", "Remove", 14., c.dim).clicked() {
                                    gone = Some(at);
                                }
                                self.find(ui, &format!("{key}|{at}"));
                                let field = ui.add(DragValue::new(&mut part.leds).range(1..=most).speed(0.15).suffix(" LEDs"));
                                if field.changed() {
                                    self.desk.engine.flash(&format!("{key}|{at}"));
                                }
                            });
                        });
                    });
                }
                if let Some(at) = gone {
                    now.parts.remove(at);
                }
            });
        });
        if now != before {
            if now == Header::default() {
                self.config.headers.remove(key);
            } else {
                self.config.headers.insert(key.into(), now);
            }
        }
    }

    fn bridge_card(&mut self, ui: &mut Ui) {
        let c = self.colors;
        card(ui, c, |ui| {
            ui.horizontal(|ui| {
                title(ui, "OpenRGB");
                if self.config.openrgb.on {
                    ui.label(RichText::new(if self.status.bridged { "Connected" } else { "Offline" }).size(12.5).color(if self.status.bridged { c.live } else { c.dim }));
                }
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if switch(ui, self.config.openrgb.on, "OpenRGB") {
                        self.config.openrgb.on = !self.config.openrgb.on;
                    }
                    if self.config.openrgb.on {
                        let id = Id::new("bridge address");
                        let mut text = ui.data(|d| d.get_temp::<String>(id)).unwrap_or(self.config.openrgb.address.clone());
                        let field = ui.add(TextEdit::singleline(&mut text).desired_width(150.).margin(Margin::symmetric(8, 5)));
                        if field.has_focus() {
                            ui.data_mut(|d| d.insert_temp(id, text));
                        } else if field.lost_focus() {
                            ui.data_mut(|d| d.remove::<String>(id));
                            self.config.openrgb.address = text.trim().into();
                        }
                    }
                });
            });
        });
    }

    fn wled_card(&mut self, ui: &mut Ui) {
        let c = self.colors;
        card(ui, c, |ui| {
            ui.horizontal(|ui| {
                title(ui, "WLED");
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    let ready = !self.address.trim().is_empty();
                    let add = ui.add_enabled_ui(ready, |ui| button(ui, "Add", Kind::Plain)).inner.clicked();
                    let hint = RichText::new("192.168.1.50").color(c.dim);
                    let field = ui.add(TextEdit::singleline(&mut self.address).hint_text(hint).desired_width(150.).margin(Margin::symmetric(8, 5)));
                    let entered = field.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter));
                    if ready && (add || entered) {
                        let address = std::mem::take(&mut self.address).trim().trim_start_matches("http://").trim_end_matches('/').to_string();
                        if !self.config.wled.contains(&address) {
                            self.config.wled.push(address);
                        }
                    }
                });
            });
            let mut gone = None;
            for (at, address) in self.config.wled.iter().enumerate() {
                row(ui, address, |ui| {
                    if icons::button(ui, "X", "Remove", 14., c.dim).animated(ui).clicked() {
                        gone = Some(at);
                    }
                });
            }
            if let Some(at) = gone {
                self.config.wled.remove(at);
            }
        });
    }
}
