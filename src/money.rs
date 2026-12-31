// SPDX-License-Identifier: GPL-3.0-only
//! Cash (wallet) editing, ported from Save Garage's money.py. Edits bytes in place and keeps the
//! stats mirrors (pocket cash 265, combined 274) in step.
use crate::jsav::{name_hash, Jsav};
use serde_json::Value;

const SEC_INV: u32 = 0xd3f59a5e;
pub(crate) const SEC_STAT: u32 = 0x0635cbd9;
pub const CASH_MAX: i64 = 20000;
const MONEY_ITEM: &str = "currency_cash";
const CASH_SLOT: &str = "slotid_currency_cash_20000";
const BOX_SLOT: &str = "slotid_currency_cash_container";
const BANKS_SLOT: &str = "slotid_banks";
const PENDING_ACCOUNT: u32 = 0x72151ac3;
const K_MAIN: &str = "$0xfc8f2620";
const K_GUID: &str = "$0xb4bfeab1";
const K_PARENT: &str = "$0xc5730137";
const K_ITEM: &str = "$0xbe8e255c";
const K_SLOT: &str = "$0x12ae4287";
const K_QTY: &str = "$0xe3fead7a";
const K_PARENTS: &str = "$0xd558e4da";
const K_FLAG: &str = "$0x63b44f39";
const K_ITEMS: &str = "$0xabb1e011";
const K_SUBLISTS: [&str; 4] = ["$0x6ebbccb1", "$0xc500ddf4", "$0x9098d12e", "$0x1085013f"];
const ITEM_MAX: usize = 5328;
const STASH_PREFERRED_BOX: i64 = 0xf03af3b9;
const K_STAT_NAMES: &str = "$0x50983a95";
const USUAL_CASH: usize = 265;
const USUAL_COMBINED: usize = 274;
const USUAL_STASH: usize = 266;
const USUAL_BANK: usize = 262;
const USUAL_SAVINGS: usize = 275;
/// Highest balance the editor writes to a bank account (the game's own limit is not known).
pub const BANK_MAX: i64 = 9_999_999;

#[derive(Clone, Debug)]
pub struct CashItem {
    pub inv: usize,
    pub idx: usize,
    pub value: i64,
}

struct Inv {
    guid: Vec<i64>,
    parent: Vec<i64>,
    item: Vec<i64>,
    slot: Vec<i64>,
    qty: Vec<i64>,
    parents: Vec<i64>,
    items_n: usize,
    used: std::collections::HashSet<i64>,
}

fn data(v: Option<&Value>) -> Vec<i64> {
    let a = match v {
        Some(Value::Object(o)) => o.get("$data").and_then(Value::as_array),
        Some(Value::Array(a)) => Some(a),
        _ => None,
    };
    a.map(|a| a.iter().map(|x| x.as_i64().unwrap_or(i64::MIN)).collect()).unwrap_or_default()
}

pub(crate) fn find(h: &[u8], n: &[u8], from: usize) -> Result<usize, String> {
    h.get(from..)
        .and_then(|s| s.windows(n.len()).position(|w| w == n))
        .map(|p| p + from)
        .ok_or_else(|| format!("{} not found", String::from_utf8_lossy(n)))
}

fn inventories(secs: &[u8]) -> Result<Vec<Inv>, String> {
    let v: Value = serde_json::from_slice(secs).map_err(|e| e.to_string())?;
    let list = v["$0x7a47cb05"]["$0xd3f59a5e"]["$0x789bdd41"].as_array().ok_or("inventories not found")?;
    Ok(list
        .iter()
        .map(|inv| {
            let f = inv.get(K_MAIN);
            let g = |k: &str| data(f.and_then(|f| f.get(k)));
            let (guid, parents) = (g(K_GUID), data(inv.get(K_PARENTS)));
            let mut used: std::collections::HashSet<i64> = guid.iter().chain(parents.iter()).copied().collect();
            for k in K_SUBLISTS {
                used.extend(data(inv.get(k).and_then(|x| x.get(K_GUID))));
            }
            Inv { guid, parent: g(K_PARENT), item: g(K_ITEM), slot: g(K_SLOT), qty: g(K_QTY), parents, items_n: data(inv.get(K_ITEMS)).len(), used }
        })
        .collect())
}

