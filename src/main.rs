// SPDX-License-Identifier: GPL-3.0-only
#![windows_subsystem = "windows"]
use eframe::egui::{self, Color32, RichText};
use gta6_editor::{asav, attrs, cheats, checklist, collectibles, hoops, jsav::Jsav, money, outfits, physique, slots, stats, update, wardrobe};

const BG: Color32 = Color32::from_rgb(14, 9, 28);
const PANEL: Color32 = Color32::from_rgb(24, 16, 46);
const CARD: Color32 = Color32::from_rgb(34, 23, 64);
const PINK: Color32 = Color32::from_rgb(255, 79, 163);
const ORANGE: Color32 = Color32::from_rgb(255, 170, 70);
const TEAL: Color32 = Color32::from_rgb(70, 220, 210);
const MUTED: Color32 = Color32::from_rgb(160, 148, 196);
const GREEN: Color32 = Color32::from_rgb(110, 230, 150);
const RED: Color32 = Color32::from_rgb(255, 100, 110);
const EDGE: Color32 = Color32::from_rgb(70, 48, 120);

struct AttrEdit {
    orig: attrs::Attrs,
    bars: [i64; 4],
    skills: i64,
    fill: bool,
    /// None when this save keeps no physique or vest record.
    levels: Option<([i64; 3], [i64; 3])>,
    /// (in save, wanted) weight level; None when the save keeps none.
    weight: Option<(i64, i64)>,
    vest: Option<physique::Vest>,
    refill: bool,
    wear: bool,
    remove_vest: bool,
}

impl AttrEdit {
    fn dirty(&self) -> bool {
        self.bars != self.orig.bars
            || self.skills > self.orig.skill_min
            || self.fill
            || self.refill
            || self.wear
            || self.remove_vest
            || self.levels.is_some_and(|(old, new)| old != new)
            || self.weight.is_some_and(|(old, new)| old != new)
    }
}

struct OutfitEdit {
    slots: Vec<String>,
    owned: std::collections::HashSet<u32>,
    choices: Vec<(usize, usize)>,
    /// Per listed slot: None keeps it, Some(None) empties it, Some(Some(i)) writes bundled outfit i.
    picks: Vec<Option<Option<usize>>>,
}

#[derive(Clone, Copy, PartialEq)]
enum Grab {
    Set(collectibles::Set),
    Hoops,
    Doubloons,
    Meteorites,
    Cards,
}

/// One "complete this collection" option on the Collectibles tab.
struct CollItem {
    grab: Grab,
    name: &'static str,
    note: &'static str,
    found: usize,
    total: usize,
    pick: bool,
    experimental: bool,
}

struct Loaded {
    stats: Vec<stats::Stat>,
    stat_query: String,
    check_query: String,
    cheats: Vec<cheats::Row>,
    cheat_pick: Vec<bool>,
    story_have: bool,
    story_pick: bool,
    /// Changed stat values as typed, by (group, row).
    stat_edits: std::collections::BTreeMap<(usize, usize), String>,
    outfits: Vec<OutfitEdit>,
    raw: Vec<u8>,
    title: String,
    jsav: Jsav,
    cash: Vec<(money::CashItem, i64)>,
    stash: Vec<(money::StashItem, i64)>,
    bank: Vec<(money::BankItem, i64)>,
    check: Vec<(checklist::CheckItem, i64)>,
    check_ro: Vec<(&'static str, String)>,
    items: Vec<CollItem>,
    attrs: Vec<AttrEdit>,
    overall: Option<f32>,
    story: Option<f32>,
}

struct App {
    slots: Vec<slots::Slot>,
    /// In-game title of each slot; autosaves start with "(Autosave)", manual saves do not.
    titles: Vec<String>,
    sel: usize,
    loaded: Option<Loaded>,
    backups: Vec<slots::Backup>,
    status: (bool, String),
    confirm_restore: Option<usize>,
    tab: Tab,
    show_credits: bool,
    update: Update,
}

enum Update {
    Idle,
    Busy(&'static str, std::sync::mpsc::Receiver<Update>),
    UpToDate,
    Available(String),
    Ready(Vec<u8>),
    Failed(String),
}

impl App {
    fn new() -> App {
        let mut a = App { slots: vec![], titles: vec![], sel: 0, loaded: None, backups: vec![], status: (true, String::new()), confirm_restore: None, tab: Tab::Overview, show_credits: false, update: Update::Idle };
        a.refresh();
        a
    }

    /// Runs `job` on a thread so the window keeps drawing.
    fn background(&mut self, ctx: &egui::Context, label: &'static str, job: impl FnOnce() -> Update + Send + 'static) {
        let (tx, rx) = std::sync::mpsc::channel();
        let ctx = ctx.clone();
        std::thread::spawn(move || {
            let _ = tx.send(job());
            ctx.request_repaint();
        });
        self.update = Update::Busy(label, rx);
    }

    /// Picks up a finished background job; a verified download replaces the exe and restarts.
    fn poll_update(&mut self) {
        let Update::Busy(_, rx) = &self.update else { return };
        let Ok(next) = rx.try_recv() else { return };
        self.update = match next {
            Update::Ready(bytes) => {
                let done = std::env::current_exe().map_err(|e| e.to_string()).and_then(|exe| {
                    update::swap(&exe, &bytes)?;
                    std::process::Command::new(&exe).spawn().map_err(|e| format!("updated, but could not restart: {e}"))
                });
                match done {
                    Ok(_) => std::process::exit(0),
                    Err(e) => Update::Failed(e),
                }
            }
            other => other,
        };
    }

    fn say(&mut self, ok: bool, m: impl Into<String>) {
        self.status = (ok, m.into());
    }

