//! Builds SYNTHETIC archives in the layout this crate reads. Used by tests and by documentation examples only. Archives built here
//! prove that the reader agrees with the layout described in docs/RPF_RESEARCH.md; they do not prove it matches real game archives.
use crate::{BLOCK, DIR_MARKER};

pub enum Node<'a> {
    Dir(&'a str, Vec<Node<'a>>),
    /// Stored plain.
    File(&'a str, &'a [u8]),
    /// Marked as compressed (stored size differs from uncompressed size); bytes are opaque.
    Packed(&'a str, &'a [u8], u32),
    /// Marked as a resource file.
    Resource(&'a str, &'a [u8]),
}

struct Flat { name: String, kind: u8, first: u32, count: u32, data: Vec<u8>, uncompressed: u32 }

fn flatten(children: &[Node], out: &mut Vec<Flat>) -> (u32, u32) {
    // Children of one directory must be contiguous, so lay them out first, then expand sub-directories.
    let first = out.len() as u32;
    let base = out.len();
    for c in children {
        out.push(match c {
            Node::Dir(n, _) => Flat { name: n.to_string(), kind: 0, first: 0, count: 0, data: vec![], uncompressed: 0 },
            Node::File(n, d) => Flat { name: n.to_string(), kind: 1, first: 0, count: 0, data: d.to_vec(), uncompressed: d.len() as u32 },
            Node::Packed(n, d, u) => Flat { name: n.to_string(), kind: 2, first: 0, count: 0, data: d.to_vec(), uncompressed: *u },
            Node::Resource(n, d) => Flat { name: n.to_string(), kind: 3, first: 0, count: 0, data: d.to_vec(), uncompressed: d.len() as u32 },
        });
    }
    for (i, c) in children.iter().enumerate() {
        if let Node::Dir(_, kids) = c {
            let (f, n) = flatten(kids, out);
            out[base + i].first = f;
            out[base + i].count = n;
        }
    }
    (first, children.len() as u32)
}

/// A complete unencrypted RPF7 archive with a root directory containing `tree`.
pub fn build_open(tree: &[Node]) -> Vec<u8> {
    let mut flat = vec![Flat { name: String::new(), kind: 0, first: 1, count: 0, data: vec![], uncompressed: 0 }];
    let (_, n) = flatten(tree, &mut flat);
    flat[0].count = n;
    // Name table: root has the empty name at offset 0.
    let mut names = vec![0u8];
    let mut name_off = vec![0u32];
    for f in flat.iter().skip(1) { name_off.push(names.len() as u32); names.extend_from_slice(f.name.as_bytes()); names.push(0); }
    let toc_end = 16 + flat.len() as u64 * 16 + names.len() as u64;
    let mut data_start = toc_end.div_ceil(BLOCK) * BLOCK;
    let mut body: Vec<u8> = Vec::new();
    let mut toc = Vec::new();
    for (i, f) in flat.iter().enumerate() {
        let mut e = [0u8; 16];
        match f.kind {
            0 => { e[0..4].copy_from_slice(&name_off[i].to_le_bytes()); e[4..8].copy_from_slice(&DIR_MARKER.to_le_bytes()); e[8..12].copy_from_slice(&f.first.to_le_bytes()); e[12..16].copy_from_slice(&f.count.to_le_bytes()); }
            k => {
                let off_blocks = (data_start + body.len() as u64) / BLOCK;
                body.extend_from_slice(&f.data);
                while body.len() as u64 % BLOCK != 0 { body.push(0); }
                e[0..2].copy_from_slice(&(name_off[i] as u16).to_le_bytes());
                let stored = if k == 1 { 0 } else { f.data.len() as u32 };
                e[2..5].copy_from_slice(&stored.to_le_bytes()[0..3]);
                let off = off_blocks as u32 | if k == 3 { 0x80_0000 } else { 0 };
                e[5..8].copy_from_slice(&off.to_le_bytes()[0..3]);
                e[8..12].copy_from_slice(&f.uncompressed.to_le_bytes());
                // bytes 12..16: encryption type 0 (none) for binary files; flags for resources are left zero.
            }
        }
        toc.extend_from_slice(&e);
    }
    let mut out = Vec::new();
    out.extend_from_slice(b"7FPR");
    out.extend_from_slice(&(flat.len() as u32).to_le_bytes());
    out.extend_from_slice(&(names.len() as u32).to_le_bytes());
    out.extend_from_slice(b"OPEN");
    out.extend_from_slice(&toc);
    out.extend_from_slice(&names);
    while (out.len() as u64) < data_start { out.push(0); }
    data_start = out.len() as u64;
    let _ = data_start;
    out.extend_from_slice(&body);
    out
}

/// Header-only stub with an encrypted marker, for the "locked" path.
pub fn build_encrypted(word: u32) -> Vec<u8> {
    let mut out = Vec::new();
    out.extend_from_slice(b"7FPR");
    out.extend_from_slice(&4u32.to_le_bytes());
    out.extend_from_slice(&32u32.to_le_bytes());
    out.extend_from_slice(&word.to_le_bytes());
    out.extend(std::iter::repeat(0xA5u8).take(4096));
    out
}
