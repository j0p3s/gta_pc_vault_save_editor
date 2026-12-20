// SPDX-License-Identifier: GPL-3.0-only
//! Basketball hoops: found and scored for all 100, ported from Save Garage's hoops.py (GPL v3).
//! Writes the per-hoop bools, the all-locations and county counters, the checklist line, the collectible entries
//! (1, 5), the basketball page's shot stats (raised to the hoops scored) and, with every hoop scored, the Eris flag.
//! Not ported: the map categories (the hoop markers stay on the map) and the challenge trackers.
use crate::checklist::{fmt, put, set_line_count, Table, N};
use crate::collectibles;
use crate::jsav::{name_hash, Jsav};
use crate::money::SEC_STAT;

const N_HOOPS: usize = 100;
const OWNER: &str = "story000";
const ALL: &str = "basketballhoopalllocations";
/// Hoop numbers per county (public hoop maps; the county totals 49/18/14/14/5 are confirmed by a guide).
const COUNTIES: [(&str, &[usize]); 5] = [
    ("basketballhoopsvicedalecounty", &[0, 3, 8, 10, 14, 15, 16, 17, 18, 19, 20, 23, 25, 26, 27, 28, 29, 32, 34, 36, 42, 52, 54, 55, 57, 58, 59, 62, 63, 64, 67, 69, 71, 72, 73, 74, 79, 80, 81, 82, 83, 84, 85, 86, 87, 88, 89, 94, 98]),
    ("basketballhoopsmarianacounty", &[1, 5, 6, 9, 11, 13, 33, 35, 37, 40, 41, 43, 44, 47, 48, 60, 95, 96]),
    ("basketballhoopskellycounty", &[4, 7, 22, 31, 45, 50, 53, 68, 75, 77, 90, 91, 92, 93]),
    ("basketballhoopsleonardcounty", &[12, 21, 30, 38, 46, 49, 51, 56, 61, 66, 70, 76, 78, 99]),
    ("basketballhoopslummoxcounty", &[2, 24, 39, 65, 97]),
];

fn county(n: usize) -> &'static str {
    COUNTIES.iter().find(|(_, ns)| ns.contains(&n)).map(|c| c.0).unwrap()
}

fn row(t: &Table, base: &str, qual: &str) -> Result<(usize, usize), String> {
    t.row(N::H(name_hash(base)), N::H(name_hash(qual)), N::S(OWNER)).ok_or_else(|| format!("stat {base}.{qual} missing in this save"))
}

fn num(t: &Table, base: &str, qual: &str) -> Result<i64, String> {
    Ok(t.num(row(t, base, qual)?) as i64)
}

fn flag(t: &Table, at: (usize, usize)) -> bool {
    t.groups[at.0].vals[at.1].as_bool().unwrap_or(false)
}

/// (found, scored) hoops in the save.
pub fn status(j: &Jsav) -> Result<(usize, usize), String> {
    let t = Table::load(&j.secs[j.sec(SEC_STAT)?])?;
    let (mut f, mut s) = (0, 0);
    for n in 0..N_HOOPS {
        f += flag(&t, row(&t, "hoopfound", &format!("basketballhoop{n}"))?) as usize;
        s += flag(&t, row(&t, "hoopscored", &format!("basketballhoop{n}"))?) as usize;
    }
    Ok((f, s))
}