    fn refresh(&mut self) {
        self.slots = slots::find_slots(&slots::saves_dir());
        self.titles = self.slots.iter().map(|s| {
            std::fs::read(s.folder.join("0"))
                .ok()
                .and_then(|raw| asav::decrypt_save(&raw).ok())
                .map(|d| d.header.title)
                .unwrap_or_else(|| "unreadable".into())
        }).collect();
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
        let bank = money::scan_bank(&jsav)?.into_iter().map(|c| { let v = c.value; (c, v) }).collect();
        let check_ro = checklist::read_only(&jsav);
        let mut items = vec![];
        for (s, name, note) in [
            (collectibles::Set::Magazines, "Magazines, books & comics", "Raises the magazines line of the checklist."),
            (collectibles::Set::Watches, "Luxury watches", "Raises discovered styles. Not added to the wardrobe."),
        ] {
            if let Ok((found, total)) = collectibles::status(&jsav, s) {
                items.push(CollItem { grab: Grab::Set(s), name, note, found, total, pick: false, experimental: false });
            }
        }
        if let Ok((found, total)) = collectibles::status(&jsav, collectibles::Set::BookSwaps) {
            items.push(CollItem { grab: Grab::Set(collectibles::Set::BookSwaps), name: "Library book swaps", note: "Raises the magazines line of the checklist. No book swap was ever seen in a save.", found, total, pick: false, experimental: true });
        }
        if let Ok((_, found)) = hoops::status(&jsav) {
            items.push(CollItem { grab: Grab::Hoops, name: "Basketball hoops", note: "Scores all 100: counters, checklist line, shot stats, Eris challenge. Map markers stay.", found, total: 100, pick: false, experimental: false });
        }
        if let Ok((found, total)) = collectibles::card_status(&jsav) {
            items.push(CollItem { grab: Grab::Cards, name: "Collectible cards", note: "Marks all found and completes the card sets line. The cards are not added to your pockets.", found, total, pick: false, experimental: false });
        }
        if let Ok((found, total)) = collectibles::gold_doubloon_status(&jsav) {
            items.push(CollItem { grab: Grab::Doubloons, name: "Gold doubloons", note: "Marks the pickups found. The items are not added to your pockets.", found, total, pick: false, experimental: true });
        }
        if let Ok((found, total)) = collectibles::meteorite_status(&jsav) {
            items.push(CollItem { grab: Grab::Meteorites, name: "Meteorites", note: "Marks the pickups found. The items are not added to your pockets.", found, total, pick: false, experimental: true });
        }        let list = checklist::scan_checklist(&jsav)?;
        let story = list.items.iter().find(|i| i.key == "story").and_then(|i| i.percent);
        let check = list.items.into_iter().filter(|i| i.editable).map(|c| { let v = c.counter.unwrap_or(0); (c, v) }).collect();
        let levels = physique::scan_levels(&jsav).ok();
        let vests = physique::scan_vests(&jsav).ok();
        let weights = physique::scan_weights(&jsav);
        let attrs = attrs::scan_attrs(&jsav)?.into_iter().enumerate().map(|(who, a)| AttrEdit {
            bars: a.bars,
            skills: a.skill_min,
            fill: false,
            levels: levels.map(|l| (l[who], l[who])),
            weight: weights.map(|w| (w[who], w[who])),
            vest: vests.as_ref().map(|v| v[who].clone()),
            refill: false,
            wear: false,
            remove_vest: false,
            orig: a,
        }).collect();
        let outfits = (0..2)
            .map(|who| {
                let owned = outfits::owned(&jsav, who)?;
                let slots = outfits::scan_slots(&jsav, who)?;
                Ok(OutfitEdit { picks: vec![None; slots.len()], choices: outfits::choices(who, &owned), slots, owned })
            })
            .collect::<Result<Vec<_>, String>>()
            .unwrap_or_default();
        let stats = stats::scan_stats(&jsav)?;
        let (cheat_rows, story_have) = cheats::scan(&jsav).unwrap_or((vec![], false));
        self.loaded = Some(Loaded { cheat_pick: vec![false; cheat_rows.len()], cheats: cheat_rows, story_have, story_pick: false, stats, stat_query: String::new(), check_query: String::new(), stat_edits: Default::default(), outfits, raw, title: d.header.title, jsav, cash, stash, bank, check, check_ro, items, attrs, overall: list.overall, story });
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
        for (item, new) in l.bank.iter().filter(|(c, n)| c.value != *n) {
            money::set_bank(&mut j, item, *new)?;
        }
        for (item, new) in l.check.iter().filter(|(c, n)| c.counter != Some(*n)) {
            checklist::set_counter(&mut j, item.key, *new)?;
        }
        for it in l.items.iter().filter(|c| c.pick) {
            match it.grab {
                Grab::Set(s) => collectibles::mark_found(&mut j, s)?,
                Grab::Hoops => hoops::score_all(&mut j)?,
                Grab::Doubloons => collectibles::mark_gold_doubloons(&mut j)?,
                Grab::Meteorites => collectibles::mark_meteorites(&mut j)?,
                Grab::Cards => collectibles::mark_cards(&mut j)?,
            };
        }        for (who, e) in l.attrs.iter().enumerate() {
            for bar in (0..4).filter(|&b| e.bars[b] != e.orig.bars[b]) {
                attrs::set_bar(&mut j, who, bar, e.bars[bar])?;
            }
            if e.skills > e.orig.skill_min {
                attrs::raise_skills(&mut j, who, e.skills)?;
            }
            if e.fill {
                attrs::fill_meter(&mut j, who)?;
            }
            if let Some((old, new)) = e.levels {
                for level in (0..3).filter(|&l| old[l] != new[l]) {
                    physique::set_level(&mut j, who, level, new[level])?;
                }
            }
            if let Some((old, new)) = e.weight {
                if old != new {
                    physique::set_weight(&mut j, who, new)?;
                }
            }
            if e.remove_vest {
                physique::remove_vest(&mut j, who)?;
            } else {
                if e.wear {
                    physique::wear_vest(&mut j, who)?;
                }
                if e.refill {
                    physique::fill_armour(&mut j, who)?;
                }
            }
        }
        for (who, o) in l.outfits.iter().enumerate() {
            // the clothes first, so the outfits' pieces are owned
            let pieces: Vec<u32> = o.picks.iter().flatten().flatten().flat_map(|&i| outfits::bundled()[i].4.iter().map(|k| k.0)).collect();
            if !pieces.is_empty() {
                wardrobe::grant(&mut j, who, &pieces)?;
            }
            for (n, pick) in o.picks.iter().enumerate() {
                if let Some(pick) = pick {
                    outfits::set_slot(&mut j, who, n, *pick)?;
                }
            }
        }
        let want: Vec<u32> = l.cheats.iter().zip(&l.cheat_pick).filter(|(r, &p)| p && !(r.unlocked && r.done)).map(|(r, _)| r.cheat.unlock).collect();
        if !want.is_empty() || l.story_pick {
            cheats::unlock(&mut j, &want, l.story_pick).map_err(|e| format!("cheats: {e}"))?;
        }
        // last, so a value typed here wins over the other cards
        for (&at, text) in &l.stat_edits {
            stats::set_stat(&mut j, at, text).map_err(|e| format!("stats editor: {e}"))?;
        }
        let new0 = asav::encrypt_save(&j.to_bytes()?, &l.raw)?;
        let backup = slots::install(&slot, &l.raw, &new0)?;
        Ok(format!("Installed. Backup: {}", backup.display()))
    }

