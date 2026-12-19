//! The menu's icons: the same SVG path strings the Desktop draws (`data/icons.json`, generated from iconPaths.ts and checked by `npm run test:ui`),
//! flattened into polylines so the in-game renderer can stroke them without any SVG library.
use std::collections::BTreeMap;
use std::sync::OnceLock;

#[derive(Debug, Clone, PartialEq)]
pub struct Sub { pub pts: Vec<(f32, f32)>, pub closed: bool }

pub fn paths() -> &'static BTreeMap<String, Vec<Sub>> {
    static P: OnceLock<BTreeMap<String, Vec<Sub>>> = OnceLock::new();
    P.get_or_init(|| {
        let raw: BTreeMap<String, String> = serde_json::from_str(include_str!("../data/icons.json")).expect("data/icons.json is valid");
        raw.into_iter().map(|(k, d)| (k, parse(&d))).collect()
    })
}

struct Lex<'a> { b: &'a [u8], i: usize }
impl Lex<'_> {
    fn skip(&mut self) { while self.i < self.b.len() && (self.b[self.i] == b' ' || self.b[self.i] == b',' || self.b[self.i] == b'\n') { self.i += 1; } }
    fn cmd(&mut self) -> Option<u8> { self.skip(); let c = *self.b.get(self.i)?; if c.is_ascii_alphabetic() { self.i += 1; Some(c) } else { None } }
    fn more_numbers(&mut self) -> bool { self.skip(); self.b.get(self.i).map(|c| !c.is_ascii_alphabetic()).unwrap_or(false) }
    fn num(&mut self) -> Option<f32> {
        self.skip();
        let s = self.i;
        if matches!(self.b.get(self.i), Some(b'-') | Some(b'+')) { self.i += 1; }
        let mut dot = false;
        while let Some(&c) = self.b.get(self.i) { if c.is_ascii_digit() { self.i += 1; } else if c == b'.' && !dot { dot = true; self.i += 1; } else { break; } }
        std::str::from_utf8(&self.b[s..self.i]).ok()?.parse().ok()
    }
}

fn arc(out: &mut Vec<(f32, f32)>, from: (f32, f32), rx: f32, ry: f32, rot: f32, large: bool, sweep: bool, to: (f32, f32)) {
    let (mut rx, mut ry) = (rx.abs(), ry.abs());
    if rx < 1e-6 || ry < 1e-6 || from == to { out.push(to); return; }
    let phi = rot.to_radians(); let (cp, sp) = (phi.cos(), phi.sin());
    let (dx, dy) = ((from.0 - to.0) / 2.0, (from.1 - to.1) / 2.0);
    let (x1, y1) = (cp * dx + sp * dy, -sp * dx + cp * dy);
    let lam = (x1 * x1) / (rx * rx) + (y1 * y1) / (ry * ry);
    if lam > 1.0 { let s = lam.sqrt(); rx *= s; ry *= s; }
    let num = rx * rx * ry * ry - rx * rx * y1 * y1 - ry * ry * x1 * x1;
    let den = rx * rx * y1 * y1 + ry * ry * x1 * x1;
    let k = if den == 0.0 { 0.0 } else { (num / den).max(0.0).sqrt() } * if large == sweep { -1.0 } else { 1.0 };
    let (cxp, cyp) = (k * rx * y1 / ry, -k * ry * x1 / rx);
    let (cx, cy) = (cp * cxp - sp * cyp + (from.0 + to.0) / 2.0, sp * cxp + cp * cyp + (from.1 + to.1) / 2.0);
    let ang = |ux: f32, uy: f32, vx: f32, vy: f32| { let a = (ux * vy - uy * vx).atan2(ux * vx + uy * vy); a };
    let th1 = ang(1.0, 0.0, (x1 - cxp) / rx, (y1 - cyp) / ry);
    let mut dth = ang((x1 - cxp) / rx, (y1 - cyp) / ry, (-x1 - cxp) / rx, (-y1 - cyp) / ry);
    if !sweep && dth > 0.0 { dth -= std::f32::consts::TAU; }
    if sweep && dth < 0.0 { dth += std::f32::consts::TAU; }
    let n = ((dth.abs() / 0.2).ceil() as usize).max(2);
    for i in 1..=n { let t = th1 + dth * i as f32 / n as f32; let (x, y) = (rx * t.cos(), ry * t.sin()); out.push((cp * x - sp * y + cx, sp * x + cp * y + cy)); }
    if let Some(l) = out.last_mut() { *l = to; }
}
fn cubic(out: &mut Vec<(f32, f32)>, p0: (f32, f32), p1: (f32, f32), p2: (f32, f32), p3: (f32, f32)) {
    for i in 1..=12 { let t = i as f32 / 12.0; let u = 1.0 - t;
        out.push((u * u * u * p0.0 + 3.0 * u * u * t * p1.0 + 3.0 * u * t * t * p2.0 + t * t * t * p3.0, u * u * u * p0.1 + 3.0 * u * u * t * p1.1 + 3.0 * u * t * t * p2.1 + t * t * t * p3.1)); }
}

