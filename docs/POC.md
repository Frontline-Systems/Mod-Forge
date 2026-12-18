# GTA V Legacy — money proof of concept (owner-run)

Tool: `sgta_poc.exe` (built from `crates/mf-saves/examples/sgta_poc.rs`). Experimental. Copies only. Offline GTA V Legacy, single player.

## You need
- A 32-byte key file you are entitled to use (ModForge does not ship, find or derive one).
- A **copy** of a save, e.g. `SGTA50000`, in a scratch folder (never work in the live Profiles folder first).

## Steps
1. `sgta_poc check SGTA50000 key.bin` — must print `OK ... length_ok=Some(true) checksum_ok=Some(true)`. If not, stop and send me the output: it tells us which assumption is wrong.
2. Note your in-game cash (say 123456). `sgta_poc find SGTA50000 key.bin 123456`.
3. Earn/spend in game, save to a different slot, copy it, run `find` with the new cash. The offset in both lists is the money field.
4. `sgta_poc set SGTA50000 key.bin <offset> <big|little> 123456 999999` → writes `SGTA50000.edited`.
5. `sgta_poc check SGTA50000.edited key.bin` → OK again.
6. Test copy in a throwaway profile: `install`, start game, load it, confirm cash.
7. `sgta_poc restore SGTA50000` → original back, byte-verified.

Gates (nothing in the app is enabled until all pass): decrypt+checks OK → untouched re-encrypt identical → edit loads in game → value shows in game.

Provenance: offsets are discovered from your own saves, not copied from any editor. See PROVENANCE.md.