    /// Writes the selected slot's decrypted data (JSAV), as it is on disk now, to Documents.
    fn export(&self) -> Result<String, String> {
        let slot = self.slots.get(self.sel).ok_or("no slot")?;
        let raw = std::fs::read(slot.folder.join("0")).map_err(|e| e.to_string())?;
        let data = asav::decrypt_save(&raw)?.jsav;
        let dir = std::path::PathBuf::from(std::env::var("USERPROFILE").unwrap_or_default()).join("Documents\\gta6-save-exports");
        std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
        let path = dir.join(format!("{}_v{}.jsav", slot.name, slot.version));
        std::fs::write(&path, data).map_err(|e| e.to_string())?;
        Ok(format!("Saved unencrypted copy: {}", path.display()))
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

#[derive(Clone, Copy, PartialEq, Eq)]
enum Tab {
    Overview,
    Money,
    Attributes,
    Outfits,
    Checklist,
    Collectibles,
    Cheats,
    Stats,
    Backups,
}

/// Sidebar order: (tab, label, group).
const TABS: [(Tab, &str, &str); 9] = [
    (Tab::Overview, "Overview", "PLAYER"),
    (Tab::Money, "Money", "PLAYER"),
    (Tab::Attributes, "Attributes", "PLAYER"),
    (Tab::Outfits, "Outfits", "PLAYER"),
    (Tab::Checklist, "Checklist", "WORLD"),
    (Tab::Collectibles, "Collectibles", "WORLD"),
    (Tab::Cheats, "Cheats", "WORLD"),
    (Tab::Stats, "Raw stats", "TOOLS"),
    (Tab::Backups, "Backups", "TOOLS"),
];

/// Pending edits per tab, in `TABS` order.
fn pending(l: &Loaded) -> [usize; 9] {
    let money = l.cash.iter().filter(|(c, n)| c.value != *n).count()
        + l.stash.iter().filter(|(c, n)| c.value != *n).count()
        + l.bank.iter().filter(|(c, n)| c.value != *n).count();
    let attrs = l.attrs.iter().filter(|e| e.dirty()).count();
    let outfits = l.outfits.iter().map(|o| o.picks.iter().filter(|p| p.is_some()).count()).sum();
    let check = l.check.iter().filter(|(c, n)| c.counter != Some(*n)).count();
    let coll = l.items.iter().filter(|c| c.pick).count();
    let cheat = l.cheat_pick.iter().filter(|&&p| p).count() + l.story_pick as usize;
    [0, money, attrs, outfits, check, coll, cheat, l.stat_edits.len(), 0]
}
const NAMES: [&str; 2] = ["Lucia", "Jason"];
const TINT: [Color32; 2] = [Color32::from_rgb(255, 120, 190), Color32::from_rgb(90, 200, 255)];

/// Bar that glides to its value.
fn meter(ui: &mut egui::Ui, id: impl egui::AsIdSalt, frac: f32, color: Color32, text: String) {
    let id = ui.scope_id().with(id);
    let f = ui.ctx().animate_value_with_time(id, frac.clamp(0.0, 1.0), 0.25);
    ui.add(egui::ProgressBar::new(f).fill(color).text(RichText::new(text).small().color(Color32::WHITE)).corner_radius(6).desired_height(16.0));
}

fn stat_tile(ui: &mut egui::Ui, label: &str, value: String, color: Color32) {
    egui::Frame::new().fill(BG).corner_radius(10).inner_margin(10).show(ui, |ui| {
        ui.vertical(|ui| {
            ui.label(RichText::new(label).small().color(MUTED));
            ui.label(RichText::new(value).size(20.0).strong().color(color));
        });
    });
}

fn overview_tab(ui: &mut egui::Ui, l: &mut Loaded, total: usize) {
    heading(ui, "Overview", "Everything in this save at a glance. Edit in the tabs above, then install.");
    card(ui, |ui| {
        ui.label(RichText::new("100% COMPLETION").small().color(MUTED));
        let o = l.overall.unwrap_or(0.0);
        ui.horizontal(|ui| {
            ui.label(RichText::new(format!("{o:.2}%")).size(34.0).strong().color(GREEN));
            ui.vertical(|ui| {
                ui.add_space(8.0);
                meter(ui, "ov-complete", o / 100.0, GREEN, String::new());
            });
        });
        let done = l.check.iter().filter(|(c, n)| Some(*n) == c.max).count();
        note(ui, format!("{done} of {} checklist lines complete", l.check.len()));
    });
    ui.columns(2, |cols| {
        for (w, ui) in cols.iter_mut().enumerate() {
            card(ui, |ui| {
                ui.label(RichText::new(NAMES[w].to_uppercase()).size(18.0).strong().color(TINT[w]));
                ui.add_space(6.0);
                let cash: i64 = l.cash.iter().filter(|(c, _)| c.inv == w).map(|(_, n)| *n).sum();
                let stash: i64 = l.stash.iter().filter(|(c, _)| c.inv == w).map(|(_, n)| *n).sum();
                let bank: i64 = l.bank.iter().filter(|(c, _)| c.inv == w).map(|(_, n)| *n).sum();
                ui.horizontal_wrapped(|ui| {
                    stat_tile(ui, "WALLET", format!("${cash}"), ORANGE);
                    stat_tile(ui, "STASH", format!("${stash}"), ORANGE);
                    stat_tile(ui, "BANK", format!("${bank}"), TEAL);
                });
                if let Some(e) = l.attrs.get(w) {
                    ui.add_space(6.0);
                    for (i, (_, label)) in attrs::BARS.iter().enumerate() {
                        meter(ui, ("ov-bar", w, i), e.bars[i] as f32 / attrs::BAR_MAX as f32, TINT[w], format!("{label} {}", e.bars[i]));
                    }
                }
            });
        }
    });
    card(ui, |ui| {
        ui.label(RichText::new("QUICK ACTIONS").small().color(MUTED));
        ui.horizontal_wrapped(|ui| {
            if ui.button("Max all money").clicked() {
                for (c, n) in &mut l.cash { let _ = c; *n = money::CASH_MAX; }
                for (c, n) in &mut l.stash { *n = c.max; }
                for (b, n) in &mut l.bank { *n = b.max; }
            }
            if ui.button("Max bars and skills").clicked() {
                for e in &mut l.attrs {
                    e.bars = [attrs::BAR_MAX; 4];
                    e.skills = attrs::SKILL_MAX;
                }
            }
            if ui.button("Complete checklist").clicked() {
                for (c, n) in &mut l.check { *n = c.max.unwrap_or(*n); }
            }
        });
        ui.add_space(4.0);
        if total == 0 {
            note(ui, "No pending changes.");
        } else {
            ui.label(RichText::new(format!("{total} pending change(s), press Install below to write them.")).color(TEAL));
        }
    });
}

fn card(ui: &mut egui::Ui, add: impl FnOnce(&mut egui::Ui)) {
    egui::Frame::new().fill(CARD).corner_radius(14).inner_margin(16).stroke(egui::Stroke::new(1.0, EDGE)).show(ui, |ui| {
        ui.set_width(ui.available_width());
        add(ui);
    });
    ui.add_space(10.0);
}

fn heading(ui: &mut egui::Ui, title: &str, hint: &str) {
    ui.label(RichText::new(title).size(20.0).strong().color(Color32::WHITE));
    if !hint.is_empty() {
        ui.label(RichText::new(hint).color(MUTED));
    }
    ui.add_space(8.0);
}

fn note(ui: &mut egui::Ui, text: impl Into<String>) {
    ui.label(RichText::new(text.into()).small().color(MUTED));
}

fn accent_button(text: &str, color: Color32) -> egui::Button<'static> {
    egui::Button::new(RichText::new(text.to_string()).strong().color(Color32::BLACK)).fill(color).corner_radius(10).min_size(egui::vec2(0.0, 34.0))
}

/// Slider with quick-set buttons and the value stored in the save.
fn money_row(ui: &mut egui::Ui, new: &mut i64, saved: i64, max: i64, presets: &[i64]) {
    ui.scope(|ui| {
        ui.spacing_mut().slider_width = (ui.available_width() - 120.0).max(60.0);
        ui.add(egui::Slider::new(new, 0..=max).prefix("$"));
    });
    ui.horizontal_wrapped(|ui| {
        for &v in presets {
            if ui.small_button(if v == max { "MAX".to_string() } else { format!("{v}") }).clicked() {
                *new = v;
            }
        }
        let t = if *new != saved { format!("in save ${saved}  ->  ${new}") } else { format!("in save ${saved}") };
        ui.label(RichText::new(t).small().color(if *new != saved { TEAL } else { MUTED }));
    });
}

fn money_tab(ui: &mut egui::Ui, l: &mut Loaded) {
    heading(ui, "Money", "Wallet cash, safehouse stash and BuckMe bank accounts for each character.");
    if l.cash.is_empty() {
        note(ui, "No cash row: the game stores none while cash is 0. Pick up cash in-game, save, then load again.");
    }
    ui.columns(2, |cols| {
        for (w, ui) in cols.iter_mut().enumerate() {
            card(ui, |ui| {
                ui.label(RichText::new(NAMES[w].to_uppercase()).size(18.0).strong().color(TINT[w]));
                for (item, new) in l.cash.iter_mut().filter(|(c, _)| c.inv == w) {
                    ui.add_space(6.0);
                    ui.label(RichText::new("WALLET CASH").small().color(MUTED));
                    money_row(ui, new, item.value, money::CASH_MAX, &[0, 5000, money::CASH_MAX]);
                }
                for (item, new) in l.stash.iter_mut().filter(|(c, _)| c.inv == w) {
                    ui.add_space(6.0);
                    ui.label(RichText::new("SAFEHOUSE STASH  (boxes of $20,000)").small().color(MUTED));
                    let max = item.max;
                    money_row(ui, new, item.value, max, &[0, 100000, max]);
                }
                for (item, new) in l.bank.iter_mut().filter(|(c, _)| c.inv == w) {
                    ui.add_space(6.0);
                    ui.label(RichText::new(if item.savings { "FAMILY SAVINGS" } else { "BUCKME CHECKING  (shared by both)" }).small().color(MUTED));
                    money_row(ui, new, item.value, item.max, &[0, 5000, item.max]);
                }
                if !l.bank.iter().any(|(c, _)| c.inv == w) && l.bank.iter().any(|(c, _)| !c.savings) {
                    ui.add_space(6.0);
                    ui.label(RichText::new("BuckMe checking is shared. Edit it on the other character's card.").small().color(MUTED));
                }
            });
        }
    });
}

fn attributes_tab(ui: &mut egui::Ui, l: &mut Loaded) {
    heading(ui, "Attributes", "Capacity bars, skills, special meter, body levels and body armour.");
    ui.columns(2, |cols| {
        for (who, (e, ui)) in l.attrs.iter_mut().zip(cols.iter_mut()).enumerate() {
            ui.style_mut().spacing.slider_width = 110.0;
            card(ui, |ui| {
                ui.label(RichText::new(e.orig.name.to_uppercase()).size(18.0).strong().color(TINT[who.min(1)]));
                ui.add_space(4.0);
                for (i, (_, label)) in attrs::BARS.iter().enumerate() {
                    ui.horizontal(|ui| {
                        ui.add(egui::Slider::new(&mut e.bars[i], 0..=attrs::BAR_MAX).text(*label));
                        if ui.small_button("MAX").clicked() {
                            e.bars[i] = attrs::BAR_MAX;
                        }
                    });
                }
                ui.horizontal(|ui| {
                    ui.add(egui::Slider::new(&mut e.skills, 1..=attrs::SKILL_MAX).text("skills (raise only)"));
                    if ui.small_button("MAX").clicked() {
                        e.skills = attrs::SKILL_MAX;
                    }
                });
                ui.checkbox(&mut e.fill, "fill special meter");
                if let Some((_, new)) = &mut e.levels {
                    ui.add_space(4.0);
                    for (i, label) in physique::LEVEL_LABELS.iter().enumerate() {
                        // the game's menu counts these from 1
                        let mut shown = new[i] + 1;
                        if ui.add(egui::Slider::new(&mut shown, 1..=physique::level_max(who, i) + 1).text(format!("{label} level"))).changed() {
                            new[i] = shown - 1;
                        }
                    }
                }
                let top = e.levels.is_some_and(|(_, n)| n[0] >= physique::level_max(who, 0));
                if let Some((_, w)) = &mut e.weight {
                    let mut shown = if top { 1 } else { *w + 1 };
                    if ui.add_enabled(!top, egui::Slider::new(&mut shown, 1..=4).text("weight level")).changed() {
                        *w = shown - 1;
                    }
                    note(ui, if top { "Top strength keeps weight at 1 in the game." } else { "1 is the slimmest." });
                }
                if let Some(v) = &e.vest {
                    ui.add_space(4.0);
                    if !v.owned {
                        note(ui, "No body armour owned. Buy a vest in-game first.");
                    } else {
                        let keep = !e.remove_vest;
                        ui.add_enabled(keep, egui::Checkbox::new(&mut e.refill, "full vest armour"));
                        ui.add_enabled(keep && v.can_wear(), egui::Checkbox::new(&mut e.wear, "wear the vest (experimental)"));
                        ui.checkbox(&mut e.remove_vest, "remove body armour (lets you buy a new vest and pick its colour)");
                        note(ui, format!("vest: {}, armour {} of {}", if v.worn { "worn" } else { "not worn" }, v.armour, v.max));
                    }
                }
                ui.add_space(4.0);
                note(ui, format!("in save: bars {:?}, lowest skill {}, meter {}", e.orig.bars, e.orig.skill_min, e.orig.meter));
            });
        }
    });
}

fn outfits_tab(ui: &mut egui::Ui, l: &mut Loaded) {
    heading(ui, "Outfits", "Installing adds an outfit's missing clothes to the wardrobe. \"not ownable\" pieces are no wardrobe item; the game may drop them.");
    for (who, o) in l.outfits.iter_mut().enumerate() {
        card(ui, |ui| {
            ui.label(RichText::new(["LUCIA", "JASON"][who]).size(16.0).strong().color(ORANGE));
            ui.add_space(4.0);
            let label = |i: usize| {
                let r = &outfits::bundled()[i];
                let lacking: Vec<u32> = r.4.iter().map(|k| k.0).filter(|g| !o.owned.contains(g)).collect();
                let adds = lacking.iter().filter(|&&g| wardrobe::can_grant(who, g)).count();
                match (adds, lacking.len() - adds) {
                    (0, 0) => format!("{} - owned", r.1),
                    (a, 0) => format!("{} - adds {a}", r.1),
                    (a, n) => format!("{} - adds {a}, {n} not ownable", r.1),
                }
            };
            for n in 0..o.slots.len() {
                let shown = match o.picks[n] {
                    None => format!("keep: {}", o.slots[n]),
                    Some(None) => "empty the slot".into(),
                    Some(Some(i)) => label(i),
                };
                egui::ComboBox::from_id_salt(("outfit", who, n)).width(ui.available_width().min(520.0)).selected_text(shown).show_ui(ui, |ui| {
                    ui.selectable_value(&mut o.picks[n], None, format!("keep: {}", o.slots[n]));
                    ui.selectable_value(&mut o.picks[n], Some(None), "empty the slot");
                    for &(i, _) in &o.choices {
                        ui.selectable_value(&mut o.picks[n], Some(Some(i)), label(i));
                    }
                });
            }
        });
    }
}

fn stats_tab(ui: &mut egui::Ui, l: &mut Loaded) {
    heading(ui, "Stats", "Edit any stat in the save by name. Applied last on install, so it overrides the other tabs.");
    card(ui, |ui| {
        ui.add(egui::TextEdit::singleline(&mut l.stat_query).hint_text("search by name or owner, e.g. money charlucia").desired_width(ui.available_width()));
        let words: Vec<String> = l.stat_query.to_lowercase().split_whitespace().map(String::from).collect();
        if words.is_empty() {
            note(ui, format!("{} stats. Type to search.", l.stats.len()));
        } else {
            let hits: Vec<&stats::Stat> = l.stats.iter().filter(|s| {
                let t = format!("{} {}", s.name, s.owner).to_lowercase();
                words.iter().all(|w| t.contains(w))
            }).collect();
            note(ui, format!("{} matches{}", hits.len(), if hits.len() > 100 { ", first 100 shown" } else { "" }));
            ui.add_space(4.0);
            for s in hits.into_iter().take(100) {
                let mut text = l.stat_edits.get(&s.at).cloned().unwrap_or_else(|| s.value.clone());
                ui.horizontal(|ui| {
                    if ui.add(egui::TextEdit::singleline(&mut text).id_salt(("stat", s.at)).desired_width(110.0)).changed() {
                        if text == s.value {
                            l.stat_edits.remove(&s.at);
                        } else {
                            l.stat_edits.insert(s.at, text.clone());
                        }
                    }
                    ui.label(RichText::new(&s.name).strong());
                    ui.label(RichText::new(format!("{}  {}", s.owner, s.kind)).small().color(MUTED));
                    if let Err(e) = stats::token(s.kind, &text) {
                        ui.colored_label(PINK, e);
                    }
                });
            }
        }
        if !l.stat_edits.is_empty() {
            ui.add_space(6.0);
            ui.horizontal(|ui| {
                ui.label(RichText::new(format!("{} stat(s) changed", l.stat_edits.len())).color(TEAL));
                if ui.button("Discard stat changes").clicked() {
                    l.stat_edits.clear();
                }
            });
        }
    });
}

fn cheats_tab(ui: &mut egui::Ui, l: &mut Loaded) {
    heading(ui, "Cheats", "Unlocks story-mode cheats. In game: press up for the phone, hold L1 + R1, then press the buttons.");
    if l.cheats.is_empty() {
        card(ui, |ui| note(ui, "This save has no cheat unlock lists."));
        return;
    }
    egui::Frame::new().fill(Color32::from_rgb(70, 40, 20)).stroke(egui::Stroke::new(1.0, ORANGE)).corner_radius(10).inner_margin(12).show(ui, |ui| {
        ui.label(RichText::new("Warning: cheats limit the game").strong().color(ORANGE));
        ui.label("Using a cheat in game stops you from saving and turns off other features. Save first, keep a backup, and only use a cheat when you are done with that session. Unlocking one here does not use it.");
    });
    ui.add_space(8.0);
    card(ui, |ui| {
        let open = l.cheats.iter().filter(|r| !(r.unlocked && r.done)).count();
        ui.horizontal(|ui| {
            ui.label(RichText::new(format!("{} of {} unlocked", l.cheats.len() - open, l.cheats.len())).size(18.0).strong().color(GREEN));
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if ui.add_enabled(open > 0, accent_button("Unlock all", TEAL)).clicked() {
                    for (r, p) in l.cheats.iter().zip(&mut l.cheat_pick) {
                        *p = !(r.unlocked && r.done);
                    }
                }
                if ui.button("Clear").clicked() {
                    l.cheat_pick.iter_mut().for_each(|p| *p = false);
                    l.story_pick = false;
                }
            });
        });
        ui.add_enabled(!l.story_have, egui::Checkbox::new(&mut l.story_pick, "usable before the story ends"));
        if l.story_have {
            note(ui, "already set in this save");
        }
    });
    card(ui, |ui| {
        egui::Grid::new("cheat-grid").num_columns(3).spacing([18.0, 6.0]).striped(true).show(ui, |ui| {
            for (r, p) in l.cheats.iter().zip(&mut l.cheat_pick) {
                if r.unlocked && r.done {
                    ui.label(RichText::new(format!("  {}", r.cheat.name)).color(GREEN));
                    ui.label(RichText::new(r.cheat.buttons).small().color(MUTED));
                    ui.label(RichText::new("unlocked").small().color(GREEN));
                } else {
                    ui.checkbox(p, r.cheat.name);
                    ui.label(RichText::new(r.cheat.buttons).small().color(MUTED));
                    ui.label(RichText::new(if r.unlocked { "unlock half set" } else { "locked" }).small().color(ORANGE));
                }
                ui.end_row();
            }
        });
    });
}

fn collectibles_tab(ui: &mut egui::Ui, l: &mut Loaded) {
    heading(ui, "Collectibles", "Tick what to complete, then install. Nothing here is confirmed in game yet.");
    if l.items.is_empty() {
        card(ui, |ui| note(ui, "This save has no collectible tables."));
    }
    for it in &mut l.items {
        let done = it.found >= it.total;
        card(ui, |ui| {
            ui.horizontal(|ui| {
                ui.vertical(|ui| {
                    ui.horizontal(|ui| {
                        ui.label(RichText::new(it.name).size(17.0).strong());
                        if it.experimental {
                            ui.label(RichText::new("EXPERIMENTAL").small().strong().color(ORANGE));
                        }
                    });
                    ui.label(RichText::new(it.note).small().color(MUTED));
                });
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if done {
                        ui.label(RichText::new("Complete").strong().color(GREEN));
                    } else {
                        ui.checkbox(&mut it.pick, "Complete it");
                    }
                });
            });
            let shown = if it.pick { it.total } else { it.found };
            ui.add(egui::ProgressBar::new(shown as f32 / it.total.max(1) as f32).fill(if done || it.pick { GREEN } else { TEAL }).text(format!("{shown} / {}", it.total)));
        });
    }
}

