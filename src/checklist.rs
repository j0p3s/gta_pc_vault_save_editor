// SPDX-License-Identifier: GPL-3.0-only
//! The 100% checklist (PROGRESS / STATS / GENERAL), ported from Save Garage's checklist.py (GPL v3).
//! Each line keeps a cached percentage `totalprogressmade.<category>`; the game rebuilds it from a counter in the
//! stats section, and the overall "100% COMPLETION" figure from the 35 percentages. This module edits the counter,
//! the cached percentage and the overall figure in place, like the money edits.
use crate::jsav::{name_hash, Jsav};
use crate::money::{find, SEC_STAT};
use serde_json::Value;

const K_BASE: &str = "$0x92f37a48";
const K_QUAL: &str = "$0x4d20ff5b";
const K_OWNER: &str = "$0x46be9d78";
const K_VAL: &str = "$0x450ce2f0";
const T_BASE: &str = "$0x50983a95";
const T_QUAL: &str = "$0x592f1d24";
const T_OWNER: &str = "$0xe93457ea";
/// Typed stat groups: (key, is float).
const GROUPS: [(&str, bool); 9] = [
    ("$0x085ee24c", false),
    ("$0x0d49085d", true),
    ("$0x77096582", false),
    ("$0x21b27639", false),
    ("$0x456ae73c", false),
    ("$0xa17a2c2b", false),
    ("$0x40ee3695", false),
    ("$0x97232209", false),
    ("$0x35e4daa8", false),
];
const TP: &str = "totalprogressmade";
const STORY_OWNER: &str = "story000";

