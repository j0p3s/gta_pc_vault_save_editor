// SPDX-License-Identifier: GPL-3.0-only
use gta6_editor::asav::*;
use std::fs;

const DIR: &str = "fixtures/pairs";

#[test]
fn real_saves_roundtrip_byte_identical() {
    let (mut n, mut enc) = (0, 0);
    for e in fs::read_dir(DIR).unwrap() {
        let p = e.unwrap().path();
        let raw = fs::read(p.join("0")).unwrap();
        let idx = fs::read(p.join("1")).unwrap();
        assert_eq!(index_checksum(&idx), u32::from_le_bytes(idx[12..16].try_into().unwrap()), "index sum {p:?}");
        if parse_header(&raw).unwrap().flags & 0x80 == 0 {
            println!("{p:?}: not an encrypted game save, index only");
            n += 1;
            continue;
        }
        enc += 1;
        let d = decrypt_save(&raw).unwrap();
        assert!(d.tag_ok);
        assert_eq!(build_jsav(&d.body).unwrap(), d.jsav, "jsav rebuild {p:?}");
        assert_eq!(encrypt_save(&d.body, &raw).unwrap(), raw, "file 0 {p:?}");
        assert_eq!(index_checksum(&idx), u32::from_le_bytes(idx[12..16].try_into().unwrap()), "index sum {p:?}");
        assert_eq!(patch_index(&idx, &raw, &raw).unwrap(), idx, "index {p:?}");
        n += 1;
    }
    println!("pairs {n}, encrypted game saves {enc}");
    assert_eq!(n, 8);
    assert!(enc >= 1);
}
