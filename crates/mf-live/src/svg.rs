//! SVG export of a frame: for tests, docs and design review. Not used in the game.
use crate::view::{Align, Cmd, Frame};

fn esc(s: &str) -> String { s.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;") }

pub fn to_svg(f: &Frame) -> String {
    let mut o = format!("<svg xmlns='http://www.w3.org/2000/svg' width='{}' height='{}' viewBox='0 0 {} {}' font-family='Segoe UI, Arial, sans-serif'>\n", f.w, f.h, f.w, f.h);
    for c in &f.cmds {
        match c {
            Cmd::Rect { x, y, w, h, radius, fill, alpha } => o.push_str(&format!("<rect x='{x}' y='{y}' width='{w}' height='{h}' rx='{radius}' fill='{}' fill-opacity='{:.2}'/>\n", fill.hex(), *alpha as f32 / 255.0)),
            Cmd::Icon { name, x, y, size, color } => if let Some(subs) = crate::icons::paths().get(name.as_str()) { let k = *size as f32 / 24.0; for s in subs { let pts: Vec<String> = s.pts.iter().map(|(px, py)| format!("{:.2},{:.2}", *x as f32 + px * k, *y as f32 + py * k)).collect(); o.push_str(&format!("<{} points='{}' fill='none' stroke='{}' stroke-width='{:.2}' stroke-linecap='round' stroke-linejoin='round'/>\n", if s.closed { "polygon" } else { "polyline" }, pts.join(" "), color.hex(), 1.7 * k)); } },
            Cmd::Logo { x, y, w, color } => if let Some(subs) = crate::icons::paths().get("logo") { let k = *w as f32 / 48.0; for s in subs { let pts: Vec<String> = s.pts.iter().map(|(px, py)| format!("{:.2},{:.2}", *x as f32 + px * k, *y as f32 + py * k)).collect(); o.push_str(&format!("<polygon points='{}' fill='{}'/>\n", pts.join(" "), color.hex())); } },
            Cmd::Text { x, y, w, h, size, bold, color, align, text } => {
                let (tx, anchor) = match align { Align::Left => (*x, "start"), Align::Center => (x + w / 2, "middle"), Align::Right => (x + w, "end") };
                o.push_str(&format!("<text x='{tx}' y='{}' font-size='{size}' font-weight='{}' fill='{}' text-anchor='{anchor}' dominant-baseline='central'>{}</text>\n", y + h / 2, if *bold { 700 } else { 400 }, color.hex(), esc(text)));
            }
        }
    }
    o.push_str("</svg>\n");
    o
}
