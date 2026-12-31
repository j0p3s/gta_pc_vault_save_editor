# Handoff: GTA VI save editor (Vault Save Editor)

Rust save editor for GTA VI PC saves (tested with the vodka launcher 0.7.3). No third-party tools needed.

Current release: 3.2.0 (https://github.com/j0p3s/gta_pc_vault_save_editor/releases/tag/v3.2.0). Branch `main`, remote `origin`, local `user.email` set to the GitHub noreply address. The crate/lib name is still `gta6_editor`; the binary is `vault-save-editor`.

## Status
- Done: ASAV decrypt/encrypt, JSAV edit, index (`1`) checksum, cash edit, safehouse stash edit, BuckMe bank (checking/savings, confirmed in game), 100% checklist counters (`src/checklist.rs`, untested in game), backups/restore, egui GUI "Vault Save Editor".
- The GUI warns that in-game cheats stop saving and other features.
- The completion figure in the editor is the weighted 35-line 100% total. The load menu shows story completion only (e.g. 46% there, 28% in the editor); both are correct.
- Tests (`cargo test --release`, 15 passed at last run) pass: byte-identical rebuild of real saves; cash and stash edits byte-identical to the Save Lab (htsecurity) Python engine.
- Verified in game with Rust-written saves: cash, bank, checklist, attributes, wallet creation, cheats, weight, vest removal. Not yet confirmed: levels/vest wear (one part reported not working, unspecified), outfits, wardrobe grant, stats editor.
- Ported: checklist counters (confirmed in game); attributes (capacity bars, skills raise-only, special meter) in src/attrs.rs (confirmed in game).
- Ported, untested in game: strength/cardio/focus levels and vest (full armour; wear = experimental) in src/physique.rs.
- Ported, untested in game: saved-outfit slots (src/outfits.rs, src/outfits.json); picking one adds its missing clothes to the wardrobe (src/wardrobe.rs, src/garments.json; untested in game).
- An empty wallet (box, no cash row) shows as $0 and its row is created on edit (money.rs NO_ROW); confirmed in game.
- Ported, untested in game: shared BuckMe checking (money.rs checking_boxes): one balance over checking's boxes, shown even at $0, money rows created on edit, capped by the boxes present; the newest checking ledger entry is kept in step. Family Savings stays one field per box.
- Ported, untested in game: raw stats editor with search (src/stats.rs, src/statnames.json).
- Ported, confirmed in game: cheats tab (src/cheats.rs, src/cheats.json; unlock state bit 2 plus tracker complete; data from EizoVoid's GPL-3.0 unlocker via Save Garage).
- Ported, confirmed in game: weight level (physique::set_weight, slider on the Attributes tab; forced to 0 at top strength).
- Ported, confirmed in game: vest removal (physique::remove_vest + wardrobe::drop_wardrobe_rows; inventory rows, outfit kit, armour to 0).
- Checklist read-only lines (checklist::read_only, shown under Read-only lines in the Checklist tab): story % is derived from ScriptGameCompletion type 1/3 records (verified: 43 records = 42.57% = stored) and not editable; cards, WAiNK, flamingos/playlists have no known counter; styles and underwater need the discovered-item data (save-garage collectibles2.py), not ported.
- Saves: SARC0001 is a manual save, SARC0015 the autosave (title starts "(Autosave)"). They are independent files written at the same moment; The load menu shows both; editing the manual save is confirmed in game.
- Ported, untested in game: collectibles (src/collectibles.rs, Collectibles tab): marks all magazines, books and comics (24 entries, stateFlags 5, timestamp 1) and luxury watches (34, timestamp = save time) found, raising the magazines/styles line and numcollected.collectibles. Offline check: examples/coll_check.rs. Book swaps (7, collectibles::Set::BookSwaps) are ported too, experimental. Magazines and book swaps do not touch numcollected.collectibles (only watches do, per the reference). Cards (480, src/carddata.rs keys from engine/carddata.py; collectibles::mark_cards) are ported too: (save time, 5, 1), numcollected.collectiblecards and .collectibles += n, card sets line to 15/15; card items are not added to the pockets (reference can, not ported). Not ported: magazine tattoos/hairstyles, flamingos, underwater (reference does not split the 146 scan entries).
- Ported, experimental, untested in game: meteorites (collectibles::mark_meteorites): 303 InfiniteCollectibles entries (key family 0xd693c97f + %03d, all 303 distinct in the fixtures) written like gold doubloons. Items not added to the pockets.
- Ported, untested in game: basketball hoops (src/hoops.rs, card on the Collectibles tab): all 100 found+scored bools, all-locations and county counters (49/18/14/14/5, county split from public maps, graded likely), checklist line, collectible entries (1, 5), shot stats raised to 100, Eris flag. Not ported: Discovery map categories (hoop markers stay on the map) and challenge trackers.
- Ported, experimental, untested in game: gold doubloons (collectibles::mark_gold_doubloons, card on the Collectibles tab): 99 InfiniteCollectibles entries (save time, 5, foundCount 1), numcollected.collectibles += n. Doubloon items are not added to the pockets; the reference's own PS5 test of this has no game-written save read back. N.S. del Ocio doubloons, meteorites not ported.
- Reference source for ports: github.com/NotHGM/save-garage (GPL v3), `engine/`.

## Format notes
- Slot: `%APPDATA%\app.skuza.vodka\data\7952987A\saves\0009000000000001\<guid>\SARC00NN~...\vN\{0,1,blobs,manifest}`. Game writes a new vN per save.
- File `0`: ASAV header 0x170, AES-256-CTR payload (fixed key/IV) over LZ4 block + PKCS#7, 32-byte two-pass SHA-256 trailer. Header checksum at 0x160 = joaat(header, seed 0x4BF672ED). Decoded = JSAV v3 (JSON sections).
- File `1` (296 bytes): checksum at bytes 12..15 = chained joaat: s=0; for (off,size) in (16,8),(36,256),(24,4),(28,4),(32,4),(8,4): s=joaat(index[off:off+size], s). Also u32@4=len(file 0), u32@8=joaat(file 0).
- Stash = money rows in boxes under property_storage, 10 boxes x $20,000. Cash wallet max $20,000.
- Reference engine: Save Lab `vendor/save-garage/engine/money.py`.

## Layout
- GUI (src/main.rs, egui): left sidebar: slot list, then nav in three groups (Player: Overview, Money, Attributes, Outfits; World: Checklist, Collectibles, Cheats; Tools: Raw stats, Backups) with a pending-edit badge per entry. Bottom bar: status, Install N changes, Discard changes (reloads the slot). Collectibles tab: one card per CollItem (progress bar, Complete it checkbox, EXPERIMENTAL tag); Grab picks the writer in pply(). TABS order must match pending(). Per-tab code is a `*_tab` function; `pending()` counts edits per tab; `apply()` writes in this order: cash, stash, bank, checklist, attributes/levels/weight/vest, outfits, cheats, stat edits last.
- Other modules: `collectibles` (magazines, watches, gold doubloons, meteorites), `hoops`, `attrs`, `physique` (levels, weight, vest, vest removal), `outfits`, `wardrobe` (grant + drop rows), `stats`, `cheats`, `checklist`. `examples/*_check.rs` run each feature on in-memory copies of the real saves.
- Tests: `tests/` (cash, stash, pairs, collectibles) plus 2 unit tests each in `src/hoops.rs` and `src/update.rs`.
- `src/asav.rs` container crypto/checksums; `src/jsav.rs` sections; `src/money.rs` cash+stash; `src/slots.rs` slot discovery, install, backup, restore; `src/main.rs` GUI.
- `tests/` need private fixtures in `fixtures/` (gitignored: real saves + expected outputs from the Python engine). Without them the tests fail; regenerate from your own saves.

- Updater (src/update.rs): button in the About window; reads the latest GitHub release with System32 curl.exe, downloads `VaultSaveEditor-windows-x64.exe` and checks it against `.sha256`, renames the running exe to `.old` and restarts. Every release from 3.1.0 on must carry those two assets under exactly those names, plus the zip for new users.
- Export (main.rs App::export): Backups tab, writes the decrypted JSAV of the selected slot to `Documents\gta6-save-exports\<slot>_v<N>.jsav`. There is no import.
- Icon: original art drawn by `assets/icon.py` (icon.ico embedded in the exe by build.rs/winresource, icon.png for the window). Do not use Rockstar logos or artwork.
- The repository is public, so the updater reads releases without signing in. It was checked against the live 3.1.0 release (check and verified download); the restart step has not been exercised.

## Safety
- Install refuses if the game/launcher runs or the slot changed since load; always makes a backup in `Documents\gta6-save-backups`.

## Next
1. Report back on the not-yet-confirmed features above (outfits, wardrobe grant, levels/vest wear, stats editor).
2. Optional ports (reference: save-garage engine/): magazine tattoos/hairstyles, flamingos, card items in pockets, hoops map categories (Discovery section). Underwater/WAiNK are not editable (146 scan entries unsplit). Story records edit is unproven (reference refuses it).
3. Test the new collectibles writers (magazines, book swaps, watches, hoops, doubloons, meteorites, cards) in game on a backup; doubloons and meteorites are experimental in the reference too.
4. Release build: set `RUSTFLAGS=--remap-path-prefix=%USERPROFILE%=~`, then `cargo build --release`, exe at `target/release/vault-save-editor.exe` (not committed). Releases 3.1.0 and older contain the builder's user name in panic paths.

## License
- GPL-3.0-only (LICENSE). This is a port of Save Garage, so its NOTICE terms apply: keep NOTICE, keep the line "Based on Save Garage by NotHGM (https://github.com/NotHGM/save-garage)" in README.md and the app's About window (sidebar button), say it is a modified, unofficial version, never use the name Save Garage for it. Every .rs file carries an SPDX header.
