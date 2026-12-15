#![windows_subsystem = "windows"]
use eframe::egui::{self, Color32, RichText};
use gta6_editor::{asav, jsav::Jsav, money, slots};

const BG: Color32 = Color32::from_rgb(14, 9, 28);
const PANEL: Color32 = Color32::from_rgb(24, 16, 46);
const CARD: Color32 = Color32::from_rgb(34, 23, 64);
const PINK: Color32 = Color32::from_rgb(255, 79, 163);
const ORANGE: Color32 = Color32::from_rgb(255, 170, 70);
const TEAL: Color32 = Color32::from_rgb(70, 220, 210);
const MUTED: Color32 = Color32::from_rgb(160, 148, 196);
const GREEN: Color32 = Color32::from_rgb(110, 230, 150);
const RED: Color32 = Color32::from_rgb(255, 100, 110);

struct Loaded {
    raw: Vec<u8>,
    title: String,
    jsav: Jsav,
    cash: Vec<(money::CashItem, i64)>,
    stash: Vec<(money::StashItem, i64)>,
}

struct App {
    slots: Vec<slots::Slot>,
    sel: usize,
    loaded: Option<Loaded>,
    backups: Vec<slots::Backup>,
    status: (bool, String),
    confirm_restore: Option<usize>,
}

impl App {
    fn new() -> App {
        let mut a = App { slots: vec![], sel: 0, loaded: None, backups: vec![], status: (true, String::new()), confirm_restore: None };
        a.refresh();
        a
    }

    fn say(&mut self, ok: bool, m: impl Into<String>) {
        self.status = (ok, m.into());
    }

    fn refresh(&mut self) {
        self.slots = slots::find_slots(&slots::saves_dir());
        self.sel = self.sel.min(self.slots.len().saturating_sub(1));
        self.loaded = None;
        self.reload_backups();
        let n = self.slots.len();
        self.say(n > 0, if n > 0 { format!("{n} slots found") } else { format!("No slots in {}", slots::saves_dir().display()) });
    }

    fn reload_backups(&mut self) {
        self.backups = self.slots.get(self.sel).map(|s| slots::list_backups(&s.name)).unwrap_or_default();
    }

    fn load(&mut self) -> Result<(), String> {
        let slot = self.slots.get(self.sel).ok_or("no slot")?;
        let raw = std::fs::read(slot.folder.join("0")).map_err(|e| e.to_string())?;
        let d = asav::decrypt_save(&raw)?;
        let jsav = Jsav::load(&d.jsav)?;
        let cash = money::scan_cash(&jsav)?.into_iter().map(|c| { let v = c.value; (c, v) }).collect();
        let stash = money::scan_stash(&jsav)?.into_iter().map(|c| { let v = c.value; (c, v) }).collect();
        self.loaded = Some(Loaded { raw, title: d.header.title, jsav, cash, stash });
        Ok(())
    }

    fn apply(&mut self) -> Result<String, String> {
        if slots::game_running() {
            return Err("Close the game and the launcher first.".into());
        }
        let slot = self.slots.get(self.sel).ok_or("no slot")?.clone();
        let l = self.loaded.as_mut().ok_or("nothing loaded")?;
        let mut j = Jsav::load(&l.jsav.to_bytes()?)?;
        for (item, new) in l.cash.iter().filter(|(c, n)| c.value != *n) {
            money::set_cash(&mut j, item, *new)?;
        }
        for (item, new) in l.stash.iter().filter(|(c, n)| c.value != *n) {
            money::set_stash(&mut j, item, *new)?;
        }
        let new0 = asav::encrypt_save(&j.to_bytes()?, &l.raw)?;
        let backup = slots::install(&slot, &l.raw, &new0)?;
        Ok(format!("Installed. Backup: {}", backup.display()))
    }

    fn restore(&mut self, i: usize) -> Result<String, String> {
        if slots::game_running() {
            return Err("Close the game and the launcher first.".into());
        }
        let slot = self.slots.get(self.sel).ok_or("no slot")?.clone();
        let b = self.backups.get(i).ok_or("no backup")?.clone();
        slots::restore(&slot, &b)?;
        Ok(format!("Restored {}", b.name))
    }
}

