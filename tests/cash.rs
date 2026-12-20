// SPDX-License-Identifier: GPL-3.0-only
use gta6_editor::{asav::*, jsav::Jsav, money::*};
use std::fs;

const DIR: &str = "fixtures/pairs";

#[test]
fn sections_roundtrip_and_cash_scan() {
    for e in fs::read_dir(DIR).unwrap() {
        let p = e.unwrap().path();
        let raw = fs::read(p.join("0")).unwrap();
        if parse_header(&raw).unwrap().flags & 0x80 == 0 {
            continue;
        }
        let d = decrypt_save(&raw).unwrap();
        let j = Jsav::load(&d.jsav).unwrap();
        assert_eq!(j.to_bytes().unwrap(), d.jsav, "sections {p:?}");
        println!("{p:?}: cash {:?}", scan_cash(&j).unwrap());
    }
}

#[test]
fn cash_edit_matches_save_lab_engine() {
    let raw = fs::read(format!("{DIR}/888b775/0")).unwrap();
    let d = decrypt_save(&raw).unwrap();
    let mut j = Jsav::load(&d.jsav).unwrap();
    let it = scan_cash(&j).unwrap().remove(0);
    assert_eq!(set_cash(&mut j, &it, 15000).unwrap(), 15000);
    let exp = fs::read(format!("{DIR}/../exp_888b775.jsav")).unwrap();
    assert_eq!(j.to_bytes().unwrap(), exp);
}

#[test]
fn install_into_temp_slot_is_consistent() {
    let tmp = std::env::temp_dir().join("gta6-editor-test");
    let _ = fs::remove_dir_all(&tmp);
    std::env::set_var("USERPROFILE", &tmp);
    let folder = tmp.join("saves/a/b/SARC0001~x/v1");
    fs::create_dir_all(&folder).unwrap();
    for f in ["0", "1"] {
        fs::copy(format!("{DIR}/888b775/{f}"), folder.join(f)).unwrap();
    }
    let slots = gta6_editor::slots::find_slots(&tmp.join("saves"));
    assert_eq!(slots.len(), 1);
    let raw = fs::read(folder.join("0")).unwrap();
    let mut j = Jsav::load(&decrypt_save(&raw).unwrap().jsav).unwrap();
    let it = scan_cash(&j).unwrap().remove(0);
    set_cash(&mut j, &it, 20000).unwrap();
    let new0 = encrypt_save(&j.to_bytes().unwrap(), &raw).unwrap();
    let backup = gta6_editor::slots::install(&slots[0], &raw, &new0).unwrap();
    assert_eq!(fs::read(backup.join("0")).unwrap(), raw);
    let (w0, w1) = (fs::read(folder.join("0")).unwrap(), fs::read(folder.join("1")).unwrap());
    let d = decrypt_save(&w0).unwrap();
    let j2 = Jsav::load(&d.jsav).unwrap();
    assert_eq!(scan_cash(&j2).unwrap()[0].value, 20000);
    assert_eq!(index_checksum(&w1), u32::from_le_bytes(w1[12..16].try_into().unwrap()));
    assert_eq!(u32::from_le_bytes(w1[8..12].try_into().unwrap()), joaat(&w0, 0));
    assert_eq!(u32::from_le_bytes(w1[4..8].try_into().unwrap()) as usize, w0.len());
    // stale install refused
    assert!(gta6_editor::slots::install(&slots[0], &raw, &new0).is_err());
}