fn checklist_tab(ui: &mut egui::Ui, l: &mut Loaded) {
    heading(ui, "100% Checklist", "");
    card(ui, |ui| {
        ui.horizontal(|ui| {
            if let Some(o) = l.overall {
                ui.label(RichText::new(format!("{o:.2}%")).size(28.0).strong().color(GREEN));
                ui.vertical(|ui| {
                    ui.label(RichText::new("100% COMPLETION, all 35 lines").strong());
                    let story = l.story.map_or(String::new(), |s| format!("Story is {s:.0}% of it (the load menu shows this). "));
                    ui.label(RichText::new(format!("{story}Story is half the weight and is not editable here.")).small().color(MUTED));
                });
            }
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if ui.add(accent_button("Complete every line", TEAL)).clicked() {
                    for (c, n) in &mut l.check {
                        *n = c.max.unwrap_or(*n);
                    }
                }
            });
        });
        ui.add_space(6.0);
        ui.add(egui::TextEdit::singleline(&mut l.check_query).hint_text("filter lines, e.g. stunt").desired_width(ui.available_width()));
    });
    let q = l.check_query.to_lowercase();
    let mut i = 0;
    while i < l.check.len() {
        let section = l.check[i].0.section;
        let mut j = i;
        while j < l.check.len() && l.check[j].0.section == section {
            j += 1;
        }
        let done = l.check[i..j].iter().filter(|(c, n)| Some(*n) == c.max).count();
        let any = l.check[i..j].iter().any(|(c, _)| q.is_empty() || c.label.to_lowercase().contains(&q));
        if any {
            let color = if done == j - i { GREEN } else { ORANGE };
            egui::CollapsingHeader::new(RichText::new(format!("{section}   {done}/{}", j - i)).size(15.0).strong().color(color))
                .id_salt(("sec", section))
                .open(if q.is_empty() { None } else { Some(true) })
                .show(ui, |ui| {
                    for (item, new) in l.check[i..j].iter_mut().filter(|(c, _)| q.is_empty() || c.label.to_lowercase().contains(&q)) {
                        let max = item.max.unwrap_or(0);
                        ui.horizontal(|ui| {
                            ui.add(egui::Slider::new(new, 0..=max).text(item.label));
                            if ui.small_button("MAX").clicked() {
                                *new = max;
                            }
                        });
                    }
                });
        }
        i = j;
    }
    if q.is_empty() {
        egui::CollapsingHeader::new(RichText::new("Read-only lines").size(15.0).strong().color(MUTED)).show(ui, |ui| {
            for (label, text) in &l.check_ro {
                ui.label(RichText::new(*label).strong());
                ui.label(RichText::new(text).color(MUTED));
                ui.add_space(4.0);
            }
        });
    }
    ui.add_space(10.0);
    note(ui, "The game rebuilds these from its own item lists when it next saves; lines it tracks by items (cards, WAiNK, styles, underwater, magazines) are not editable.");
}