#[derive(Clone, Copy)]
pub(crate) enum N {
    Z,
    S(&'static str),
    H(u32),
}

impl N {
    pub(crate) fn h(self) -> u32 {
        match self {
            N::Z => 0,
            N::S(s) => name_hash(s),
            N::H(x) => x,
        }
    }
}

struct Line {
    key: &'static str,
    qual: N,
    label: &'static str,
    section: &'static str,
    of: Option<i64>,
    weight: u32,
    counter: Option<(N, N, N)>,
}

const ST: N = N::S(STORY_OWNER);
const S_STORY: &str = "STORY & TASKS";
const S_EXPLORE: &str = "EXPLORATION & ACTIVITIES";
const S_DISCOVERY: &str = "DISCOVERY";

const fn l(key: &'static str, qual: N, label: &'static str, section: &'static str, of: Option<i64>, weight: u32, counter: Option<(N, N, N)>) -> Line {
    Line { key, qual, label, section, of, weight, counter }
}

/// Screen order. `counter` = (base, qualifier, owner).
static LINES: [Line; 35] = [
    l("story", N::S("story"), "STORY COMPLETION", S_STORY, None, 50, None),
    l("optionaltasks", N::S("optionaltasks"), "OPTIONAL TASKS COMPLETED", S_STORY, Some(100), 6, Some((N::S("sidetaskscompleted"), N::Z, ST))),
    l("gangs", N::S("allgangs"), "GANG OPERATIONS CLEARED", S_STORY, Some(39), 3, Some((N::S("ganglocationscleared"), N::S("allgangs"), ST))),
    l("bankjobs", N::S("bankrobbery"), "BANK JOBS FULLY COMPLETED", S_STORY, Some(22), 2, Some((N::H(0x85209c63), N::S("bankrobbery"), ST))),
    l("paydayloans", N::S("paydayloanrobbery"), "PAYDAY LOAN JOBS FULLY COMPLETED", S_STORY, Some(7), 2, Some((N::H(0x85209c63), N::S("paydayloanrobbery"), ST))),
    l("smashngrabs", N::S("smashngrabsrobbery"), "SMASH 'N' GRABS FULLY COMPLETED", S_STORY, Some(34), 2, Some((N::H(0x85209c63), N::S("smashngrabsrobbery"), ST))),
    l("stickups", N::S("holdupsrobbery"), "STICK UPS FULLY COMPLETED", S_STORY, Some(50), 2, Some((N::H(0x85209c63), N::S("holdupsrobbery"), ST))),
    l("narcotics", N::S("solddrugs"), "NARCOTICS FENCED ($)", S_STORY, Some(100000), 2, Some((N::S("lifetimemoneyearned"), N::S("solddrugs"), ST))),
    l("jewelry", N::S("soldjewelry"), "JEWELRY FENCED ($)", S_STORY, Some(100000), 2, Some((N::S("lifetimemoneyearned"), N::S("soldjewelry"), ST))),
    l("markedbills", N::S("soldcash"), "MARKED BILLS FENCED ($)", S_STORY, Some(250000), 2, Some((N::S("lifetimemoneyearned"), N::S("soldcash"), ST))),
    l("vaults", N::S("bankvaultrobbed"), "VAULTS HIT", S_STORY, Some(8), 2, Some((N::S("robbedvaultsunique"), N::Z, ST))),
    l("vehiclesfenced", N::S("soldvehicles"), "VEHICLES FENCED ($)", S_STORY, Some(200000), 2, Some((N::S("lifetimemoneyearned"), N::S("soldvehicles"), ST))),
    l("kenton", N::S("soldkentontreasures"), "KENTON SETS COMPLETED", S_EXPLORE, Some(5), 1, Some((N::S("numcollected"), N::S("collectiblesetscompleted"), ST))),
    l("cardsets", N::S("soldsportscards"), "COLLECTIBLE CARD SETS FOUND", S_EXPLORE, Some(15), 1, None),
    l("waink", N::S("wainklocations"), "WAiNK LOCATIONS SCANNED", S_EXPLORE, Some(100), 1, None),
    l("underwater", N::H(0x3c1ff692), "UNDERWATER DISCOVERIES FOUND", S_EXPLORE, Some(33), 1, None),
    l("magazines", N::S("booksandmagazines"), "MAGAZINES, BOOKS & COMICS FOUND", S_EXPLORE, Some(30), 1, None),
    l("meditation", N::S("uniquemeditations"), "MEDITATION SPOTS COMPLETED", S_EXPLORE, Some(15), 1, Some((N::S("uniquemeditations"), N::Z, ST))),
    l("flamingos_or_playlists_1", N::H(0x66d7b9dd), "COCAINE FLAMINGOS DESTROYED or UNIQUE PLAYLISTS COMPLETED", S_EXPLORE, None, 1, None),
    l("flamingos_or_playlists_2", N::H(0x69ed6abb), "COCAINE FLAMINGOS DESTROYED or UNIQUE PLAYLISTS COMPLETED", S_EXPLORE, None, 1, None),
    l("styles", N::S("styles"), "DISCOVERED STYLES", S_EXPLORE, Some(70), 1, None),
    l("races", N::S("uniqueraceswon"), "UNIQUE RACES WON", S_EXPLORE, Some(30), 1, Some((N::S("uniqueraceswon"), N::Z, ST))),
    l("racechallenges", N::S("racechallenges"), "RACE CHALLENGE GOLD MEDALS", S_EXPLORE, Some(10), 1, Some((N::S("numgoldmedals"), N::S("racechallenges"), ST))),
    l("shootingranges", N::S("shootingrangegoldmedals"), "SHOOTING RANGE GOLD MEDALS", S_EXPLORE, Some(42), 1, Some((N::S("shootingrangegoldmedals"), N::Z, ST))),
    l("videogames", N::S("arcadegameany"), "VIDEO GAMES PLAYED", S_EXPLORE, Some(4), 1, Some((N::H(0x40af8eca), N::Z, N::S("arcadegameany")))),
    l("pool", N::S("pool"), "POOL OPPONENTS DEFEATED", S_EXPLORE, Some(5), 1, Some((N::S("opponentsdefeated"), N::S("pool"), ST))),
    l("minigolf", N::S("golfcoursescompleted"), "MINI GOLF LOCATIONS PLAYED", S_EXPLORE, Some(2), 1, Some((N::S("golfcoursescompleted"), N::Z, ST))),
    l("hoops", N::S("basketballhoopalllocations"), "BASKETBALL HOOPS", S_EXPLORE, Some(90), 1, Some((N::S("hoopscored"), N::S("basketballhoopalllocations"), ST))),
    l("drones", N::S("droneracesroutescompleted"), "DRONE TIME TRIALS COMPLETED", S_EXPLORE, Some(42), 1, Some((N::S("droneracesroutescompleted"), N::Z, ST))),
    l("stunts", N::S("totalstunts"), "STUNTS COMPLETED", S_EXPLORE, Some(300), 1, Some((N::S("uniquestuntscompleted"), N::S("totalstunts"), ST))),
    l("challenges", N::S("challengescompleted"), "CHALLENGES COMPLETED", S_EXPLORE, Some(70), 1, Some((N::S("challengescompleted"), N::Z, ST))),
    l("bret", N::H(0xa49f352b), "BRET'S TARGET DECKS", S_EXPLORE, Some(15), 1, Some((N::H(0xa49f352b), N::Z, ST))),
    l("vehicles", N::S("vehiclesdiscovered"), "BASE MODEL VEHICLES", S_DISCOVERY, Some(200), 1, Some((N::S("studied"), N::H(0x2b12592f), ST))),
    l("weapons", N::S("weaponsdiscovered"), "STANDARD ISSUE WEAPONS", S_DISCOVERY, Some(50), 1, Some((N::S("studied"), N::H(0x8dc8c123), ST))),
    l("animals", N::S("animalsdiscovered"), "ANIMALS", S_DISCOVERY, Some(100), 1, Some((N::S("studied"), N::S("animals"), ST))),
];

pub(crate) struct Group {
    pub(crate) key: &'static str,
    pub(crate) float: bool,
    pub(crate) base: Vec<i64>,
    pub(crate) qual: Vec<i64>,
    pub(crate) owner: Vec<i64>,
    pub(crate) vals: Vec<Value>,
}

pub(crate) struct Table {
    pub(crate) groups: Vec<Group>,
    pub(crate) base: Vec<u32>,
    pub(crate) qual: Vec<u32>,
    pub(crate) owner: Vec<u32>,
}

fn arr(v: Option<&Value>) -> Vec<Value> {
    match v {
        Some(Value::Object(o)) => o.get("$data").and_then(Value::as_array).cloned().unwrap_or_default(),
        Some(Value::Array(a)) => a.clone(),
        _ => vec![],
    }
}

fn ints(v: Option<&Value>) -> Vec<i64> {
    arr(v).iter().map(|x| x.as_i64().unwrap_or(-1)).collect()
}

fn names(v: Option<&Value>) -> Vec<u32> {
    ints(v).into_iter().map(|x| x as u32).collect()
}

impl Table {
    pub(crate) fn load(txt: &[u8]) -> Result<Table, String> {
        let v: Value = serde_json::from_slice(txt).map_err(|e| e.to_string())?;
        let root = &v["$0x7a47cb05"]["$0x0635cbd9"];
        let mut groups = vec![];
        for (key, float) in GROUPS {
            let Some(g) = root.get(key).filter(|g| g.is_object()) else { continue };
            let gr = Group { key, float, base: ints(g.get(K_BASE)), qual: ints(g.get(K_QUAL)), owner: ints(g.get(K_OWNER)), vals: arr(g.get(K_VAL)) };
            if gr.qual.len() != gr.base.len() || gr.owner.len() != gr.base.len() || gr.vals.len() != gr.base.len() {
                return Err("stats layout changed".into());
            }
            groups.push(gr);
        }
        Ok(Table { groups, base: names(root.get(T_BASE)), qual: names(root.get(T_QUAL)), owner: names(root.get(T_OWNER)) })
    }