fn children(v: &Inv, row: usize) -> Vec<usize> {
    let Some(&g) = v.guid.get(row) else { return vec![] };
    let Some(p) = v.parents.iter().position(|&x| x == g) else { return vec![] };
    (0..v.guid.len()).filter(|&r| v.parent.get(r) == Some(&(p as i64)) && r != row).collect()
}

/// Rows of money kept in accounts (checking, savings, stash, pending), which are not wallet cash.
fn account_rows(v: &Inv) -> Vec<usize> {
    let (money, boxslot) = (name_hash(MONEY_ITEM) as i64, name_hash(BOX_SLOT) as i64);
    let mut seen = vec![];
    for root in ["bank_checking", "bank_savings", "property_storage"] {
        if let Some(r) = v.item.iter().position(|&i| i == name_hash(root) as i64) {
            for b in children(v, r).into_iter().filter(|&b| v.slot[b] == boxslot) {
                seen.extend(children(v, b).into_iter().filter(|&c| v.item[c] == money));
            }
        }
    }
    let banks = name_hash(BANKS_SLOT) as i64;
    if let Some(r) = (0..v.item.len()).find(|&r| v.item[r] == PENDING_ACCOUNT as i64 && v.slot[r] == banks) {
        seen.extend(children(v, r).into_iter().filter(|&c| v.item[c] == money));
    }
    seen
}

/// `CashItem::idx` of a wallet that has its money box but no cash in it yet; `set_cash` creates the row.
pub const NO_ROW: usize = usize::MAX;
/// The wallet's root item (slot `slotid_banks`), the same in both inventories.
const WALLET: i64 = 0x7b78a969;

/// The empty wallet's money box in inventory `v`, if its wallet holds no cash row.
fn empty_wallet_box(v: &Inv) -> Option<i64> {
    let (banks, boxslot) = (name_hash(BANKS_SLOT) as i64, name_hash(BOX_SLOT) as i64);
    let root = (0..v.item.len()).find(|&r| v.item[r] == WALLET && v.slot[r] == banks)?;
    let bx = children(v, root).into_iter().find(|&r| v.slot[r] == boxslot)?;
    children(v, bx).is_empty().then(|| v.guid[bx])
}

pub fn scan_cash(j: &Jsav) -> Result<Vec<CashItem>, String> {
    let (money, cash) = (name_hash(MONEY_ITEM) as i64, name_hash(CASH_SLOT) as i64);
    let mut out = vec![];
    let invs = inventories(&j.secs[j.sec(SEC_INV)?])?;
    for (n, v) in invs.iter().enumerate() {
        if v.qty.is_empty() {
            continue;
        }
        let seen = account_rows(v);
        for (k, &q) in v.qty.iter().enumerate() {
            if v.item.get(k) == Some(&money) && !seen.contains(&k) && v.slot.get(k) == Some(&cash) {
                out.push(CashItem { inv: n, idx: k, value: q });
            }
        }
    }
    // empty wallets last, so the real rows keep their places
    for (n, v) in invs.iter().enumerate().take(2) {
        if !out.iter().any(|c| c.inv == n) && empty_wallet_box(v).is_some() {
            out.push(CashItem { inv: n, idx: NO_ROW, value: 0 });
        }
    }
    Ok(out)
}

fn main_pos(txt: &[u8], nth: usize) -> Result<usize, String> {
    let mut p = find(txt, b"\"$0x789bdd41\":", 0)?;
    for _ in 0..=nth {
        p = find(txt, format!("\"{K_MAIN}\":").as_bytes(), p + 1)?;
    }
    Ok(p)
}

fn qty_span(txt: &[u8], nth: usize) -> Result<(usize, usize), String> {
    let k = find(txt, format!("\"{K_QTY}\":").as_bytes(), main_pos(txt, nth)?)?;
    let e = find(txt, b"]", k)?;
    let s = txt[..e].iter().rposition(|&c| c == b'[').ok_or("no [")? + 1;
    Ok((s, e))
}