impl eframe::App for App {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let mut action: Option<&str> = None;
        let counts = self.loaded.as_ref().map(pending).unwrap_or([0; 9]);
        let total: usize = counts.iter().sum();
        self.poll_update();

        egui::Panel::left("slots").exact_size(240.0).frame(egui::Frame::new().fill(PANEL).inner_margin(16)).show(ui, |ui| {
            ui.label(RichText::new("VAULT").size(30.0).strong().color(PINK));
            ui.label(RichText::new("SAVE EDITOR").size(20.0).strong().color(PINK));
            ui.label(RichText::new("GTA VI PC saves").color(MUTED));
            ui.add_space(20.0);
            ui.label(RichText::new("SAVE SLOTS").small().color(MUTED));
            ui.add_space(4.0);
            let mut clicked = None;
            for (i, s) in self.slots.iter().enumerate() {
                let sel = i == self.sel;
                let (fg, sub) = if sel { (Color32::BLACK, Color32::from_rgb(60, 36, 10)) } else { (Color32::WHITE, MUTED) };
                let mut job = egui::text::LayoutJob::default();
                job.append(&format!("{}\n", self.titles[i]), 0.0, egui::TextFormat { color: fg, font_id: egui::FontId::proportional(15.0), ..Default::default() });
                job.append(&format!("{}  v{}", s.name, s.version), 0.0, egui::TextFormat { color: sub, font_id: egui::FontId::proportional(11.0), ..Default::default() });
                let b = egui::Button::new(job).fill(if sel { ORANGE } else { CARD }).corner_radius(10).min_size(egui::vec2(ui.available_width(), 46.0));
                if ui.add(b).clicked() {
                    clicked = Some(i);
                }
            }
            if let Some(i) = clicked {
                self.sel = i;
                self.loaded = None;
                self.reload_backups();
            }
            ui.add_space(8.0);
            if ui.add(egui::Button::new("Rescan folders").corner_radius(10).min_size(egui::vec2(ui.available_width(), 30.0))).clicked() {
                action = Some("refresh");
            }
            if self.loaded.is_some() || true {
                ui.add_space(14.0);
                let mut group = "";
                for (i, (t, name, g)) in TABS.iter().enumerate() {
                    if self.loaded.is_none() && *t != Tab::Backups {
                        continue;
                    }
                    if *g != group {
                        group = g;
                        ui.add_space(8.0);
                        ui.label(RichText::new(*g).small().color(MUTED));
                    }
                    let on = self.tab == *t;
                    let text = if counts[i] > 0 { format!("{name}   {}", counts[i]) } else { name.to_string() };
                    let fade = ui.ctx().animate_bool_with_time(ui.scope_id().with(("tab", i)), on, 0.15);
                    let b = egui::Button::new(RichText::new(text).strong().color(if on { Color32::BLACK } else { Color32::WHITE }))
                        .fill(PANEL.lerp_to_gamma(PINK, fade))
                        .corner_radius(8)
                        .min_size(egui::vec2(ui.available_width(), 32.0));
                    if ui.add(b).clicked() {
                        self.tab = *t;
                    }
                }
            }
            ui.with_layout(egui::Layout::bottom_up(egui::Align::LEFT), |ui| {
                if ui.small_button("About, credits and license").clicked() {
                    self.show_credits = true;
                }
                ui.label(RichText::new("Based on Save Garage by NotHGM").small().color(MUTED));
                note(ui, "Close the game and launcher before installing.");
            });
        });