/// Marks all 100 hoops found and scored. Returns how many hoops were newly scored.
pub fn score_all(j: &mut Jsav) -> Result<usize, String> {
    let i = j.sec(SEC_STAT)?;
    let t = Table::load(&j.secs[i])?;
    let mut txt = j.secs[i].clone();
    let mut new_scored = vec![];
    for kind in ["hoopfound", "hoopscored"] {
        let mut new = vec![];
        for n in 0..N_HOOPS {
            let at = row(&t, kind, &format!("basketballhoop{n}"))?;
            if !flag(&t, at) {
                txt = put(&txt, &t, at, "true")?;
                new.push(n);
            }
        }
        if new.is_empty() {
            continue;
        }
        let at = row(&t, kind, ALL)?;
        txt = put(&txt, &t, at, &fmt(false, (num(&t, kind, ALL)? + new.len() as i64) as f64))?;
        for (q, _) in COUNTIES {
            let add = new.iter().filter(|&&n| county(n) == q).count() as i64;
            if add > 0 {
                txt = put(&txt, &t, row(&t, kind, q)?, &fmt(false, (num(&t, kind, q)? + add) as f64))?;
            }
        }
        if kind == "hoopscored" {
            new_scored = new;
        }
    }
    // the basketball page: shots raised to the hoops scored, best streak at least 1, the Eris challenge
    let scored = N_HOOPS as i64;
    let (shots, jump, streak) = (row(&t, "timesscored", "basketball"), row(&t, "timesscored", "basketballshot"), row(&t, "streakbest", "basketballscore"));
    if let (Ok(s), Ok(js)) = (shots, jump) {
        let have = t.num(s) as i64;
        if have < scored {
            let add = scored - have;
            txt = put(&txt, &t, s, &fmt(false, scored as f64))?;
            txt = put(&txt, &t, js, &fmt(false, (t.num(js) as i64 + add) as f64))?;
        }
    }
    if let Ok(st) = streak {
        if (t.num(st) as i64) < 1 {
            txt = put(&txt, &t, st, "1")?;
        }
    }
    if let Ok(e) = row(&t, "challengescompleted", "basketball") {
        if !flag(&t, e) {
            txt = put(&txt, &t, e, "true")?;
        }
    }
    j.secs[i] = txt;
    set_line_count(j, "hoops", scored)?;
    let keys: Vec<u32> = (0..N_HOOPS).map(|n| name_hash(&format!("basketballhoop{n}"))).collect();
    let tab = collectibles::load(j)?;
    collectibles::write_entries(j, &tab, &keys, 1)?;
    Ok(new_scored.len())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::checklist::scan_checklist;

    const FILES: [&str; 2] = ["fixtures/cur/SARC0001.bin", "fixtures/pairs/888b775/jsav.bin"];

    fn load(p: &str) -> Jsav {
        Jsav::load(&std::fs::read(p).unwrap()).unwrap()
    }

    #[test]
    fn counties_partition_the_hoops() {
        let mut all: Vec<usize> = COUNTIES.iter().flat_map(|c| c.1.iter().copied()).collect();
        all.sort();
        assert_eq!(all, (0..N_HOOPS).collect::<Vec<_>>());
        assert_eq!(COUNTIES.map(|c| c.1.len()), [49, 18, 14, 14, 5]);
    }

    #[test]
    fn score_all_is_consistent_and_idempotent() {
        for p in FILES {
            let mut j = load(p);
            let (_, scored) = status(&j).unwrap();
            let n = score_all(&mut j).unwrap();
            assert_eq!(n, N_HOOPS - scored, "{p}");
            assert_eq!(status(&j).unwrap(), (N_HOOPS, N_HOOPS), "{p}");
            let t = Table::load(&j.secs[j.sec(SEC_STAT).unwrap()]).unwrap();
            for kind in ["hoopfound", "hoopscored"] {
                assert_eq!(num(&t, kind, ALL).unwrap(), 100, "{p} {kind} all");
                let sum: i64 = COUNTIES.iter().map(|c| num(&t, kind, c.0).unwrap()).sum();
                assert_eq!(sum, 100, "{p} {kind} counties");
                for (q, ns) in COUNTIES {
                    assert_eq!(num(&t, kind, q).unwrap(), ns.len() as i64, "{p} {kind} {q}");
                }
            }
            assert!(num(&t, "timesscored", "basketball").unwrap() >= 100, "{p} shots");
            let c = scan_checklist(&j).unwrap();
            let h = c.items.iter().find(|i| i.key == "hoops").unwrap();
            assert_eq!(h.counter, Some(100), "{p}");
            assert_eq!(h.percent, Some(100.0), "{p}");
            let tab = collectibles::load(&j).unwrap();
            for n in 0..N_HOOPS {
                let k = name_hash(&format!("basketballhoop{n}"));
                let at = tab.keys.iter().position(|&x| x == k).unwrap();
                assert!(tab.flags[at] == 5, "{p} hoop {n} entry");
            }
            let bytes = j.to_bytes().unwrap();
            assert_eq!(score_all(&mut j).unwrap(), 0);
            assert_eq!(j.to_bytes().unwrap(), bytes, "{p}: second call must be a no-op");
        }
    }
}