fn stat_span(txt: &[u8]) -> Result<(usize, usize), String> {
    let p = find(txt, b"\"$0x97232209\":", 0)?;
    let p = find(txt, b"\"$0x450ce2f0\":", p)?;
    let s = find(txt, b"[", p)? + 1;
    Ok((s, find(txt, b"]", s)?))
}

fn set_at(txt: &[u8], span: (usize, usize), idx: usize, old: i64, new: i64) -> Result<Vec<u8>, String> {
    let mut it: Vec<Vec<u8>> = txt[span.0..span.1].split(|&c| c == b',').map(<[u8]>::to_vec).collect();
    if it.get(idx).map(|x| x.as_slice()) != Some(old.to_string().as_bytes()) {
        return Err("value changed since it was read (verify failed)".into());
    }
    it[idx] = new.to_string().into_bytes();
    Ok([&txt[..span.0], &it.join(&b','), &txt[span.1..]].concat())
}

fn stat_base(names: &[i64], name: &str, usual: usize) -> Option<i64> {
    let h = name_hash(name) as i64;
    match names.iter().position(|&x| x == h) {
        Some(i) => Some(i as i64),
        None => (usual >= names.len()).then_some(usual as i64),
    }
}

struct Stats {
    vals: Vec<i64>,
    ids: Vec<i64>,
    owners: Vec<i64>,
    names: Vec<i64>,
}

impl Stats {
    fn load(j: &Jsav) -> Result<Stats, String> {
        let sv: Value = serde_json::from_slice(&j.secs[j.sec(SEC_STAT)?]).map_err(|e| e.to_string())?;
        let root = &sv["$0x7a47cb05"]["$0x0635cbd9"];
        let st = &root["$0x97232209"];
        Ok(Stats { vals: data(st.get("$0x450ce2f0")), ids: data(st.get("$0x92f37a48")), owners: data(st.get("$0x46be9d78")), names: data(root.get(K_STAT_NAMES)) })
    }

    fn base(&self, name: &str, usual: usize) -> Option<i64> {
        stat_base(&self.names, name, usual)
    }

    /// Rows of one stat for the protagonist of inventory `inv` (owners 1 / 2 are inventories 0 / 1).
    fn own_rows(&self, base: Option<i64>, inv: usize) -> Vec<usize> {
        (0..self.ids.len()).filter(|&i| base.is_some() && Some(self.ids[i]) == base && self.owners[i] == inv as i64 + 1).collect()
    }

    fn set(&mut self, j: &mut Jsav, si: usize, new: i64) -> Result<(), String> {
        let i = j.sec(SEC_STAT)?;
        j.secs[i] = set_at(&j.secs[i], stat_span(&j.secs[i])?, si, self.vals[si], new)?;
        self.vals[si] = new;
        Ok(())
    }

    /// Moves every row of `rows` that equals `old` to `nv`, then the combined stat (274) by the same amount.
    fn mirror(&mut self, j: &mut Jsav, rows: Vec<usize>, inv: usize, old: i64, nv: i64) -> Result<(), String> {
        self.mirror_in(j, rows, inv, old, nv, true)
    }

    /// Like `mirror`; `combined` says whether the stat is part of the combined stat (savings is not).
    fn mirror_in(&mut self, j: &mut Jsav, rows: Vec<usize>, inv: usize, old: i64, nv: i64, combined: bool) -> Result<(), String> {
        let mut moved = false;
        for si in rows {
            if self.vals[si] == old {
                self.set(j, si, nv)?;
                moved = true;
            }
        }
        if moved && combined {
            for si in self.own_rows(self.base("moneyownednow", USUAL_COMBINED), inv) {
                if self.vals[si] >= old {
                    let n = self.vals[si] - old + nv;
                    self.set(j, si, n)?;
                }
            }
        }
        Ok(())
    }
}

