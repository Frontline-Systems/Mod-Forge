//! SVG export of a frame: for tests, docs and design review. Not used in the game.
use crate::view::{Align, Cmd, Frame};

fn esc(s: &str) -> String { s.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;") }

pub fn to_svg(f: &Frame) -> String {
    let mut o = format!("<svg xmlns='http://www.w3.org/2000/svg' width='{}' height='{}' viewBox='0 0 {} {}' font-family='Segoe UI, Arial, sans-serif'>\n<rect width='{}' height='{}' rx='14' fill='{}'/>\n", f.w, f.h, f.w, f.h, f.w, f.h, f.bg.hex());
    for c in &f.cmds {
        match c {
            Cmd::Rect { x, y, w, h, radius, fill } => o.push_str(&format!("<rect x='{x}' y='{y}' width='{w}' height='{h}' rx='{radius}' fill='{}'/>\n", fill.hex())),
            Cmd::Text { x, y, w, h, size, bold, color, align, text } => {
                let (tx, anchor) = match align { Align::Left => (*x, "start"), Align::Center => (x + w / 2, "middle"), Align::Right => (x + w, "end") };
                o.push_str(&format!("<text x='{tx}' y='{}' font-size='{size}' font-weight='{}' fill='{}' text-anchor='{anchor}' dominant-baseline='central'>{}</text>\n", y + h / 2, if *bold { 700 } else { 400 }, color.hex(), esc(text)));
            }
        }
    }
    o.push_str("</svg>\n");
    o
}
