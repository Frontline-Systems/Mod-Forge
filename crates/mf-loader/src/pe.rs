//! Minimal, bounds-checked PE reader. Used to check a plugin before it is loaded and to compare export tables in tests.
//! Reads bytes only; nothing is executed or mapped.

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PeError {
    NotPe(&'static str),
    Truncated(&'static str),
}
impl std::fmt::Display for PeError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self { PeError::NotPe(w) => write!(f, "not a Windows program file ({w})"), PeError::Truncated(w) => write!(f, "damaged or truncated ({w})") }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Export { pub name: Option<String>, pub ordinal: u32 }

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PeInfo { pub machine: u16, pub is_dll: bool, pub is_pe32_plus: bool, pub exports: Vec<Export>, pub imports: Vec<String> }

pub const MACHINE_AMD64: u16 = 0x8664;
pub const MACHINE_I386: u16 = 0x014c;

fn u16at(b: &[u8], o: usize) -> Option<u16> { b.get(o..o + 2).map(|s| u16::from_le_bytes([s[0], s[1]])) }
fn u32at(b: &[u8], o: usize) -> Option<u32> { b.get(o..o + 4).map(|s| u32::from_le_bytes([s[0], s[1], s[2], s[3]])) }

struct Section { va: u32, vsize: u32, raw: u32, rawsize: u32 }

fn rva_to_off(secs: &[Section], rva: u32) -> Option<usize> {
    secs.iter().find(|s| rva >= s.va && rva < s.va.saturating_add(s.vsize.max(s.rawsize))).map(|s| (rva - s.va) as usize + s.raw as usize)
}

fn cstr(b: &[u8], off: usize) -> Option<String> {
    let rest = b.get(off..)?;
    let end = rest.iter().take(512).position(|c| *c == 0)?;
    Some(String::from_utf8_lossy(&rest[..end]).into_owned())
}

pub fn parse(b: &[u8]) -> Result<PeInfo, PeError> {
    if b.get(0..2) != Some(b"MZ") { return Err(PeError::NotPe("no MZ header")); }
    let pe = u32at(b, 0x3c).ok_or(PeError::Truncated("DOS header"))? as usize;
    if b.get(pe..pe + 4) != Some(b"PE\0\0") { return Err(PeError::NotPe("no PE signature")); }
    let fh = pe + 4;
    let machine = u16at(b, fh).ok_or(PeError::Truncated("file header"))?;
    let nsec = u16at(b, fh + 2).ok_or(PeError::Truncated("file header"))? as usize;
    let opt_size = u16at(b, fh + 16).ok_or(PeError::Truncated("file header"))? as usize;
    let chars = u16at(b, fh + 18).ok_or(PeError::Truncated("file header"))?;
    let opt = fh + 20;
    let magic = u16at(b, opt).ok_or(PeError::Truncated("optional header"))?;
    let is_pe32_plus = match magic { 0x20b => true, 0x10b => false, _ => return Err(PeError::NotPe("unknown optional header")) };
    let dd = opt + if is_pe32_plus { 112 } else { 96 };
    let ndd = u32at(b, dd - 4).ok_or(PeError::Truncated("optional header"))? as usize;
    if nsec > 96 { return Err(PeError::NotPe("too many sections")); }
    let st = opt + opt_size;
    let mut secs = Vec::new();
    for i in 0..nsec {
        let o = st + i * 40;
        secs.push(Section { vsize: u32at(b, o + 8).ok_or(PeError::Truncated("sections"))?, va: u32at(b, o + 12).ok_or(PeError::Truncated("sections"))?, rawsize: u32at(b, o + 16).ok_or(PeError::Truncated("sections"))?, raw: u32at(b, o + 20).ok_or(PeError::Truncated("sections"))? });
    }
    let dir = |i: usize| -> Option<(u32, u32)> { if i < ndd { Some((u32at(b, dd + i * 8)?, u32at(b, dd + i * 8 + 4)?)) } else { None } };

    let mut exports = Vec::new();
    if let Some((rva, size)) = dir(0).filter(|d| d.0 != 0 && d.1 != 0) {
        let _ = size;
        let o = rva_to_off(&secs, rva).ok_or(PeError::Truncated("export directory"))?;
        let base = u32at(b, o + 16).ok_or(PeError::Truncated("export directory"))?;
        let nfuncs = u32at(b, o + 20).ok_or(PeError::Truncated("export directory"))?;
        let nnames = u32at(b, o + 24).ok_or(PeError::Truncated("export directory"))? as usize;
        let names = rva_to_off(&secs, u32at(b, o + 32).ok_or(PeError::Truncated("export directory"))?);
        let ords = rva_to_off(&secs, u32at(b, o + 36).ok_or(PeError::Truncated("export directory"))?);
        if nnames > 65_536 || nfuncs > 65_536 { return Err(PeError::NotPe("implausible export count")); }
        let mut named = std::collections::BTreeSet::new();
        if let (Some(names), Some(ords)) = (names, ords) {
            for i in 0..nnames {
                let nrva = u32at(b, names + i * 4).ok_or(PeError::Truncated("export names"))?;
                let idx = u16at(b, ords + i * 2).ok_or(PeError::Truncated("export ordinals"))? as u32;
                let name = rva_to_off(&secs, nrva).and_then(|n| cstr(b, n));
                named.insert(idx);
                exports.push(Export { name, ordinal: base + idx });
            }
        }
        for idx in 0..nfuncs { if !named.contains(&idx) { exports.push(Export { name: None, ordinal: base + idx }); } }
        exports.sort_by_key(|e| e.ordinal);
    }

    let mut imports = Vec::new();
    if let Some((rva, _)) = dir(1).filter(|d| d.0 != 0) {
        if let Some(mut o) = rva_to_off(&secs, rva) {
            for _ in 0..512 {
                let (Some(oft), Some(name_rva), Some(ft)) = (u32at(b, o), u32at(b, o + 12), u32at(b, o + 16)) else { break };
                if oft == 0 && name_rva == 0 && ft == 0 { break; }
                if let Some(n) = rva_to_off(&secs, name_rva).and_then(|n| cstr(b, n)) { imports.push(n); }
                o += 20;
            }
        }
    }
    Ok(PeInfo { machine, is_dll: chars & 0x2000 != 0, is_pe32_plus, exports, imports })
}

/// Can this file be loaded by the loader as an x64 plugin that exports `InitializeASI`? `Err` carries the plain-English reason.
pub fn check_plugin(b: &[u8]) -> Result<PeInfo, String> {
    let i = parse(b).map_err(|e| e.to_string())?;
    if i.machine == MACHINE_I386 { return Err("it is a 32-bit file, and GTA V Legacy needs 64-bit plugins".into()); }
    if i.machine != MACHINE_AMD64 || !i.is_pe32_plus { return Err("it is not a 64-bit x86 file".into()); }
    if !i.is_dll { return Err("it is a program, not a library".into()); }
    if !i.exports.iter().any(|e| e.name.as_deref() == Some("InitializeASI")) { return Err("it does not export InitializeASI".into()); }
    Ok(i)
}

/// Builds a minimal PE image for tests. Not a loadable program.
pub fn synthetic(machine: u16, dll: bool, exports: &[&str], imports: &[&str]) -> Vec<u8> {
    let plus = machine != MACHINE_I386;
    let opt_size: usize = if plus { 112 + 16 * 8 } else { 96 + 16 * 8 };
    let pe = 0x80usize;
    let sect_off = pe + 4 + 20 + opt_size;
    let raw = 0x200usize;
    let va = 0x1000u32;
    // Data area: export dir (40) + name tables + strings, then import descriptors + strings.
    let mut d: Vec<u8> = Vec::new();
    let put32 = |d: &mut Vec<u8>, v: u32| d.extend_from_slice(&v.to_le_bytes());
    let (mut exp_rva, mut exp_size, mut imp_rva, mut imp_size) = (0u32, 0u32, 0u32, 0u32);
    if !exports.is_empty() {
        exp_rva = va + d.len() as u32;
        let n = exports.len() as u32;
        let funcs_at = 40u32; let names_at = funcs_at + 4 * n; let ords_at = names_at + 4 * n; let str_at = ords_at + 2 * n;
        for v in [0, 0, 0, 0, 1, n, n] { put32(&mut d, v); } // chars, time, ver, name, base(1), nfuncs, nnames
        // d currently 28 bytes: fix to 40
        put32(&mut d, exp_rva + funcs_at); put32(&mut d, exp_rva + names_at); put32(&mut d, exp_rva + ords_at);
        for _ in 0..n { put32(&mut d, va + 0x800); }
        let mut off = str_at;
        let mut strs = Vec::new();
        for e in exports { put32(&mut d, exp_rva + off); strs.extend_from_slice(e.as_bytes()); strs.push(0); off += e.len() as u32 + 1; }
        for i in 0..n { d.extend_from_slice(&(i as u16).to_le_bytes()); }
        d.extend_from_slice(&strs);
        exp_size = d.len() as u32;
    }
    while d.len() % 4 != 0 { d.push(0); }
    if !imports.is_empty() {
        imp_rva = va + d.len() as u32;
        let base = d.len();
        let desc_bytes = 20 * (imports.len() + 1);
        let mut strs = Vec::new();
        for (i, name) in imports.iter().enumerate() {
            let _ = i;
            let name_rva = imp_rva + desc_bytes as u32 + strs.len() as u32;
            for v in [1u32, 0, 0, name_rva, 1] { put32(&mut d, v); }
            strs.extend_from_slice(name.as_bytes()); strs.push(0);
        }
        for _ in 0..5 { put32(&mut d, 0); }
        d.extend_from_slice(&strs);
        imp_size = (d.len() - base) as u32;
    }
    let mut b = vec![0u8; raw];
    b[0..2].copy_from_slice(b"MZ");
    b[0x3c..0x40].copy_from_slice(&(pe as u32).to_le_bytes());
    b[pe..pe + 4].copy_from_slice(b"PE\0\0");
    let fh = pe + 4;
    b[fh..fh + 2].copy_from_slice(&machine.to_le_bytes());
    b[fh + 2..fh + 4].copy_from_slice(&1u16.to_le_bytes());
    b[fh + 16..fh + 18].copy_from_slice(&(opt_size as u16).to_le_bytes());
    let chars: u16 = 0x0022 | if dll { 0x2000 } else { 0 };
    b[fh + 18..fh + 20].copy_from_slice(&chars.to_le_bytes());
    let opt = fh + 20;
    b[opt..opt + 2].copy_from_slice(&(if plus { 0x20bu16 } else { 0x10bu16 }).to_le_bytes());
    let dd = opt + if plus { 112 } else { 96 };
    b[dd - 4..dd].copy_from_slice(&16u32.to_le_bytes());
    b[dd..dd + 4].copy_from_slice(&exp_rva.to_le_bytes()); b[dd + 4..dd + 8].copy_from_slice(&exp_size.to_le_bytes());
    b[dd + 8..dd + 12].copy_from_slice(&imp_rva.to_le_bytes()); b[dd + 12..dd + 16].copy_from_slice(&imp_size.to_le_bytes());
    let s = sect_off;
    b[s..s + 5].copy_from_slice(b".data");
    b[s + 8..s + 12].copy_from_slice(&(d.len() as u32).to_le_bytes());
    b[s + 12..s + 16].copy_from_slice(&va.to_le_bytes());
    b[s + 16..s + 20].copy_from_slice(&(d.len() as u32).to_le_bytes());
    b[s + 20..s + 24].copy_from_slice(&(raw as u32).to_le_bytes());
    b.extend_from_slice(&d);
    b
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn parses_exports_and_imports() {
        let b = synthetic(MACHINE_AMD64, true, &["InitializeASI", "Other"], &["KERNEL32.dll"]);
        let i = parse(&b).unwrap();
        assert!(i.is_dll && i.is_pe32_plus);
        assert_eq!(i.exports.iter().filter_map(|e| e.name.clone()).collect::<Vec<_>>(), ["InitializeASI", "Other"]);
        assert_eq!(i.imports, ["KERNEL32.dll"]);
    }
    #[test]
    fn plugin_checks_give_plain_reasons() {
        assert!(check_plugin(&synthetic(MACHINE_AMD64, true, &["InitializeASI"], &[])).is_ok());
        assert!(check_plugin(&synthetic(MACHINE_I386, true, &["InitializeASI"], &[])).unwrap_err().contains("32-bit"));
        assert!(check_plugin(&synthetic(MACHINE_AMD64, false, &["InitializeASI"], &[])).unwrap_err().contains("program"));
        assert!(check_plugin(&synthetic(MACHINE_AMD64, true, &["Other"], &[])).unwrap_err().contains("InitializeASI"));
        assert!(check_plugin(b"not a pe").is_err());
        assert!(check_plugin(&[]).is_err());
    }
    #[test]
    fn truncated_and_garbage_never_panic() {
        let b = synthetic(MACHINE_AMD64, true, &["InitializeASI"], &["A.dll"]);
        for n in 0..b.len() { let _ = parse(&b[..n]); }
        let mut seed = 12345u32;
        for _ in 0..500 { let mut c = b.clone(); for _ in 0..8 { seed = seed.wrapping_mul(1664525).wrapping_add(1013904223); let i = (seed as usize) % c.len(); c[i] = (seed >> 24) as u8; } let _ = parse(&c); let _ = check_plugin(&c); }
    }
}