/// Sets one cash row (as returned by `scan_cash`) to `new`, capped at `CASH_MAX`.
pub fn set_cash(j: &mut Jsav, item: &CashItem, new: i64) -> Result<i64, String> {
    let nv = new.clamp(0, CASH_MAX);
    let i_inv = j.sec(SEC_INV)?;
    let mut item = item.clone();
    if item.idx == NO_ROW {
        let invs = inventories(&j.secs[i_inv])?;
        let v = invs.get(item.inv).ok_or("inventory missing")?;
        let bx = empty_wallet_box(v).ok_or("wallet changed since it was read")?;
        let row = v.qty.len();
        crate::wardrobe::add_rows(j, item.inv, 1, bx, &[(name_hash(MONEY_ITEM), name_hash(CASH_SLOT), 0)])?;
        item.idx = row;
    }
    let item = &item;
    let cur = scan_cash(j)?;
    if !cur.iter().any(|c| c.inv == item.inv && c.idx == item.idx && c.value == item.value) {
        return Err("cash row changed since it was read".into());
    }
    j.secs[i_inv] = set_at(&j.secs[i_inv], qty_span(&j.secs[i_inv], item.inv)?, item.idx, item.value, nv)?;
    let mut st = Stats::load(j)?;
    let rows = st.own_rows(st.base("moneyownednowpocket", USUAL_CASH), item.inv);
    st.mirror(j, rows, item.inv, item.value, nv)?;
    Ok(nv)
}

// ---- stash (safehouse bed stash under property_storage) ----

struct MoneyBox {
    box_item: i64,
    box_row: usize,
    money_row: Option<usize>,
    rows: Vec<usize>,
    qty: i64,
    first: i64,
    cap: i64,
}

fn stash_boxes(v: &Inv) -> Option<Vec<MoneyBox>> {
    let (money, boxslot) = (name_hash(MONEY_ITEM) as i64, name_hash(BOX_SLOT) as i64);
    let root = v.item.iter().position(|&i| i == name_hash("property_storage") as i64)?;
    let out: Vec<MoneyBox> = children(v, root)
        .into_iter()
        .filter(|&r| v.slot[r] == boxslot)
        .map(|r| {
            let rows: Vec<usize> = children(v, r).into_iter().filter(|&c| v.item[c] == money).collect();
            let first = rows.first().map(|&m| v.qty[m]).unwrap_or(0);
            MoneyBox { box_item: v.item[r], box_row: r, money_row: rows.first().copied(), qty: rows.iter().map(|&c| v.qty[c]).sum(), first, cap: CASH_MAX.max(first), rows }
        })
        .collect();
    (!out.is_empty()).then_some(out)
}

#[derive(Clone, Debug)]
pub struct StashItem {
    pub inv: usize,
    pub idx: usize,
    pub value: i64,
    pub max: i64,
    pub empty: bool,
}

pub fn scan_stash(j: &Jsav) -> Result<Vec<StashItem>, String> {
    let mut out = vec![];
    let invs = inventories(&j.secs[j.sec(SEC_INV)?])?;
    for (n, v) in invs.iter().enumerate() {
        if v.qty.is_empty() {
            continue;
        }
        if let Some(b) = stash_boxes(v) {
            let srows: Vec<usize> = b.iter().filter_map(|x| x.money_row).collect();
            out.push(StashItem { inv: n, idx: srows.first().copied().unwrap_or(b[0].box_row), value: b.iter().map(|x| x.qty).sum(), max: b.iter().map(|x| x.cap).sum(), empty: srows.is_empty() });
        }
    }
    Ok(out)
}

fn append(txt: &[u8], nth: usize, key: &str, value: &str) -> Result<Vec<u8>, String> {
    let k = find(txt, format!("\"{key}\":").as_bytes(), main_pos(txt, nth)?)?;
    let e = find(txt, b"]", k)?;
    Ok([&txt[..e], b",", value.as_bytes(), &txt[e..]].concat())
}

fn fresh_guid(v: &mut Inv) -> Result<i64, String> {
    let mut g = v.guid.iter().max().copied().unwrap_or(0) + 1;
    while v.used.contains(&g) {
        g += 1;
    }
    v.used.insert(g);
    Ok(g)
}

