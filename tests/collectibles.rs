// SPDX-License-Identifier: GPL-3.0-only
use gta6_editor::{checklist, collectibles::{self, Set}, jsav::Jsav};
use std::fs;

const FILES: [&str; 2] = ["fixtures/cur/SARC0001.bin", "fixtures/pairs/888b775/jsav.bin"];
const SEC_COLL: u32 = 0xe4fcc5fa;
const SEC_STAT: u32 = 0x0635cbd9;

fn load(p: &str) -> Jsav {
    Jsav::load(&fs::read(p).unwrap()).unwrap()
}

fn pct(j: &Jsav, key: &str) -> f32 {
    checklist::scan_checklist(j).unwrap().items.iter().find(|i| i.key == key).unwrap().percent.unwrap()
}

#[test]
fn every_key_is_in_the_save() {
    for p in FILES {
        let j = load(p);
        assert_eq!(collectibles::status(&j, Set::Magazines).unwrap().1, 24, "{p}");
        assert_eq!(collectibles::status(&j, Set::Watches).unwrap().1, 34, "{p}");
        assert_eq!(collectibles::status(&j, Set::BookSwaps).unwrap().1, 7, "{p}");
    }
}

#[test]
fn mark_found_completes_set_and_raises_line() {
    for (set, key, of) in [(Set::Magazines, "magazines", 30.0f32), (Set::BookSwaps, "magazines", 30.0), (Set::Watches, "styles", 70.0)] {
        for p in FILES {
            let mut j = load(p);
            let (found, total) = collectibles::status(&j, set).unwrap();
            let before = pct(&j, key);
            let have = (before * of / 100.0).round();
            let n = collectibles::mark_found(&mut j, set).unwrap();
            assert_eq!(n, total - found, "{p} {set:?}: newly marked");
            assert_eq!(collectibles::status(&j, set).unwrap(), (total, total));
            let want = ((have + n as f32) / of).min(1.0) * 100.0;
            assert!((pct(&j, key) - want).abs() < 1e-3, "{p} {set:?}: line {} want {want}", pct(&j, key));
            // the overall figure follows the lines
            let mut k = Jsav::load(&j.to_bytes().unwrap()).unwrap();
            let all = checklist::refresh_overall(&mut k).unwrap();
            let got = checklist::scan_checklist(&j).unwrap().overall.unwrap();
            assert!((all - got).abs() < 1e-3, "{p} {set:?}: overall {got} vs {all}");
            // a second call changes nothing
            let bytes = j.to_bytes().unwrap();
            assert_eq!(collectibles::mark_found(&mut j, set).unwrap(), 0);
            assert_eq!(j.to_bytes().unwrap(), bytes, "{p} {set:?}: second call must be a no-op");
        }
    }
}

#[test]
fn only_collectible_and_stat_sections_change() {
    for p in FILES {
        let orig = load(p);
        let mut j = load(p);
        collectibles::mark_found(&mut j, Set::Magazines).unwrap();
        collectibles::mark_found(&mut j, Set::Watches).unwrap();
        let (a, b) = (j.sec(SEC_COLL).unwrap(), j.sec(SEC_STAT).unwrap());
        for i in 0..orig.secs.len() {
            if i != a && i != b {
                assert!(orig.secs[i] == j.secs[i], "{p}: section {i} changed");
            }
        }
        // still a valid save: it reloads and the sets stay complete
        let k = Jsav::load(&j.to_bytes().unwrap()).unwrap();
        assert_eq!(collectibles::status(&k, Set::Magazines).unwrap(), (24, 24));
        assert_eq!(collectibles::status(&k, Set::Watches).unwrap(), (34, 34));
    }
}

#[test]
fn gold_doubloons_are_marked_once() {
    for p in FILES {
        let orig = load(p);
        let mut j = load(p);
        let (found, total) = collectibles::gold_doubloon_status(&j).unwrap();
        assert_eq!(total, 99, "{p}");
        let n = collectibles::mark_gold_doubloons(&mut j).unwrap();
        assert!(n <= total - found, "{p}: marked {n}");
        assert_eq!(collectibles::gold_doubloon_status(&j).unwrap(), (found + n, total), "{p}");
        let bytes = j.to_bytes().unwrap();
        assert_eq!(collectibles::mark_gold_doubloons(&mut j).unwrap(), 0, "{p}");
        assert_eq!(j.to_bytes().unwrap(), bytes, "{p}: second call must be a no-op");
        let (a, b) = (j.sec(SEC_COLL).unwrap(), j.sec(SEC_STAT).unwrap());
        for i in (0..orig.secs.len()).filter(|&i| i != a && i != b) {
            assert!(orig.secs[i] == j.secs[i], "{p}: section {i} changed");
        }
        Jsav::load(&bytes).unwrap();
    }
}

#[test]
fn meteorites_are_marked_once() {
    for p in FILES {
        let orig = load(p);
        let mut j = load(p);
        let (found, total) = collectibles::meteorite_status(&j).unwrap();
        assert_eq!(total, 303, "{p}");
        let n = collectibles::mark_meteorites(&mut j).unwrap();
        assert!(n <= total - found, "{p}: marked {n}");
        assert_eq!(collectibles::meteorite_status(&j).unwrap(), (found + n, total), "{p}");
        let bytes = j.to_bytes().unwrap();
        assert_eq!(collectibles::mark_meteorites(&mut j).unwrap(), 0, "{p}");
        assert_eq!(j.to_bytes().unwrap(), bytes, "{p}: second call must be a no-op");
        let (a, b) = (j.sec(SEC_COLL).unwrap(), j.sec(SEC_STAT).unwrap());
        for i in (0..orig.secs.len()).filter(|&i| i != a && i != b) {
            assert!(orig.secs[i] == j.secs[i], "{p}: section {i} changed");
        }
        Jsav::load(&bytes).unwrap();
    }
}

#[test]
fn cards_are_marked_once_and_complete_the_line() {
    for p in FILES {
        let orig = load(p);
        let mut j = load(p);
        let (found, total) = collectibles::card_status(&j).unwrap();
        assert_eq!(total, 480, "{p}");
        let n = collectibles::mark_cards(&mut j).unwrap();
        assert!(n <= total - found, "{p}: marked {n}");
        assert_eq!(collectibles::card_status(&j).unwrap(), (total, total), "{p}");
        let sets = checklist::scan_checklist(&j).unwrap().items.into_iter().find(|i| i.key == "cardsets").unwrap();
        assert_eq!(sets.percent, Some(100.0), "{p}: card sets line");
        let bytes = j.to_bytes().unwrap();
        assert_eq!(collectibles::mark_cards(&mut j).unwrap(), 0, "{p}");
        assert_eq!(j.to_bytes().unwrap(), bytes, "{p}: second call must be a no-op");
        let (a, b) = (j.sec(SEC_COLL).unwrap(), j.sec(SEC_STAT).unwrap());
        for i in (0..orig.secs.len()).filter(|&i| i != a && i != b) {
            assert!(orig.secs[i] == j.secs[i], "{p}: section {i} changed");
        }
        Jsav::load(&bytes).unwrap();
    }
}