# Handoff: GTA VI save editor (Vice Vault)

Rust save editor for the GTA VI leak run through the "vodka launcher" 0.7.3. No third-party tools needed.

## Status
- Done: ASAV decrypt/encrypt, JSAV edit, index (`1`) checksum, cash edit, safehouse stash edit, BuckMe bank (checking/savings, confirmed in game), 100% checklist counters (`src/checklist.rs`, untested in game), backups/restore, egui GUI "Vice Vault".
- Tests (`cargo test --release`) pass: byte-identical rebuild of real saves; cash and stash edits byte-identical to the Save Lab (htsecurity) Python engine.
- Verified in game with Rust-written saves: cash, bank, checklist, attributes, wallet creation, cheats, weight, vest removal. Not yet confirmed: levels/vest wear (one part reported not working, unspecified), outfits, wardrobe grant, stats editor.
- Ported: checklist counters (confirmed in game); attributes (capacity bars, skills raise-only, special meter) in src/attrs.rs (confirmed in game).
- Ported, untested in game: strength/cardio/focus levels and vest (full armour; wear = experimental) in src/physique.rs.
- Ported, untested in game: saved-outfit slots (src/outfits.rs, src/outfits.json); picking one adds its missing clothes to the wardrobe (src/wardrobe.rs, src/garments.json; untested in game).
- An empty wallet (box, no cash row) shows as $0 and its row is created on edit (money.rs NO_ROW); confirmed in game.
- Ported, untested in game: raw stats editor with search (src/stats.rs, src/statnames.json).
- Ported, confirmed in game: cheats tab (src/cheats.rs, src/cheats.json; unlock state bit 2 plus tracker complete; data from EizoVoid's GPL-3.0 unlocker via Save Garage).
- Ported, confirmed in game: weight level (physique::set_weight, slider on the Attributes tab; forced to 0 at top strength).
- Ported, confirmed in game: vest removal (physique::remove_vest + wardrobe::drop_wardrobe_rows; inventory rows, outfit kit, armour to 0).
- NOT ported: checklist story % and item-tracked lines (cards, WAiNK, styles, underwater, magazines).
- Saves: SARC0001 is a manual save, SARC0015 the autosave (title starts "(Autosave)"). They are independent files written at the same moment; The load menu lists only the manual save (SARC0001); editing it is confirmed in game.
- Reference source for ports: github.com/NotHGM/save-garage (GPL v3), `engine/`.

## Format notes
- Slot: `%APPDATA%\app.skuza.vodka\data\7952987A\saves\0009000000000001\<guid>\SARC00NN~...\vN\{0,1,blobs,manifest}`. Game writes a new vN per save.
- File `0`: ASAV header 0x170, AES-256-CTR payload (fixed key/IV) over LZ4 block + PKCS#7, 32-byte two-pass SHA-256 trailer. Header checksum at 0x160 = joaat(header, seed 0x4BF672ED). Decoded = JSAV v3 (JSON sections).
- File `1` (296 bytes): checksum at bytes 12..15 = chained joaat: s=0; for (off,size) in (16,8),(36,256),(24,4),(28,4),(32,4),(8,4): s=joaat(index[off:off+size], s). Also u32@4=len(file 0), u32@8=joaat(file 0).
- Stash = money rows in boxes under property_storage, 10 boxes x $20,000. Cash wallet max $20,000.
- Reference engine: Save Lab `vendor/save-garage/engine/money.py`.

## Layout
- GUI (src/main.rs, egui): left slot list, tabs Overview / Money / Attributes / Outfits / Stats / Cheats / Checklist / Backups, bottom bar with the pending-change count and Install. Per-tab code is a `*_tab` function; `pending()` counts edits per tab; `apply()` writes in this order: cash, stash, bank, checklist, attributes/levels/weight/vest, outfits, cheats, stat edits last.
- Other modules: `attrs`, `physique` (levels, weight, vest, vest removal), `outfits`, `wardrobe` (grant + drop rows), `stats`, `cheats`, `checklist`. `examples/*_check.rs` run each feature on in-memory copies of the real saves.
- `src/asav.rs` container crypto/checksums; `src/jsav.rs` sections; `src/money.rs` cash+stash; `src/slots.rs` slot discovery, install, backup, restore; `src/main.rs` GUI.
- `tests/` need private fixtures in `fixtures/` (gitignored: real saves + expected outputs from the Python engine). Without them the tests fail; regenerate from your own saves.

## Safety
- Install refuses if the game/launcher runs or the slot changed since load; always makes a backup in `Documents\gta6-save-backups`.

## Next
1. Report back on the not-yet-confirmed features above (outfits, wardrobe grant, levels/vest wear, stats editor).
2. Port the checklist story % and the item-tracked lines (cards, WAiNK, styles, underwater, magazines).
3. Release build: `cargo build --release`, exe at `target/release/gta6-editor.exe` (not committed).