/// Adds a row to the main list and registers it in Items.
fn add_row(txt: &[u8], nth: usize, v: &mut Inv, parent_idx: usize, item: i64, slot: i64, qty: i64) -> Result<Vec<u8>, String> {
    let g = fresh_guid(v)?;
    let row = v.guid.len();
    let mut t = txt.to_vec();
    for (k, val) in [(K_GUID, g), (K_PARENT, parent_idx as i64), (K_ITEM, item), (K_SLOT, slot), (K_QTY, qty)] {
        t = append(&t, nth, k, &val.to_string())?;
    }
    t = append(&t, nth, K_FLAG, "false")?;
    append(&t, nth, K_ITEMS, &(((row << 4) | 1) as i64).to_string())
}

fn parent_index(txt: &[u8], nth: usize, guid: i64) -> Result<(Vec<u8>, usize), String> {
    let v = &inventories(txt)?[nth];
    match v.parents.iter().position(|&p| p == guid) {
        Some(i) => Ok((txt.to_vec(), i)),
        None => Ok((append(txt, nth, K_PARENTS, &guid.to_string())?, v.parents.len())),
    }
}

fn set_many(txt: &[u8], span: (usize, usize), changes: &[(usize, i64, i64)]) -> Result<Vec<u8>, String> {
    let mut it: Vec<Vec<u8>> = txt[span.0..span.1].split(|&c| c == b',').map(<[u8]>::to_vec).collect();
    for &(idx, old, new) in changes {
        if it.get(idx).map(|x| x.as_slice()) != Some(old.to_string().as_bytes()) {
            return Err("value changed since it was read (verify failed)".into());
        }
        it[idx] = new.to_string().into_bytes();
    }
    Ok([&txt[..span.0], &it.join(&b','), &txt[span.1..]].concat())
}

fn set_stash_text(txt: &[u8], nth: usize, target: i64) -> Result<Vec<u8>, String> {
    let mut txt = txt.to_vec();
    let mut v = inventories(&txt)?.swap_remove(nth);
    let boxes = stash_boxes(&v).ok_or("stash layout changed")?;
    if target > boxes.iter().map(|x| x.cap).sum() {
        return Err("stash amount is above the limit".into());
    }
    let mut ordered: Vec<&MoneyBox> = boxes.iter().filter(|x| x.money_row.is_some()).collect();
    ordered.extend(boxes.iter().filter(|x| x.money_row.is_none() && x.box_item == STASH_PREFERRED_BOX));
    ordered.extend(boxes.iter().filter(|x| x.money_row.is_none() && x.box_item != STASH_PREFERRED_BOX));
    let (mut need, mut rem) = (0, target);
    for x in &ordered {
        let amount = x.cap.min(rem);
        rem -= amount;
        if amount > 0 && x.money_row.is_none() {
            need += 1;
        }
    }
    if v.items_n + need > ITEM_MAX {
        return Err("item limit reached".into());
    }
    let zero: Vec<(usize, i64, i64)> = boxes.iter().flat_map(|x| x.rows.iter().skip(1)).filter(|&&r| v.qty[r] != 0).map(|&r| (r, v.qty[r], 0)).collect();
    if !zero.is_empty() {
        txt = set_many(&txt, qty_span(&txt, nth)?, &zero)?;
    }
    let mut left = target;
    for x in ordered {
        let amount = x.cap.min(left);
        left -= amount;
        v = inventories(&txt)?.swap_remove(nth);
        let cur = stash_boxes(&v).and_then(|b| b.into_iter().find(|b| b.box_row == x.box_row)).ok_or("stash layout changed")?;
        if let Some(m) = cur.money_row {
            if cur.first != amount {
                txt = set_at(&txt, qty_span(&txt, nth)?, m, cur.first, amount)?;
            }
            continue;
        }
        if amount == 0 {
            continue;
        }
        let (t, box_idx) = parent_index(&txt, nth, v.guid[cur.box_row])?;
        let mut v2 = inventories(&t)?.swap_remove(nth);
        txt = add_row(&t, nth, &mut v2, box_idx, name_hash(MONEY_ITEM) as i64, name_hash(CASH_SLOT) as i64, amount)?;
    }
    if left != 0 {
        return Err("stash amount is above the limit".into());
    }
    Ok(txt)
}