        egui::Panel::bottom("bar").frame(egui::Frame::new().fill(PANEL).inner_margin(egui::Margin::symmetric(20, 12))).show(ui, |ui| {
            ui.horizontal(|ui| {
                let (ok, m) = &self.status;
                ui.label(RichText::new(if m.is_empty() { "Ready." } else { m }).color(if m.is_empty() { MUTED } else if *ok { GREEN } else { RED }));
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if self.loaded.is_some() {
                        let label = if total == 0 { "Install into the game".to_string() } else { format!("Install {total} change{}", if total == 1 { "" } else { "s" }) };
                        if ui.add_enabled(total > 0, accent_button(&label, PINK)).on_hover_text("Makes a backup first").clicked() {
                            action = Some("apply");
                        }
                        if total > 0 && ui.button("Discard changes").clicked() {
                            action = Some("load");
                        }
                    }
                });
            });
        });

        egui::CentralPanel::default().frame(egui::Frame::new().fill(BG).inner_margin(20)).show(ui, |ui| {
            let slot_name = self.slots.get(self.sel).map(|s| s.name.clone());
            let Some(slot_name) = slot_name else {
                ui.label(RichText::new("No save slots found.").size(18.0).color(MUTED));
                return;
            };
            ui.horizontal(|ui| {
                ui.vertical(|ui| {
                    ui.label(RichText::new(&self.titles[self.sel]).size(22.0).strong());
                    ui.label(RichText::new(format!("{slot_name}   {}", self.loaded.as_ref().map_or("not loaded", |l| l.title.as_str()))).small().color(MUTED));
                });
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    let label = if self.loaded.is_some() { "Reload slot" } else { "Load slot" };
                    if ui.add(accent_button(label, TEAL)).clicked() {
                        action = Some("load");
                    }
                });
            });
            ui.add_space(8.0);
            let tab = if self.loaded.is_none() { Tab::Backups } else { self.tab };
            egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
                ui.style_mut().spacing.slider_width = 240.0;
                if self.loaded.is_none() {
                    card(ui, |ui| {
                        note(ui, "Pick a slot on the left and press Load slot. The slot without \"(Autosave)\" is the one the load menu shows.");
                    });
                }
                if let Some(l) = &mut self.loaded {
                    match tab {
                        Tab::Overview => overview_tab(ui, l, total),
                        Tab::Money => money_tab(ui, l),
                        Tab::Attributes => attributes_tab(ui, l),
                        Tab::Outfits => outfits_tab(ui, l),
                        Tab::Stats => stats_tab(ui, l),
                        Tab::Cheats => cheats_tab(ui, l),
                        Tab::Collectibles => collectibles_tab(ui, l),
                        Tab::Checklist => checklist_tab(ui, l),
                        Tab::Backups => {}
                    }
                }
                if tab == Tab::Backups {
                    heading(ui, "Backups", "Every install first copies the slot to Documents\\gta6-save-backups.");
                    card(ui, |ui| {
                        if ui.add_enabled(!self.slots.is_empty(), egui::Button::new("Save unencrypted copy"))
                            .on_hover_text("Decrypted data of the selected slot as it is on disk, without pending edits. Saved to Documents\\gta6-save-exports. The game cannot load it.")
                            .clicked()
                        {
                            action = Some("export");
                        }
                        ui.separator();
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
                }
            });
        });
        let (mut check_now, mut update_to) = (false, None);
        egui::Window::new("About Vault Save Editor").open(&mut self.show_credits).collapsible(false).default_width(480.0).show(ui.ctx(), |ui| {
            ui.label("Vault Save Editor, a save editor for GTA VI PC saves. Free software under the GNU General Public License version 3 only; it comes with no warranty.");
            ui.add_space(6.0);
            ui.label(RichText::new("Based on Save Garage by NotHGM (https://github.com/NotHGM/save-garage)").strong());
            ui.hyperlink_to("github.com/NotHGM/save-garage", "https://github.com/NotHGM/save-garage");
            ui.add_space(6.0);
            ui.label("This is a modified version of Save Garage, rewritten in Rust. It is not the official Save Garage; NotHGM does not make, check or support it.");
            ui.add_space(6.0);
            ui.label("Also credited by Save Garage: gta6-save-editor by CoreyLyu76 and GTA-VI-61-CheatCodes-Unlocker by EizoVoid (the cheat mapping), both GPL v3.");
            ui.add_space(6.0);
            ui.label(RichText::new("Not affiliated with Rockstar Games or Take-Two Interactive. Grand Theft Auto VI is their trademark and property.").small().color(MUTED));
            ui.hyperlink_to("Source code and license", "https://github.com/j0p3s/gta_pc_vault_save_editor");
            ui.separator();
            ui.label(format!("Version {}", env!("CARGO_PKG_VERSION")));
            match &self.update {
                Update::Busy(label, _) => {
                    ui.spinner();
                    ui.label(*label);
                }
                Update::Available(v) => {
                    ui.label(format!("Version {v} is available."));
                    if total > 0 {
                        ui.label(RichText::new("Install or discard your pending changes first: updating restarts the editor.").color(MUTED));
                    }
                    if ui.add_enabled(total == 0, egui::Button::new("Update and restart")).clicked() {
                        update_to = Some(v.clone());
                    }
                }
                state => {
                    match state {
                        Update::UpToDate => {
                            ui.label("You have the latest version.");
                        }
                        Update::Failed(e) => {
                            ui.label(RichText::new(e).color(RED));
                        }
                        _ => {}
                    }
                    if ui.button("Check for updates").on_hover_text("Contacts github.com. Nothing is sent about your saves.").clicked() {
                        check_now = true;
                    }
                }
            }
        });
        if check_now {
            self.background(ui.ctx(), "Checking...", || match update::check(env!("CARGO_PKG_VERSION")) {
                Ok(Some(v)) => Update::Available(v),
                Ok(None) => Update::UpToDate,
                Err(e) => Update::Failed(e),
            });
        }
        if let Some(v) = update_to {
            self.background(ui.ctx(), "Downloading...", move || match update::download(&v) {
                Ok(bytes) => Update::Ready(bytes),
                Err(e) => Update::Failed(e),
            });
        }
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
            Some("export") => match self.export() {
                Ok(m) => self.say(true, m),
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
    update::cleanup();
    let opts = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default().with_inner_size([1100.0, 760.0]).with_min_inner_size([860.0, 560.0]).with_title("Vault Save Editor").with_icon(eframe::icon_data::from_png_bytes(include_bytes!("../assets/icon.png")).expect("assets/icon.png")),
        ..Default::default()
    };
    eframe::run_native("Vault Save Editor", opts, Box::new(|cc| {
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
