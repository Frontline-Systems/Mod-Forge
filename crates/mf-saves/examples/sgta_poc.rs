//! ModForge GTA V Legacy proof of concept (experimental, owner-run, copies only).
//!   sgta_poc check   <save> <keyfile>
//!   sgta_poc find    <save> <keyfile> <value>
//!   sgta_poc set     <save> <keyfile> <offset> <big|little> <old> <new>   -> writes <save>.edited (never the original)
//!   sgta_poc install <save>                    -> backs up original to <save>.modforge-orig, then replaces with .edited
//!   sgta_poc restore <save>                    -> puts the backup back and verifies it is byte-identical
use mf_saves::poc::{build_edit, find_value, open_verified, Endian};
use mf_saves::sgta::load_key_file;
use std::{fs, path::PathBuf, process::exit};

fn p(s: &str) -> PathBuf { PathBuf::from(s) }
fn die(m: &str) -> ! { eprintln!("{m}"); exit(1) }
fn side(save: &str, ext: &str) -> PathBuf { PathBuf::from(format!("{save}.{ext}")) }

fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    let g = |i: usize| a.get(i).map(String::as_str).unwrap_or_else(|| die("Missing argument. See the header of this file."));
    match g(0) {
        "check" => {
            let (f, k) = (fs::read(p(g(1))).unwrap(), load_key_file(&p(g(2))).unwrap_or_else(|e| die(&e.to_string())));
            match open_verified(&f, &k) {
                Ok((sg, body, c)) => { let r = c.verify(); println!("OK  title={:?} body={} bytes blocks={} length_ok={:?} checksum_ok={:?}", sg.title(), body.len(), c.blocks.len(), r.length_ok, r.checksum_ok); }
                Err(e) => die(&format!("FAILED: {e}")),
            }
        }
        "find" => {
            let (f, k) = (fs::read(p(g(1))).unwrap(), load_key_file(&p(g(2))).unwrap_or_else(|e| die(&e.to_string())));
            let v: u32 = g(3).parse().unwrap_or_else(|_| die("Value must be a whole number."));
            let (_, body, _) = open_verified(&f, &k).unwrap_or_else(|e| die(&format!("FAILED: {e}")));
            let hits = find_value(&body, v).unwrap();
            println!("{} candidate(s) for {v}. Change your cash in-game, save, and run again: the offset that follows the change is the one.", hits.len());
            for h in hits { println!("  offset {} ({}-endian) in block {} +{}", h.offset, h.endian.name(), h.block, h.in_block); }
        }
        "set" => {
            let (f, k) = (fs::read(p(g(1))).unwrap(), load_key_file(&p(g(2))).unwrap_or_else(|e| die(&e.to_string())));
            let off: usize = g(3).parse().unwrap();
            let e = match g(4) { "big" => Endian::Big, "little" => Endian::Little, _ => die("Endian must be big or little.") };
            let (old, new): (u32, u32) = (g(5).parse().unwrap(), g(6).parse().unwrap());
            let out = build_edit(&f, &k, off, e, old, new).unwrap_or_else(|e| die(&format!("REFUSED: {e}")));
            let dest = side(g(1), "edited");
            fs::write(&dest, out).unwrap();
            println!("Wrote {} (re-decoded and re-checked OK). The original is untouched.", dest.display());
        }
        "install" => {
            let (orig, edited, bak) = (p(g(1)), side(g(1), "edited"), side(g(1), "modforge-orig"));
            if bak.exists() { die("A backup already exists. Restore or remove it first so it is never overwritten."); }
            let o = fs::read(&orig).unwrap();
            fs::write(&bak, &o).unwrap();
            if fs::read(&bak).unwrap() != o { die("Backup did not verify; nothing changed."); }
            fs::copy(&edited, &orig).unwrap();
            println!("Installed. Backup at {}. Load the game on a throwaway profile to test.", bak.display());
        }
        "restore" => {
            let (orig, bak) = (p(g(1)), side(g(1), "modforge-orig"));
            let b = fs::read(&bak).unwrap_or_else(|_| die("No backup found."));
            fs::write(&orig, &b).unwrap();
            if fs::read(&orig).unwrap() != b { die("Restore did not verify!"); }
            fs::remove_file(&bak).ok();
            println!("Original restored and verified byte-for-byte.");
        }
        _ => die("Commands: check | find | set | install | restore"),
    }
}