/// Sets the stash total of inventory `item.inv`, capped at the stash limit.
pub fn set_stash(j: &mut Jsav, item: &StashItem, new: i64) -> Result<i64, String> {
    let nv = new.clamp(0, item.max);
    let cur = scan_stash(j)?;
    if !cur.iter().any(|c| c.inv == item.inv && c.idx == item.idx && c.value == item.value) {
        return Err("stash changed since it was read".into());
    }
    if nv == item.value {
        return Ok(nv);
    }
    let i_inv = j.sec(SEC_INV)?;
    j.secs[i_inv] = set_stash_text(&j.secs[i_inv], item.inv, nv)?;
    let mut st = Stats::load(j)?;
    let base = st.base("moneyownednowstash", USUAL_STASH);
    for inv_i in 0..2 {
        let rows = st.own_rows(base, inv_i);
        st.mirror(j, rows, inv_i, item.value, nv)?;
    }
    Ok(nv)
}

// ---- bank (BuckMe checking and savings) ----

#[derive(Clone, Debug)]
pub struct BankItem {
    pub inv: usize,
    pub idx: usize,
    pub value: i64,
    pub savings: bool,
    /// Highest balance this item can take.
    pub max: i64,
}

/// Checking's own boxes, in the order the game fills them: (box item, money slot, capacity).
/// The game adds them as the story raises the limit. Table from Save Garage's money.py.
const CHECKING_BOXES: [(u32, u32, i64); 4] = [
    (0x26457c8e, 0x006854cf, 15_000),
    (0x33894998, 0x81cc2559, 85_000),
    (0x00fc0216, 0x9e5f7b71, 400_000),
    (0xdb44180c, 0x33aff5cf, 1_500_000),
];
const SEC_LEDGER: u32 = 0x6296c122;
const LEDGER_CHECKING: &str = "$0x1e1e8a08";

struct CheckingBox {
    guid: i64,
    slot: u32,
    cap: i64,
    row: Option<usize>,
    qty: i64,
}

/// The checking boxes this inventory has, in fill order. Empty boxes are included: a $0 account has no money rows.
fn checking_boxes(v: &Inv) -> Vec<CheckingBox> {
    let (money, boxslot) = (name_hash(MONEY_ITEM) as i64, name_hash(BOX_SLOT) as i64);
    let Some(r) = v.item.iter().position(|&i| i == name_hash("bank_checking") as i64) else { return vec![] };
    let boxes = children(v, r);
    CHECKING_BOXES
        .iter()
        .filter_map(|&(id, slot, cap)| {
            let b = *boxes.iter().find(|&&b| v.slot[b] == boxslot && v.item[b] == id as i64)?;
            let row = children(v, b).into_iter().find(|&c| v.item[c] == money);
            let qty = row.map_or(0, |m| v.qty[m]);
            Some(CheckingBox { guid: v.guid[b], slot, cap: cap.max(qty), row, qty })
        })
        .collect()
}

/// The money row of each Family Savings box: (is savings, row).
fn bank_rows(v: &Inv) -> Vec<(bool, usize)> {
    let (money, boxslot) = (name_hash(MONEY_ITEM) as i64, name_hash(BOX_SLOT) as i64);
    let mut out = vec![];
    let Some(r) = v.item.iter().position(|&i| i == name_hash("bank_savings") as i64) else { return out };
    for b in children(v, r).into_iter().filter(|&b| v.slot[b] == boxslot) {
        if let Some(m) = children(v, b).into_iter().find(|&c| v.item[c] == money) {
            out.push((true, m));
        }
    }
    out
}

pub fn scan_bank(j: &Jsav) -> Result<Vec<BankItem>, String> {
    let mut out = vec![];
    for (n, v) in inventories(&j.secs[j.sec(SEC_INV)?])?.iter().enumerate() {
        let boxes = checking_boxes(v);
        if !boxes.is_empty() {
            // one balance over all of checking's boxes; idx is unused
            out.push(BankItem { inv: n, idx: NO_ROW, value: boxes.iter().map(|b| b.qty).sum(), savings: false, max: boxes.iter().map(|b| b.cap).sum() });
        }
        for (savings, idx) in bank_rows(v) {
            out.push(BankItem { inv: n, idx, value: v.qty[idx], savings, max: BANK_MAX });
        }
    }
    Ok(out)
}