    /// (group index, row) of the stat (base, qualifier, owner); qualifier hash 0 means none.
    pub(crate) fn row(&self, base: N, qual: N, owner: N) -> Option<(usize, usize)> {
        let (b, q, o) = (base.h(), qual.h(), owner.h());
        let bi = self.base.iter().position(|&x| x == b)? as i64;
        let oi = self.owner.iter().position(|&x| x == o)? as i64;
        let qi = if q == 0 { None } else { Some(self.qual.iter().position(|&x| x == q)? as i64) };
        for (g, gr) in self.groups.iter().enumerate() {
            for r in 0..gr.base.len() {
                if gr.base[r] == bi && gr.owner[r] == oi && match qi { Some(qi) => gr.qual[r] == qi, None => self.qual.get(gr.qual[r] as usize) == Some(&0) } {
                    return Some((g, r));
                }
            }
        }
        None
    }

    pub(crate) fn num(&self, at: (usize, usize)) -> f64 {
        self.groups[at.0].vals[at.1].as_f64().unwrap_or(0.0)
    }
}

fn f32r(x: f64) -> f32 {
    x as f32
}

/// The game's cached percentage for a counter (float32, capped at 100).
/// Highest counter that still changes the line: optional tasks count 0.99 each, so 102 reach 100%.
fn counter_max(key: &str, total: i64) -> i64 {
    if key == "optionaltasks" {
        102
    } else {
        total
    }
}

fn percent_for(key: &str, count: i64, total: i64) -> f32 {
    if key == "optionaltasks" {
        let a = f32r(count as f64 / 100.0);
        let b = f32r(a as f64 * f32r(0.99) as f64);
        return f32r(b as f64 * 100.0).min(100.0);
    }
    if total == 0 {
        return 0.0;
    }
    let q = f32r(count.min(total) as f64 / total as f64);
    f32r(q as f64 * 100.0)
}

fn overall_of(p: &[f32]) -> f32 {
    let mut acc = 0.0f32;
    for (ln, &pc) in LINES.iter().zip(p) {
        let w = f32r(ln.weight as f64 / 100.0);
        acc = f32r(acc as f64 + f32r(w as f64 * pc as f64) as f64);
    }
    acc
}

#[derive(Clone, Debug)]
pub struct CheckItem {
    pub key: &'static str,
    pub label: &'static str,
    pub section: &'static str,
    pub weight: u32,
    pub percent: Option<f32>,
    pub counter: Option<i64>,
    pub total: Option<i64>,
    /// Highest counter value the editor writes (the total, 102 for optional tasks).
    pub max: Option<i64>,
    /// The counter can be edited (its stat row exists in this save).
    pub editable: bool,
}

#[derive(Clone, Debug)]
pub struct Checklist {
    pub items: Vec<CheckItem>,
    pub overall: Option<f32>,
}

pub fn scan_checklist(j: &Jsav) -> Result<Checklist, String> {
    let t = Table::load(&j.secs[j.sec(SEC_STAT)?])?;
    let items = LINES
        .iter()
        .map(|ln| {
            let percent = t.row(N::S(TP), ln.qual, ST).map(|at| t.num(at) as f32);
            let cr = ln.counter.and_then(|(b, q, o)| t.row(b, q, o));
            CheckItem { key: ln.key, label: ln.label, section: ln.section, weight: ln.weight, percent, counter: cr.map(|at| t.num(at) as i64), total: ln.of, max: ln.of.map(|t| counter_max(ln.key, t)), editable: cr.is_some() && percent.is_some() && ln.of.is_some() }
        })
        .collect();
    let overall = t.row(N::S(TP), N::Z, ST).map(|at| t.num(at) as f32);
    Ok(Checklist { items, overall })
}

fn group_span(txt: &[u8], key: &str) -> Result<(usize, usize), String> {
    let p = find(txt, format!("\"{key}\":").as_bytes(), 0)?;
    let k = find(txt, format!("\"{K_VAL}\":").as_bytes(), p)?;
    let s = find(txt, b"[", k)? + 1;
    Ok((s, find(txt, b"]", s)?))
}

pub(crate) fn put(txt: &[u8], t: &Table, at: (usize, usize), new: &str) -> Result<Vec<u8>, String> {
    let g = &t.groups[at.0];
    let span = group_span(txt, g.key)?;
    let mut it: Vec<&[u8]> = txt[span.0..span.1].split(|&c| c == b',').collect();
    if it.len() != g.vals.len() {
        return Err("stats layout changed".into());
    }
    it[at.1] = new.as_bytes();
    Ok([&txt[..span.0], &it.join(&b','), &txt[span.1..]].concat())
}

pub(crate) fn fmt(float: bool, v: f64) -> String {
    if float {
        format!("{:.6}", v)
    } else {
        format!("{}", v as i64)
    }
}

/// Sets the counter of checklist line `key` (capped at the line's total), its cached percentage, and the overall figure.
pub fn set_counter(j: &mut Jsav, key: &str, count: i64) -> Result<i64, String> {
    let ln = LINES.iter().find(|l| l.key == key).ok_or("unknown checklist line")?;
    let ((b, q, o), total) = ln.counter.zip(ln.of).ok_or("this line has no editable counter")?;
    let i = j.sec(SEC_STAT)?;
    let nv = count.clamp(0, counter_max(ln.key, total));
    let t = Table::load(&j.secs[i])?;
    let cat = t.row(b, q, o).ok_or("counter missing in this save")?;
    let pat = t.row(N::S(TP), ln.qual, ST).ok_or("percentage missing in this save")?;
    let txt = put(&j.secs[i], &t, cat, &fmt(t.groups[cat.0].float, nv as f64))?;
    let t = Table::load(&txt)?;
    let txt = put(&txt, &t, pat, &fmt(true, percent_for(ln.key, nv, total) as f64))?;
    j.secs[i] = txt;
    refresh_overall(j)?;
    Ok(nv)
}

/// Recomputes the overall "100% COMPLETION" figure from the cached percentages.
pub fn refresh_overall(j: &mut Jsav) -> Result<f32, String> {
    let i = j.sec(SEC_STAT)?;
    let t = Table::load(&j.secs[i])?;
    let pcts: Vec<f32> = LINES.iter().map(|ln| t.row(N::S(TP), ln.qual, ST).map(|at| t.num(at) as f32).unwrap_or(0.0)).collect();
    let all = overall_of(&pcts);
    let at = t.row(N::S(TP), N::Z, ST).ok_or("overall figure missing in this save")?;
    j.secs[i] = put(&j.secs[i], &t, at, &fmt(true, all as f64))?;
    Ok(all)
}

/// Current value of the stat (base, qualifier, owner) by name, if the row exists.
pub(crate) fn stat_get(j: &Jsav, base: &str, qual: &str, owner: &str) -> Result<Option<f64>, String> {
    let t = Table::load(&j.secs[j.sec(SEC_STAT)?])?;
    Ok(t.row(N::H(name_hash(base)), N::H(name_hash(qual)), N::H(name_hash(owner))).map(|at| t.num(at)))
}

/// Sets an existing stat row; a missing row is left alone (returns false).
pub(crate) fn stat_set(j: &mut Jsav, base: &str, qual: &str, owner: &str, v: f64) -> Result<bool, String> {
    let i = j.sec(SEC_STAT)?;
    let t = Table::load(&j.secs[i])?;
    let Some(at) = t.row(N::H(name_hash(base)), N::H(name_hash(qual)), N::H(name_hash(owner))) else { return Ok(false) };
    j.secs[i] = put(&j.secs[i], &t, at, &fmt(t.groups[at.0].float, v))?;
    Ok(true)
}

const SEC_COMPLETION: u32 = 0x5299e475;

/// Story mission records (ScriptGameCompletion, type 1 or 3), if the section is readable.
fn story_records(j: &Jsav) -> Option<i64> {
    let v: Value = serde_json::from_slice(&j.secs[j.sec(SEC_COMPLETION).ok()?]).ok()?;
    let recs = v.get("$0x24d043f2")?.get(format!("$0x{SEC_COMPLETION:08x}"))?.get("$0x45a134ec")?.get("$0x7ed0c5af")?;
    let ty = format!("$0x{:08x}", name_hash("CompletionType"));
    let list = match recs {
        Value::Object(o) => o.get("$data")?.as_array()?,
        Value::Array(a) => a,
        _ => return None,
    };
    Some(list.iter().filter(|e| matches!(e.get(&ty).and_then(Value::as_i64), Some(1 | 3))).count() as i64)
}

/// Lines this editor does not change, with what the save says about them (label, text).
pub fn read_only(j: &Jsav) -> Vec<(&'static str, String)> {
    let mut out = vec![];
    let stored = scan_checklist(j).ok().and_then(|c| c.items.iter().find(|i| i.key == "story").and_then(|i| i.percent));
    let story = match (story_records(j), stored) {
        (Some(n), Some(p)) => {
            let exp = percent_for("optionaltasks", n, 100);
            let sync = if (exp - p).abs() <= 2e-6 { "matches" } else { "does not match" };
            format!("{n} story records = {exp:.2}%; stored {p:.2}% ({sync}). Rebuilt by the game from the mission records, so it is not editable here.")
        }
        (Some(n), None) => format!("{n} story records; percentage row missing in this save."),
        _ => "mission records not readable in this save.".into(),
    };
    out.push(("STORY COMPLETION", story));
    for (key, label, why) in [
        ("cardsets", "COLLECTIBLE CARD SETS FOUND", "editable under Collectibles (all or nothing: set to 15 of 15 once every card is found)"),
        ("waink", "WAiNK LOCATIONS SCANNED", "no counter is known; stays 0 in every reference save"),
        ("flamingos_or_playlists_1", "FLAMINGOS DESTROYED / PLAYLISTS COMPLETED (1)", "no counter is known"),
        ("flamingos_or_playlists_2", "FLAMINGOS DESTROYED / PLAYLISTS COMPLETED (2)", "no counter is known"),
        ("styles", "DISCOVERED STYLES", "editable under Collectibles (luxury watches only; magazine tattoos and hairstyles are not ported)"),
        ("magazines", "MAGAZINES, BOOKS & COMICS FOUND", "editable under Collectibles (book swaps are not ported)"),
        ("underwater", "UNDERWATER DISCOVERIES FOUND", "the reference does not split its 146 scan entries, so it is not editable"),
    ] {
        let pc = scan_checklist(j).ok().and_then(|c| c.items.iter().find(|i| i.key == key).and_then(|i| i.percent));
        out.push((label, format!("{}: {why}.", pc.map_or("not in this save".into(), |p| format!("{p:.2}%")))));
    }
    out
}

/// Items found on a line that has no counter (percentage * total / 100), if its row exists.
pub(crate) fn line_count(j: &Jsav, key: &str) -> Option<i64> {
    let ln = LINES.iter().find(|l| l.key == key)?;
    let t = Table::load(&j.secs[j.sec(SEC_STAT).ok()?]).ok()?;
    let pc = t.num(t.row(N::S(TP), ln.qual, ST)?);
    Some((pc * ln.of? as f64 / 100.0).round() as i64)
}

/// Sets the cached percentage of a counterless line to `count` of its total, then the overall figure.
pub(crate) fn set_line_count(j: &mut Jsav, key: &str, count: i64) -> Result<(), String> {
    let ln = LINES.iter().find(|l| l.key == key).ok_or("unknown checklist line")?;
    let total = ln.of.ok_or("line has no total")?;
    let i = j.sec(SEC_STAT)?;
    let t = Table::load(&j.secs[i])?;
    let at = t.row(N::S(TP), ln.qual, ST).ok_or("percentage missing in this save")?;
    j.secs[i] = put(&j.secs[i], &t, at, &fmt(true, percent_for(key, count.clamp(0, total), total) as f64))?;
    refresh_overall(j)?;
    Ok(())
}