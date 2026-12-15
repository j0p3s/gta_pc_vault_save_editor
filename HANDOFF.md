# Handoff: GTA VI save editor (Vice Vault)

Rust save editor for the GTA VI leak run through the "vodka launcher" 0.7.3. No third-party tools needed.

## Status
- Done: ASAV decrypt/encrypt, JSAV edit, index (`1`) checksum, cash edit, safehouse stash edit, backups/restore, egui GUI "Vice Vault".
- Tests (`cargo test --release`) pass: byte-identical rebuild of real saves; cash and stash edits byte-identical to the Save Lab (htsecurity) Python engine.
- NOT verified: GUI never driven by hand; Rust-produced save never loaded in game (the Python-produced one was, money 20000 confirmed).
- NOT ported: bank/savings (test saves have the bank root with zero boxes; Save Lab can't edit them either: needs in-game BuckMe account first), outfits, 100% checklist, attributes/health/armour, stats, cheats.

## Format notes
- Slot: `%APPDATA%\app.skuza.vodka\data\7952987A\saves\0009000000000001\<guid>\SARC00NN~...\vN\{0,1,blobs,manifest}`. Game writes a new vN per save.
- File `0`: ASAV header 0x170, AES-256-CTR payload (fixed key/IV) over LZ4 block + PKCS#7, 32-byte two-pass SHA-256 trailer. Header checksum at 0x160 = joaat(header, seed 0x4BF672ED). Decoded = JSAV v3 (JSON sections).
- File `1` (296 bytes): checksum at bytes 12..15 = chained joaat: s=0; for (off,size) in (16,8),(36,256),(24,4),(28,4),(32,4),(8,4): s=joaat(index[off:off+size], s). Also u32@4=len(file 0), u32@8=joaat(file 0).
- Stash = money rows in boxes under property_storage, 10 boxes x $20,000. Cash wallet max $20,000.
- Reference engine: Save Lab `vendor/save-garage/engine/money.py`.

## Layout
- `src/asav.rs` container crypto/checksums; `src/jsav.rs` sections; `src/money.rs` cash+stash; `src/slots.rs` slot discovery, install, backup, restore; `src/main.rs` GUI.
- `tests/` need private fixtures in `fixtures/` (gitignored: real saves + expected outputs from the Python engine). Without them the tests fail; regenerate from your own saves.

## Safety
- Install refuses if the game/launcher runs or the slot changed since load; always makes a backup in `Documents\gta6-save-backups`.

## Next
1. Hand-test Vice Vault on a copy: change stash, install, load in game.
2. Port bank once a save with a BuckMe account exists.
3. Port checklist, attributes, outfits, stats, cheats.