/// Sets one account balance (as returned by `scan_bank`), capped at `BANK_MAX`, and keeps the stats mirrors in step.
pub fn set_bank(j: &mut Jsav, item: &BankItem, new: i64) -> Result<i64, String> {
    let nv = new.clamp(0, item.max);
    let cur = scan_bank(j)?;
    if !cur.iter().any(|c| c.inv == item.inv && c.idx == item.idx && c.value == item.value && c.savings == item.savings) {
        return Err("bank account changed since it was read".into());
    }
    if nv == item.value {
        return Ok(nv);
    }
    let i_inv = j.sec(SEC_INV)?;
    if item.savings {
        j.secs[i_inv] = set_at(&j.secs[i_inv], qty_span(&j.secs[i_inv], item.inv)?, item.idx, item.value, nv)?;
    } else {
        fill_checking(j, item.inv, nv)?;
        set_checking_ledger(j, nv)?;
    }
    let mut st = Stats::load(j)?;
    let (name, usual) = if item.savings { ("moneyownednowsavings", USUAL_SAVINGS) } else { ("moneyownednowbank", USUAL_BANK) };
    let base = st.base(name, usual);
    for inv_i in 0..2 {
        let rows = st.own_rows(base, inv_i);
        st.mirror_in(j, rows, inv_i, item.value, nv, !item.savings)?;
    }
    Ok(nv)
}

/// Spreads `total` over checking's boxes in fill order, creating the money rows that do not exist yet.
fn fill_checking(j: &mut Jsav, inv: usize, total: i64) -> Result<(), String> {
    let i_inv = j.sec(SEC_INV)?;
    let boxes = checking_boxes(inventories(&j.secs[i_inv])?.get(inv).ok_or("inventory missing")?);
    let mut left = total;
    for b in boxes {
        let amount = left.min(b.cap);
        left -= amount;
        match b.row {
            Some(row) if b.qty != amount => {
                j.secs[i_inv] = set_at(&j.secs[i_inv], qty_span(&j.secs[i_inv], inv)?, row, b.qty, amount)?;
            }
            None if amount > 0 => crate::wardrobe::add_rows(j, inv, 1, b.guid, &[(name_hash(MONEY_ITEM), b.slot, amount)])?,
            _ => {}
        }
    }
    Ok(())
}

/// The newest checking ledger entry holds the running balance (one account for both characters).
/// Its amount moves by the same difference. A save without ledger entries is left alone.
fn set_checking_ledger(j: &mut Jsav, balance: i64) -> Result<(), String> {
    let Ok(i) = j.sec(SEC_LEDGER) else { return Ok(()) };
    let v: Value = serde_json::from_slice(&j.secs[i]).map_err(|e| e.to_string())?;
    let entries = v["$0x24d043f2"]["$0x6296c122"]["$0x45a134ec"][LEDGER_CHECKING].as_array();
    let last = entries
        .into_iter()
        .flatten()
        .filter(|l| matches!(l["$0x6d0bd92f"].as_u64(), Some(0xc0000002 | 0xc0000003)))
        .max_by_key(|l| l["$0x9d8e7980"].as_i64());
    let Some(last) = last else { return Ok(()) };
    let (Some(id), Some(delta), Some(old)) = (last["$0x9d8e7980"].as_i64(), last["$0xa662d8be"].as_i64(), last["$0x818f6f6d"].as_i64()) else {
        return Err("bank ledger layout changed".into());
    };
    let txt = &j.secs[i];
    let start = find(txt, format!("\"{LEDGER_CHECKING}\":[").as_bytes(), 0)?;
    let entry = find(txt, format!("\"$0x9d8e7980\":{id},").as_bytes(), start)?;
    let was = format!("\"$0xa662d8be\":{delta},\"$0x818f6f6d\":{old}}}");
    let at = find(txt, was.as_bytes(), entry)?;
    let now = format!("\"$0xa662d8be\":{},\"$0x818f6f6d\":{balance}}}", delta + balance - old);
    j.secs[i] = [&txt[..at], now.as_bytes(), &txt[at + was.len()..]].concat();
    Ok(())
}