fn card(ui: &mut egui::Ui, add: impl FnOnce(&mut egui::Ui)) {
    egui::Frame::new().fill(CARD).corner_radius(14).inner_margin(16).stroke(egui::Stroke::new(1.0, Color32::from_rgb(70, 48, 120))).show(ui, |ui| {
        ui.set_width(ui.available_width());
        add(ui);
    });
    ui.add_space(10.0);
}

fn accent_button(text: &str, color: Color32) -> egui::Button<'static> {
    egui::Button::new(RichText::new(text.to_string()).strong().color(Color32::BLACK)).fill(color).corner_radius(10).min_size(egui::vec2(0.0, 34.0))
}

impl eframe::App for App {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let mut action: Option<&str> = None;
        egui::Panel::left("slots").exact_size(230.0).frame(egui::Frame::new().fill(PANEL).inner_margin(16)).show(ui, |ui| {
            ui.label(RichText::new("VICE VAULT").size(26.0).strong().color(PINK));
            ui.label(RichText::new("GTA VI save editor").color(MUTED));
            ui.add_space(18.0);
            ui.label(RichText::new("SAVE SLOTS").small().color(MUTED));
            ui.add_space(4.0);
            let mut clicked = None;
            for (i, s) in self.slots.iter().enumerate() {
                let sel = i == self.sel;
                let t = RichText::new(format!("{}   v{}", s.name, s.version)).size(15.0).color(if sel { Color32::BLACK } else { Color32::WHITE });
                let b = egui::Button::new(t).fill(if sel { ORANGE } else { CARD }).corner_radius(10).min_size(egui::vec2(ui.available_width(), 34.0));
                if ui.add(b).clicked() {
                    clicked = Some(i);
                }
            }
            if let Some(i) = clicked {
                self.sel = i;
                self.loaded = None;
                self.reload_backups();
            }
            ui.add_space(12.0);
            if ui.add(egui::Button::new("Rescan folders").corner_radius(10).min_size(egui::vec2(ui.available_width(), 30.0))).clicked() {
                action = Some("refresh");
            }
        });
        egui::Panel::bottom("status").frame(egui::Frame::new().fill(PANEL).inner_margin(egui::Margin::symmetric(16, 10))).show(ui, |ui| {
            let (ok, m) = &self.status;
            ui.label(RichText::new(m).color(if *ok { GREEN } else { RED }));
        });
        egui::CentralPanel::default().frame(egui::Frame::new().fill(BG).inner_margin(20)).show(ui, |ui| {
            egui::ScrollArea::vertical().show(ui, |ui| {
                let slot_name = self.slots.get(self.sel).map(|s| s.name.clone());
                let Some(slot_name) = slot_name else {
                    ui.label(RichText::new("No save slots found.").size(18.0).color(MUTED));
                    return;
                };
                card(ui, |ui| {
                    ui.horizontal(|ui| {
                        ui.vertical(|ui| {
                            ui.label(RichText::new(&slot_name).size(22.0).strong());
                            let t = self.loaded.as_ref().map(|l| l.title.clone()).unwrap_or_else(|| "Not loaded".into());
                            ui.label(RichText::new(t).color(MUTED));
                        });
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            if ui.add(accent_button("Load slot", TEAL)).clicked() {
                                action = Some("load");
                            }
                        });
                    });
                });
                if let Some(l) = &mut self.loaded {
                    card(ui, |ui| {
                        ui.label(RichText::new("CASH").small().color(MUTED));
                        if l.cash.is_empty() {
                            ui.label("No cash row in this save: the game stores none while cash is 0. Pick up some cash in-game, save, then load again.");
                        }
                        for (item, new) in &mut l.cash {
                            ui.add_space(6.0);
                            ui.label(RichText::new(if item.inv == 0 { "Lucia" } else { "Jason" }).size(18.0).strong().color(ORANGE));
                            ui.horizontal(|ui| {
                                ui.add(egui::Slider::new(new, 0..=money::CASH_MAX).text("$"));
                                for v in [0, 1000, 5000, 10000, money::CASH_MAX] {
                                    if ui.button(if v == money::CASH_MAX { "MAX".to_string() } else { format!("{v}") }).clicked() {
                                        *new = v;
                                    }
                                }
                            });
                            ui.label(RichText::new(format!("in save: ${}", item.value)).small().color(MUTED));
                        }
                    });
                    card(ui, |ui| {
                        ui.label(RichText::new("SAFEHOUSE STASH").small().color(MUTED));
                        if l.stash.is_empty() {
                            ui.label("No stash found in this save.");
                        }
                        for (item, new) in &mut l.stash {
                            ui.add_space(6.0);
                            ui.label(RichText::new(if item.inv == 0 { "Lucia" } else { "Jason" }).size(18.0).strong().color(ORANGE));
                            ui.horizontal(|ui| {
                                ui.add(egui::Slider::new(new, 0..=item.max).text("$"));
                                for v in [0, 20000, 100000, item.max] {
                                    if ui.button(if v == item.max { "MAX".to_string() } else { format!("{v}") }).clicked() {
                                        *new = v;
                                    }
                                }
                            });
                            ui.label(RichText::new(format!("in save: ${}   (boxes of $20,000)", item.value)).small().color(MUTED));
                        }
                    });
                    let dirty = l.cash.iter().any(|(c, n)| c.value != *n) || l.stash.iter().any(|(c, n)| c.value != *n);
                    if ui.add_enabled(dirty, accent_button("Install into the game  (makes a backup)", PINK)).clicked() {
                        action = Some("apply");
                    }
                    ui.add_space(14.0);
                }
                card(ui, |ui| {
                    ui.label(RichText::new("BACKUPS").small().color(MUTED));
                    if self.backups.is_empty() {
                        ui.label(RichText::new("None yet.").color(MUTED));
                    }
                    for (i, b) in self.backups.iter().enumerate().take(8) {
                        ui.horizontal(|ui| {
                            ui.label(&b.name);
                            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                if self.confirm_restore == Some(i) {
                                    if ui.add(accent_button("Confirm restore", RED)).clicked() {
                                        action = Some("restore");
                                    }
                                } else if ui.button("Restore").clicked() {
                                    self.confirm_restore = Some(i);
                                }
                            });
                        });
                    }
                });
            });
        });
        match action {
            Some("refresh") => self.refresh(),
            Some("load") => match self.load() {
                Ok(()) => self.say(true, "Loaded."),
                Err(e) => self.say(false, format!("Error: {e}")),
            },
            Some("apply") => match self.apply() {
                Ok(m) => { let _ = self.load(); self.reload_backups(); self.say(true, m) }
                Err(e) => self.say(false, format!("Error: {e}")),
            },
            Some("restore") => {
                let i = self.confirm_restore.take().unwrap_or(0);
                match self.restore(i) {
                    Ok(m) => { self.loaded = None; self.reload_backups(); self.say(true, m) }
                    Err(e) => self.say(false, format!("Error: {e}")),
                }
            }
            _ => {}
        }
    }
}

fn main() -> eframe::Result {
    let opts = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default().with_inner_size([900.0, 620.0]).with_min_inner_size([700.0, 480.0]).with_title("Vice Vault"),
        ..Default::default()
    };
    eframe::run_native("Vice Vault", opts, Box::new(|cc| {
        let mut v = egui::Visuals::dark();
        v.panel_fill = BG;
        v.window_fill = PANEL;
        v.selection.bg_fill = PINK;
        v.widgets.inactive.bg_fill = Color32::from_rgb(52, 36, 92);
        v.widgets.inactive.weak_bg_fill = Color32::from_rgb(52, 36, 92);
        v.widgets.hovered.weak_bg_fill = Color32::from_rgb(86, 56, 150);
        cc.egui_ctx.set_visuals(v);
        cc.egui_ctx.all_styles_mut(|s| {
            s.spacing.item_spacing = egui::vec2(10.0, 8.0);
            s.spacing.button_padding = egui::vec2(12.0, 6.0);
            for (_, f) in s.text_styles.iter_mut() {
                f.size *= 1.1;
            }
        });
        Ok(Box::new(App::new()))
    }))
}