/// Subset of SVG path syntax the icons use: M L H V C S A Z, upper and lower case.
pub fn parse(d: &str) -> Vec<Sub> {
    let mut lx = Lex { b: d.as_bytes(), i: 0 };
    let mut subs: Vec<Sub> = vec![];
    let (mut cur, mut start, mut last_c2) = ((0.0f32, 0.0f32), (0.0f32, 0.0f32), None::<(f32, f32)>);
    while let Some(c) = lx.cmd() {
        let rel = c.is_ascii_lowercase();
        let up = c.to_ascii_uppercase();
        if up == b'Z' { if let Some(s) = subs.last_mut() { s.closed = true; } cur = start; last_c2 = None; continue; }
        let mut first = true;
        while first || lx.more_numbers() {
            first = false;
            let add = |p: (f32, f32), cur: (f32, f32)| if rel { (cur.0 + p.0, cur.1 + p.1) } else { p };
            match up {
                b'M' => {
                    let (Some(x), Some(y)) = (lx.num(), lx.num()) else { return subs };
                    let p = add((x, y), cur);
                    subs.push(Sub { pts: vec![p], closed: false }); start = p; cur = p; last_c2 = None;
                    // further coordinate pairs after a moveto are implicit linetos
                    while lx.more_numbers() { let (Some(x), Some(y)) = (lx.num(), lx.num()) else { return subs }; let q = add((x, y), cur); subs.last_mut().unwrap().pts.push(q); cur = q; }
                    break;
                }
                b'L' => {
                    let (Some(x), Some(y)) = (lx.num(), lx.num()) else { return subs };
                    let p = add((x, y), cur);
                    ensure(&mut subs, cur, start); subs.last_mut().unwrap().pts.push(p); cur = p; last_c2 = None;
                }
                b'H' => { let Some(x) = lx.num() else { return subs }; let p = (if rel { cur.0 + x } else { x }, cur.1); ensure(&mut subs, cur, start); subs.last_mut().unwrap().pts.push(p); cur = p; last_c2 = None; }
                b'V' => { let Some(y) = lx.num() else { return subs }; let p = (cur.0, if rel { cur.1 + y } else { y }); ensure(&mut subs, cur, start); subs.last_mut().unwrap().pts.push(p); cur = p; last_c2 = None; }
                b'C' | b'S' => {
                    let (p1, p2, p3);
                    if up == b'C' { let v: Vec<Option<f32>> = (0..6).map(|_| lx.num()).collect(); if v.iter().any(|x| x.is_none()) { return subs; } let v: Vec<f32> = v.into_iter().flatten().collect();
                        p1 = add((v[0], v[1]), cur); p2 = add((v[2], v[3]), cur); p3 = add((v[4], v[5]), cur); }
                    else { let v: Vec<Option<f32>> = (0..4).map(|_| lx.num()).collect(); if v.iter().any(|x| x.is_none()) { return subs; } let v: Vec<f32> = v.into_iter().flatten().collect();
                        p1 = match last_c2 { Some(l) => (2.0 * cur.0 - l.0, 2.0 * cur.1 - l.1), None => cur }; p2 = add((v[0], v[1]), cur); p3 = add((v[2], v[3]), cur); }
                    ensure(&mut subs, cur, start); cubic(&mut subs.last_mut().unwrap().pts, cur, p1, p2, p3); cur = p3; last_c2 = Some(p2);
                }
                b'A' => {
                    let v: Vec<Option<f32>> = (0..7).map(|_| lx.num()).collect(); if v.iter().any(|x| x.is_none()) { return subs; } let v: Vec<f32> = v.into_iter().flatten().collect();
                    let to = add((v[5], v[6]), cur);
                    ensure(&mut subs, cur, start); arc(&mut subs.last_mut().unwrap().pts, cur, v[0], v[1], v[2], v[3] != 0.0, v[4] != 0.0, to); cur = to; last_c2 = None;
                }
                _ => return subs,
            }
        }
    }
    subs
}
fn ensure(subs: &mut Vec<Sub>, cur: (f32, f32), start: (f32, f32)) { let _ = start; if subs.is_empty() || subs.last().unwrap().closed { subs.push(Sub { pts: vec![cur], closed: false }); } }

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn every_icon_parses_inside_the_24_grid() {
        let p = paths();
        for need in ["person", "hanger", "car", "pin", "plane", "save", "code", "siren", "gear", "plus", "sliders", "wrench", "bookmark", "garage", "dot", "chevron", "back", "logo"] { assert!(p.contains_key(need), "{need}"); }
        for (name, subs) in p {
            assert!(!subs.is_empty(), "{name}");
            for s in subs { assert!(!s.pts.is_empty()); for (x, y) in &s.pts { assert!(x.is_finite() && y.is_finite() && *x >= -1.0 && *x <= 48.5 && *y >= -1.0 && *y <= 36.5, "{name}: {x},{y}"); } }
        }
    }
    #[test]
    fn simple_paths() {
        let s = parse("M5 4h11l3 3v13H5z");
        assert_eq!(s.len(), 1); assert!(s[0].closed);
        assert_eq!(s[0].pts, vec![(5.0, 4.0), (16.0, 4.0), (19.0, 7.0), (19.0, 20.0), (5.0, 20.0)]);
        let m = parse("M3 3L5 5M10 10l2 2");
        assert_eq!(m.len(), 2); assert_eq!(m[1].pts, vec![(10.0, 10.0), (12.0, 12.0)]);
    }
    #[test]
    fn circle_by_arcs_is_round() {
        let s = parse("M12 8a4 4 0 1 0 0 8a4 4 0 1 0 0-8z");
        assert_eq!(s.len(), 1);
        for (x, y) in &s[0].pts { let r = ((x - 12.0).powi(2) + (y - 12.0).powi(2)).sqrt(); assert!((r - 4.0).abs() < 0.05, "{x},{y} r={r}"); }
        assert!(s[0].pts.len() > 20);
    }
    #[test]
    fn garbage_never_panics() { for g in ["", "M", "M1", "Z", "xyz", "M1 1 a", "M1 1 a1 1 0 0", "1 2 3", "M1e9 1e9 L-1e9 4"] { let _ = parse(g); } }
}
